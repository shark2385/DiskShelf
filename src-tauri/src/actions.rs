use super::{check_local, engine, lock, Result, Service};
use ds_safety::operations::{self as ops, Route, Ticket};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::File,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn lock_journal(folder: &Path) -> Result<File> {
    let log = File::options()
        // Windows LockFileEx needs GENERIC_READ or GENERIC_WRITE. Add read
        // access so the journal remains append-only for writes.
        .read(true)
        .append(true)
        .create(true)
        .open(folder.join("transactions.jsonl"))
        .map_err(err)?;
    log.try_lock().map_err(err)?;
    Ok(log)
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Request {
    pub root: String,
    pub mode: String,
    pub paths: Vec<String>,
    pub target: Option<String>,
    pub group: String,
    pub pattern: String,
    pub keep: String,
    pub id: i64,
}
#[derive(Serialize)]
pub struct Line {
    pub source: PathBuf,
    pub target: PathBuf,
    pub bytes: u64,
    pub digest: String,
}
#[derive(Serialize)]
pub struct Proposal {
    pub token: usize,
    pub items: Vec<Line>,
    pub blocked: Vec<String>,
    pub mode: String,
}
#[derive(Serialize)]
pub struct Outcome {
    pub done: usize,
    pub errors: Vec<String>,
    pub delta: Option<i64>,
}
#[derive(Serialize)]
pub struct Change {
    pub id: i64,
    pub at: u64,
    pub mode: String,
    pub source: PathBuf,
    pub held: PathBuf,
    pub copy: Option<PathBuf>,
    pub bytes: u64,
    pub status: String,
    pub detail: String,
    pub purge: bool,
    pub delta: Option<i64>,
}
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Schedule {
    pub root: String,
    pub minutes: u64,
    pub cleanup: bool,
    #[serde(default)]
    pub next: u64,
}
struct Batch {
    created: Instant,
    token: usize,
    mode: String,
    root: String,
    id: i64,
    items: Vec<Ticket>,
}
pub(crate) struct Actions {
    db: Mutex<Connection>,
    pending: Mutex<Option<Batch>>,
    sequence: AtomicUsize,
    cancel: AtomicBool,
    progress: AtomicUsize,
    total: AtomicUsize,
}
impl Actions {
    pub fn open(folder: &Path) -> Result<Self> {
        let db = Connection::open(folder.join("changes.sqlite3")).map_err(err)?;
        db.execute_batch("PRAGMA synchronous=FULL;
            CREATE TABLE IF NOT EXISTS changes(id INTEGER PRIMARY KEY,at INTEGER NOT NULL,mode TEXT NOT NULL,ticket TEXT NOT NULL,status TEXT NOT NULL,detail TEXT NOT NULL DEFAULT '',delta INTEGER);
            CREATE TABLE IF NOT EXISTS timer(id INTEGER PRIMARY KEY,json TEXT NOT NULL);").map_err(err)?;
        Ok(Self {
            db: Mutex::new(db),
            pending: Mutex::new(None),
            sequence: AtomicUsize::new(1),
            cancel: AtomicBool::new(false),
            progress: AtomicUsize::new(0),
            total: AtomicUsize::new(0),
        })
    }
    fn ticket(&self, id: i64) -> Result<Ticket> {
        let data: String = lock(&self.db)?
            .query_row(
                "SELECT ticket FROM changes WHERE id=? AND status='held'",
                [id],
                |r| r.get(0),
            )
            .map_err(err)?;
        serde_json::from_str(&data).map_err(err)
    }
}
fn component(name: &str) -> Result<&str> {
    if name.is_empty()
        || name.len() > 180
        || name.starts_with('.')
        || name.ends_with(['.', ' '])
        || name.contains(['/', '\\', ':', '*', '?', '"', '|', '<', '>'])
        || name.chars().any(char::is_control)
    {
        return Err("Invalid name".into());
    }
    Ok(name)
}
impl Service {
    pub(crate) fn guards(&self) -> Result<Vec<PathBuf>> {
        let prefs = self.store.preferences()?;
        let mut paths: Vec<_> = prefs
            .protected
            .into_iter()
            .chain(prefs.excluded)
            .filter(|x| !x.is_empty())
            .map(PathBuf::from)
            .collect();
        paths.push(self.folder.clone());
        if let Ok(p) = std::env::current_exe() {
            paths.push(p);
        }
        Ok(paths)
    }
    fn idle_guard(&self) -> Result<std::sync::MutexGuard<'_, ()>> {
        let guard = self
            .export
            .try_lock()
            .map_err(|_| "Another operation is running")?;
        if lock(&self.job)?.active() {
            return Err("Wait for the scan to finish".into());
        }
        Ok(guard)
    }
    pub fn cleanup_locations(&self) -> Result<Vec<String>> {
        Ok(ops::cleanup_roots()
            .iter()
            .filter_map(|p| self.grant_folder(p).ok())
            .collect())
    }
    fn prepare_one(
        &self,
        r: &Request,
        source: &Path,
        i: usize,
        guards: &[PathBuf],
    ) -> Result<Ticket> {
        let root = Path::new(&r.root);
        if !source.starts_with(root)
            || source == root
            || source.to_str().is_none()
            || ops::has_vault(source)
        {
            return Err("outside scan".into());
        }
        let item = engine::lookup(&self.index, root, source)?.ok_or("Not indexed")?;
        if item.path != source.to_string_lossy() || item.dir != (r.mode == "empty") {
            return Err("Wrong item type".into());
        }
        if !item.dir {
            engine::verify_index(&self.index, root, source)?;
        }
        let target = r.target.as_deref().map(Path::new);
        let name = source.file_name().ok_or("Invalid source")?;
        let route = match r.mode.as_str() {
            "empty" => Route::Empty,
            "cleanup" => Route::Maintenance,
            "quarantine" => Route::Isolate,
            "duplicate" => {
                let ds = lock(&self.duplicates)?;
                let group = ds
                    .as_ref()
                    .filter(|d| d.0 == r.root)
                    .and_then(|d| {
                        d.1.iter().find(|g| {
                            g.items.iter().any(|e| e.path == item.path)
                                && g.items.iter().any(|e| e.path == r.keep)
                        })
                    })
                    .ok_or("Verify duplicates again")?;
                Route::Duplicate {
                    keep: r.keep.clone().into(),
                    hash: group.hash.clone(),
                }
            }
            "move" => Route::Move(target.ok_or("Choose destination")?.join(name)),
            "rename" => {
                let stem = source
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or("Invalid source")?;
                let mut new_name = component(&r.pattern)?
                    .replace("{n}", &format!("{:03}", i + 1))
                    .replace("{name}", stem);
                component(&new_name)?;
                if let Some(ext) = source.extension() {
                    new_name.push('.');
                    new_name.push_str(&ext.to_string_lossy());
                }
                Route::Move(source.with_file_name(new_name))
            }
            "custom" => {
                if !source
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case(&r.group))
                {
                    return Err("Rule does not match".into());
                }
                Route::Move(
                    target
                        .unwrap_or(root)
                        .join(component(&r.pattern)?)
                        .join(name),
                )
            }
            "organize" | "migrate" => {
                let row = ds_safety::preview(
                    root,
                    &[source.to_owned()],
                    guards,
                    &r.mode,
                    target,
                    &r.group,
                )
                .remove(0);
                if row.risk == "blocked" {
                    return Err(row.reason);
                }
                let to = PathBuf::from(row.target.ok_or("Missing destination")?);
                if r.mode == "migrate" {
                    Route::Migrate(to)
                } else {
                    Route::Move(to)
                }
            }
            _ => return Err("Unsupported action".into()),
        };
        let ticket =
            Ticket::prepare(root, source, route, guards, &self.actions.cancel).map_err(err)?;
        if !item.dir {
            engine::verify_index(&self.index, root, source)?;
        }
        Ok(ticket)
    }
    pub fn prepare_changes(&self, r: Request) -> Result<Proposal> {
        let _guard = self.idle_guard()?;
        let a = &self.actions;
        lock(&a.pending)?.take();
        a.cancel.store(false, Ordering::Release);
        a.progress.store(0, Ordering::Release);
        a.total.store(r.paths.len(), Ordering::Release);
        let mut blocked = vec![];
        let mut items = vec![];
        let undo = matches!(r.mode.as_str(), "restore" | "purge");
        if undo {
            let ticket = a.ticket(r.id)?;
            if r.mode == "purge" && (!ticket.can_purge() || ticket.copy.is_some()) {
                return Err("Purge prohibited".into());
            }
            items.push(ticket);
        } else {
            self.authorized(&r.root)?;
            check_local(Path::new(&r.root), true)?;
            if let Some(t) = &r.target {
                self.authorized(t)?;
                check_local(Path::new(t), true)?;
            }
            if !(1..=2000).contains(&r.paths.len()) || r.id != 0 {
                return Err("Select 1–2000 entries".into());
            }
            let guards = self.guards()?;
            let mut seen = HashSet::new();
            for (i, p) in r.paths.iter().enumerate() {
                if a.cancel.load(Ordering::Acquire) {
                    return Err("Cancelled".into());
                }
                match self.prepare_one(&r, Path::new(p), i, &guards) {
                    Ok(item) => {
                        for path in [Some(&item.source), Some(&item.held), item.copy.as_ref()]
                            .into_iter()
                            .flatten()
                        {
                            if !seen.insert(path.to_string_lossy().to_lowercase()) {
                                return Err("Conflicting paths in batch".into());
                            }
                        }
                        items.push(item);
                    }
                    Err(e) => blocked.push(format!("{p} · {e}")),
                }
                a.progress.store(i + 1, Ordering::Release);
            }
        }
        let token = a.sequence.fetch_add(1, Ordering::Relaxed);
        let lines = items
            .iter()
            .map(|t| Line {
                source: if undo {
                    t.held.clone()
                } else {
                    t.source.clone()
                },
                target: if undo {
                    t.source.clone()
                } else {
                    t.copy.as_ref().unwrap_or(&t.held).clone()
                },
                bytes: t.size(),
                digest: t.digest().into(),
            })
            .collect();
        *lock(&a.pending)? = Some(Batch {
            token,
            mode: r.mode.clone(),
            items,
            created: Instant::now(),
            root: r.root,
            id: r.id,
        });
        Ok(Proposal {
            token,
            items: lines,
            mode: r.mode,
            blocked,
        })
    }
    pub fn operation_progress(&self) -> [usize; 2] {
        [
            self.actions.progress.load(Ordering::Acquire),
            self.actions.total.load(Ordering::Acquire),
        ]
    }
    pub fn cancel_changes(&self) {
        self.actions.cancel.store(true, Ordering::Release);
    }
    pub fn commit_changes(
        &self,
        token: usize,
        phrase: &str,
        approve: impl FnOnce(&str, usize, &Path) -> bool,
    ) -> Result<Outcome> {
        let _guard = self.idle_guard()?;
        let batch = lock(&self.actions.pending)?
            .take()
            .filter(|b| {
                b.token == token
                    && b.created.elapsed() < Duration::from_secs(300)
                    && !b.items.is_empty()
            })
            .ok_or("Preview expired")?;
        if (batch.mode == "purge" && phrase != "DELETE")
            || !approve(&batch.mode, batch.items.len(), &batch.items[0].source)
        {
            return Err("Not confirmed".into());
        }
        self.run_batch(batch)
    }
    fn run_batch(&self, b: Batch) -> Result<Outcome> {
        let a = &self.actions;
        let mut out = Outcome {
            done: 0,
            errors: vec![],
            delta: None,
        };
        let mut log = lock_journal(&self.folder)?;
        let guards = self.guards()?;
        a.progress.store(0, Ordering::Release);
        a.total.store(b.items.len(), Ordering::Release);
        let action = match b.mode.as_str() {
            "restore" => "restore",
            "purge" => "purge",
            _ => "apply",
        };
        let finished = match action {
            "restore" => "restored",
            "purge" => "purged",
            _ => "held",
        };
        for (i, t) in b.items.iter().enumerate() {
            if b.mode == "auto" {
                let schedule = self.schedule()?;
                if !schedule.cleanup
                    || schedule.root != b.root
                    || !ops::eligible(&t.source, &self.guards()?, true)
                {
                    out.errors
                        .push("Authorization or eligibility changed".into());
                    break;
                }
            }
            if a.cancel.load(Ordering::Acquire) {
                out.errors.push("Cancelled".into());
                break;
            }
            let id = {
                let db = lock(&a.db)?;
                if action == "apply" {
                    db.execute(
                        "INSERT INTO changes(at,mode,ticket,status) VALUES(?,?,?,'pending')",
                        params![now(), b.mode, serde_json::to_string(t).map_err(err)?],
                    )
                    .map_err(err)?;
                    db.last_insert_rowid()
                } else {
                    if db
                        .execute(
                            "UPDATE changes SET status='pending',at=? WHERE id=? AND status='held'",
                            params![now(), b.id],
                        )
                        .map_err(err)?
                        != 1
                    {
                        return Err("Already processed".into());
                    }
                    b.id
                }
            };
            let before = t.free();
            let result = t.apply(action, &guards, &mut log, &a.cancel);
            let delta = before
                .zip(t.free())
                .map(|(before, after)| after as i64 - before as i64);
            let (status, detail) = match result {
                Ok(()) => {
                    out.done += 1;
                    if let Some(d) = delta {
                        out.delta = Some(out.delta.unwrap_or(0).saturating_add(d));
                    }
                    (finished, String::new())
                }
                Err(e) => {
                    out.errors.push(format!("{} · {e}", t.source.display()));
                    let state = match t.locate() {
                        "held" => "held",
                        "original" if action == "apply" => "failed",
                        _ => "review",
                    };
                    (state, e.to_string())
                }
            };
            lock(&a.db)?
                .execute(
                    "UPDATE changes SET status=?,detail=?,delta=? WHERE id=?",
                    params![status, detail, delta, id],
                )
                .map_err(err)?;
            a.progress.store(i + 1, Ordering::Release);
        }
        *lock(&self.duplicates)? = None;
        self.store.log(
            &b.root,
            &b.mode,
            if out.errors.is_empty() {
                "done"
            } else {
                "failed"
            },
        )?;
        Ok(out)
    }
    pub fn changes(&self, offset: u64) -> Result<Vec<Change>> {
        let db = lock(&self.actions.db)?;
        let mut stmt=db.prepare("SELECT id,at,mode,ticket,status,detail,delta FROM changes ORDER BY id DESC LIMIT 50 OFFSET ?").map_err(err)?;
        let mut rows = stmt.query([offset]).map_err(err)?;
        let mut output = vec![];
        while let Some(row) = rows.next().map_err(err)? {
            let ticket: Ticket =
                serde_json::from_str(&row.get::<_, String>(3).map_err(err)?).map_err(err)?;
            output.push(Change {
                id: row.get(0).map_err(err)?,
                at: row.get(1).map_err(err)?,
                mode: row.get(2).map_err(err)?,
                status: row.get(4).map_err(err)?,
                detail: row.get(5).map_err(err)?,
                delta: row.get(6).map_err(err)?,
                bytes: ticket.size(),
                purge: ticket.can_purge() && ticket.copy.is_none(),
                source: ticket.source,
                held: ticket.held,
                copy: ticket.copy,
            });
        }
        Ok(output)
    }
    pub fn reconcile(&self) -> Result<usize> {
        let _guard = self.idle_guard()?;
        let _log = lock_journal(&self.folder)?;
        let db = lock(&self.actions.db)?;
        let mut stmt = db
            .prepare("SELECT id,ticket FROM changes WHERE status IN ('pending','review')")
            .map_err(err)?;
        let mut rows = stmt.query([]).map_err(err)?;
        let mut n = 0;
        while let Some(row) = rows.next().map_err(err)? {
            let id: i64 = row.get(0).map_err(err)?;
            let t: Ticket =
                serde_json::from_str(&row.get::<_, String>(1).map_err(err)?).map_err(err)?;
            let status = match t.locate() {
                "held" => "held",
                "original" => "original",
                _ => "review",
            };
            db.execute(
                "UPDATE changes SET status=? WHERE id=?",
                params![status, id],
            )
            .map_err(err)?;
            n += 1;
        }
        Ok(n)
    }
    pub fn schedule(&self) -> Result<Schedule> {
        let s: Option<String> = lock(&self.actions.db)?
            .query_row("SELECT json FROM timer WHERE id=1", [], |r| r.get(0))
            .optional()
            .map_err(err)?;
        s.map(|s| serde_json::from_str(&s).map_err(err))
            .unwrap_or(Ok(Schedule::default()))
    }
    pub fn set_schedule(&self, mut s: Schedule) -> Result<()> {
        if s.minutes == 0 {
            s = Schedule::default()
        } else {
            self.authorized(&s.root)?;
            if ![60, 360, 1440, 10080].contains(&s.minutes) {
                return Err("Invalid interval".into());
            }
            if s.cleanup && self.temp.as_deref() != Some(Path::new(&s.root)) {
                return Err("Automatic cleanup requires the current user Temp folder".into());
            }
            s.next = now() + s.minutes * 60;
        }
        lock(&self.actions.db)?
            .execute(
                "INSERT OR REPLACE INTO timer VALUES(1,?)",
                [serde_json::to_string(&s).map_err(err)?],
            )
            .map_err(err)?;
        Ok(())
    }
    pub fn tick_with_policy(self: &Arc<Self>, allow_auto: bool) -> Result<()> {
        let s = self.schedule()?;
        if s.minutes == 0 || now() < s.next {
            return Ok(());
        }
        self.start(s.root.clone(), "scan".into())?;
        // Compare and swap the due schedule. A concurrent opt-out always wins.
        let mut next = s.clone();
        next.next = now().saturating_add(s.minutes.saturating_mul(60));
        if lock(&self.actions.db)?
            .execute(
                "UPDATE timer SET json=? WHERE id=1 AND json=?",
                params![
                    serde_json::to_string(&next).map_err(err)?,
                    serde_json::to_string(&s).map_err(err)?
                ],
            )
            .map_err(err)?
            == 0
        {
            return Ok(());
        }
        if !s.cleanup || !allow_auto || self.temp.as_deref() != Some(Path::new(&s.root)) {
            return Ok(());
        }
        while lock(&self.job)?.active() {
            std::thread::sleep(Duration::from_millis(500));
        }
        let _guard = self.idle_guard()?;
        let j = self.status()?;
        let current = self.schedule()?;
        if j.state != "done"
            || j.task != "scan"
            || j.root != s.root
            || !current.cleanup
            || current.root != s.root
        {
            return Ok(());
        }
        let guards = self.guards()?;
        let root = Path::new(&s.root);
        let mut items = vec![];
        let mut bytes = 0u64;
        self.actions.cancel.store(false, Ordering::Release);
        for row in self
            .query(&engine::Query {
                root: s.root.clone(),
                parent: Some(s.root.clone()),
                kind: "file".into(),
                extension: Some("tmp".into()),
                limit: 500,
                ..Default::default()
            })?
            .items
        {
            let p = Path::new(&row.path);
            if !ops::eligible(p, &guards, true)
                || bytes.saturating_add(row.bytes) > 256 * 1024 * 1024
            {
                continue;
            }
            if engine::verify_index(&self.index, root, p).is_err() {
                continue;
            }
            if let Ok(t) =
                Ticket::prepare(root, p, Route::Maintenance, &guards, &self.actions.cancel)
            {
                bytes += t.size();
                items.push(t);
                if items.len() >= 50 {
                    break;
                }
            }
        }
        if !items.is_empty() && self.schedule()?.cleanup && bytes <= 256 * 1024 * 1024 {
            self.run_batch(Batch {
                mode: "auto".into(),
                root: s.root,
                created: Instant::now(),
                id: 0,
                token: 0,
                items,
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Seek, SeekFrom, Write};

    #[test]
    fn journal_lock_excludes_other_handles_and_keeps_writes_append_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transactions.jsonl");
        std::fs::write(&path, b"first\n").unwrap();

        let mut journal = lock_journal(dir.path()).expect("lock transaction journal");
        let another = File::open(&path).unwrap();
        assert!(matches!(
            another.try_lock(),
            Err(std::fs::TryLockError::WouldBlock)
        ));
        journal.seek(SeekFrom::Start(0)).unwrap();
        journal.write_all(b"second\n").unwrap();
        drop(journal);
        assert_eq!(std::fs::read(path).unwrap(), b"first\nsecond\n");
        drop(lock_journal(dir.path()).expect("reacquire transaction journal"));
    }
}
