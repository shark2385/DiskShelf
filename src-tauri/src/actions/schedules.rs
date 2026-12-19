//! A scheduled grant covers one volume and one immutable recipe. Turning it
//! off invalidates the grant even while a scheduled scan is underway.
use super::*;
impl Service {
    fn timers(&self) -> Result<Vec<(Schedule, String)>> {
        let db = lock(&self.actions.db)?;
        let mut stmt = db
            .prepare("SELECT id,json FROM timer ORDER BY id")
            .map_err(err)?;
        let mut rows = stmt.query([]).map_err(err)?;
        let mut list = Vec::new();
        while let Some(row) = rows.next().map_err(err)? {
            let raw: String = row.get(1).map_err(err)?;
            let mut s: Schedule = serde_json::from_str(&raw).map_err(err)?;
            s.id = row.get(0).map_err(err)?;
            list.push((s, raw));
        }
        Ok(list)
    }
    pub fn schedules(&self) -> Result<Vec<Schedule>> {
        Ok(self.timers()?.into_iter().map(|(s, _)| s).collect())
    }
    pub fn schedule(&self) -> Result<Schedule> {
        Ok(self.schedules()?.into_iter().next().unwrap_or_default())
    }
    fn rules_match(&self, pattern: &str) -> Result<bool> {
        let json: serde_json::Value = serde_json::from_str(&self.get_settings()?).map_err(err)?;
        let rules: serde_json::Value = serde_json::from_str(pattern).map_err(err)?;
        Ok(rules.as_array().is_some_and(|r| !r.is_empty()) && json.get("rules") == Some(&rules))
    }
    pub fn set_schedule(&self, mut s: Schedule) -> Result<()> {
        if s.minutes == 0 {
            let id = if s.id == 0 { 1 } else { s.id };
            lock(&self.actions.db)?
                .execute("DELETE FROM timer WHERE id=?", [id])
                .map_err(err)?;
            return Ok(());
        }
        self.authorized(&s.root)?;
        let root = Path::new(&s.root);
        check_local(root, true)?;
        s.scope = engine::scope_key(root)?;
        if ![60, 360, 1440, 10080].contains(&s.minutes) || s.id < 0 {
            return Err("Invalid schedule".into());
        }
        if s.cleanup && (self.temp.as_deref() != Some(root) || !s.pattern.is_empty()) {
            return Err("Automatic cleanup requires the current user Temp folder".into());
        }
        if !s.pattern.is_empty()
            && (s.pattern.len() > 65536
                || root.parent().is_none()
                || !self.rules_match(&s.pattern)?)
        {
            return Err(
                "Select a folder and save rules before scheduling / 请选择具体目录并保存规则"
                    .into(),
            );
        }
        s.next = now() + s.minutes * 60;
        let mut db = lock(&self.actions.db)?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        if s.id == 0 {
            let n: u64 = tx
                .query_row("SELECT count(*) FROM timer", [], |r| r.get(0))
                .map_err(err)?;
            if n >= 32 {
                return Err("Schedule limit reached".into());
            }
            tx.execute(
                "INSERT INTO timer(json) VALUES(?)",
                [serde_json::to_string(&s).map_err(err)?],
            )
            .map_err(err)?;
        } else if tx
            .execute(
                "UPDATE timer SET json=? WHERE id=?",
                params![serde_json::to_string(&s).map_err(err)?, s.id],
            )
            .map_err(err)?
            != 1
        {
            return Err("Schedule no longer exists".into());
        }
        tx.commit().map_err(err)
    }
    pub(super) fn timer_active(&self, id: i64, auth: &str) -> Result<bool> {
        lock(&self.actions.db)?
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM timer WHERE id=? AND json=?)",
                params![id, auth],
                |r| r.get(0),
            )
            .map_err(err)
    }
    pub fn tick_with_policy(self: &Arc<Self>, allow: bool) -> Result<()> {
        self.tick_scheduled(allow, allow)
    }
    pub fn tick_scheduled(self: &Arc<Self>, cleanup: bool, organize: bool) -> Result<()> {
        let Some((mut s, raw)) = self
            .timers()?
            .into_iter()
            .filter(|(s, _)| s.minutes != 0 && s.next <= now())
            .min_by_key(|(s, _)| s.next)
        else {
            return Ok(());
        };
        if lock(&self.job)?.active() {
            return Ok(());
        }
        let root = Path::new(&s.root);
        if s.scope.is_empty()
            || engine::scope_key(root).as_ref().ok() != Some(&s.scope)
            || self.authorized(&s.root).is_err()
        {
            // A legacy or disconnected device must never block other timers.
            s.next = now() + 3600;
            lock(&self.actions.db)?
                .execute(
                    "UPDATE timer SET json=? WHERE id=? AND json=?",
                    params![serde_json::to_string(&s).map_err(err)?, s.id, raw],
                )
                .map_err(err)?;
            self.store.log(&s.root, "schedule", "unavailable")?;
            return Ok(());
        }
        if !self.timer_active(s.id, &raw)? {
            return Ok(());
        }
        self.start(s.root.clone(), "scan".into())?;
        let sequence = self.status()?.sequence;
        s.next = now().saturating_add(s.minutes.saturating_mul(60));
        let auth = serde_json::to_string(&s).map_err(err)?;
        if lock(&self.actions.db)?
            .execute(
                "UPDATE timer SET json=? WHERE id=? AND json=?",
                params![auth, s.id, raw],
            )
            .map_err(err)?
            != 1
        {
            return Ok(());
        }
        let arranging = !s.pattern.is_empty();
        if !arranging && !s.cleanup {
            return Ok(());
        }
        if (s.cleanup && (!cleanup || self.temp.as_deref() != Some(root)))
            || (arranging && (!organize || s.cleanup || !self.rules_match(&s.pattern)?))
        {
            return self.store.log(&s.root, "schedule", "blocked");
        }
        while lock(&self.job)?.active() {
            std::thread::sleep(Duration::from_millis(250));
        }
        let _guard = self.idle_guard()?;
        let j = self.status()?;
        if j.state != "done"
            || j.task != "scan"
            || j.root != s.root
            || j.sequence != sequence
            || !self.timer_active(s.id, &auth)?
            || engine::scope_key(root)? != s.scope
            || (arranging && !self.rules_match(&s.pattern)?)
        {
            return Ok(());
        }
        let guards = self.guards()?;
        let mut items = vec![];
        let mut bytes = 0u64;
        self.actions.cancel.store(false, Ordering::Release);
        let paths = if arranging {
            self.rule_candidates(&s.root, &s.pattern, 500)?
        } else {
            self.query(&engine::Query {
                root: s.root.clone(),
                parent: Some(s.root.clone()),
                kind: "file".into(),
                extension: Some("tmp".into()),
                limit: 500,
                ..Default::default()
            })?
            .items
            .into_iter()
            .map(|r| r.path)
            .collect()
        };
        for raw in paths {
            if self.actions.cancel.load(Ordering::Acquire) {
                return Ok(());
            }
            let p = Path::new(&raw);
            if p.symlink_metadata()
                .map_or(true, |m| bytes.saturating_add(m.len()) > 256 * 1024 * 1024)
                || engine::verify_index(&self.index, root, p).is_err()
            {
                continue;
            }
            let route = if arranging {
                let Ok(dest) = self.rule_target(root, p, &s.pattern) else {
                    continue;
                };
                Route::Move(dest)
            } else {
                if !ops::eligible(p, &guards, true) {
                    continue;
                }
                Route::Maintenance
            };
            if let Ok(t) = Ticket::prepare(root, p, route, &guards, &self.actions.cancel) {
                bytes = bytes.saturating_add(t.size());
                items.push(t);
                if items.len() >= 50 {
                    break;
                }
            }
        }
        if !items.is_empty() && self.timer_active(s.id, &auth)? && bytes <= 256 * 1024 * 1024 {
            self.run_batch(Batch {
                mode: if arranging { "auto_organize" } else { "auto" }.into(),
                root: s.root,
                created: Instant::now(),
                ids: vec![],
                token: 0,
                items,
                authority: Some((s.id, auth)),
            })?;
        }
        Ok(())
    }
}
