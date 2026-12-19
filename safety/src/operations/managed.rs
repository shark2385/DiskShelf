//! One checked, journaled mutation per ticket. Only the service keeps tickets.
//! Deserialization is reserved for the local recovery database, never IPC.
use super::maintenance::{maintenance_dir, maintenance_vault};
use super::*;
use serde::{Deserialize, Serialize};

pub const VAULT: &str = ".DiskShelf-Vault";

#[derive(Serialize, Deserialize, Debug)]
pub struct Ticket {
    pub source: PathBuf,
    pub held: PathBuf,
    pub copy: Option<PathBuf>,
    expected: Fingerprint,
    dir: bool,
    maintenance: bool,
    keeper: Option<PathBuf>,
    // v1.0.2 tickets have no durable copy binding. Restoration is safe, but
    // a legacy record never authorizes deleting a migration backup.
    #[serde(default)]
    migration_id: Option<u128>,
    #[serde(default)]
    destination: std::sync::Mutex<Option<Fingerprint>>,
}
pub enum Route {
    Move(PathBuf),
    Isolate,
    Empty,
    Migrate(PathBuf),
    Maintenance,
    Duplicate { keep: PathBuf, hash: String },
}

fn ensure_new(p: &Path, protected: &[PathBuf], temp: Option<&Path>) -> io::Result<()> {
    policy::chain(p, protected, temp, true).map_err(deny)?;
    match p.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        _ => Err(deny("target exists or is inaccessible")),
    }
}
fn ensure_parents(p: &Path, protected: &[PathBuf], temp: Option<&Path>) -> io::Result<()> {
    policy::chain(p, protected, temp, true).map_err(deny)?;
    for dir in p.ancestors().collect::<Vec<_>>().into_iter().rev() {
        if !dir.try_exists()? {
            let _pins = platform::pin(parent(dir)?)?;
            policy::chain(dir, protected, temp, true).map_err(deny)?;
            fs::create_dir(dir)?;
        }
    }
    policy::chain(p, protected, temp, false).map_err(deny)
}
fn inspect(path: &Path, dir: bool, cancel: &AtomicBool) -> io::Result<(File, Fingerprint)> {
    let mut file = platform::exclusive_item(path, dir)?;
    let state = if dir {
        if !platform::empty(&file, path)? {
            return Err(deny("directory no longer empty"));
        }
        Fingerprint {
            id: policy::identity(&file).map_err(deny)?,
            size: 0,
            modified: file.metadata()?.modified()?,
            sha256: String::new(),
        }
    } else {
        fingerprint(&mut file, cancel)?
    };
    Ok((file, state))
}
pub fn has_vault(p: &Path) -> bool {
    p.iter().any(|v| v.eq_ignore_ascii_case(VAULT))
}
/// Keep this guard alive through the Windows shell operation. No caller
/// receives a grant to overwrite an existing path or to restore into a vault.
pub fn pin_restore_parent(path: &Path, protected: &[PathBuf]) -> io::Result<impl Sized> {
    if has_vault(path) {
        return Err(deny("reserved destination"));
    }
    ensure_new(path, protected, None)?;
    let guard = platform::pin(parent(path)?)?;
    ensure_new(path, protected, None)?;
    Ok(guard)
}

#[derive(Serialize, Deserialize)]
struct CopyBinding {
    stage: String,
    migration_id: u128,
    source: PathBuf,
    destination: PathBuf,
    source_id: (u64, u128),
    target: Fingerprint,
}

impl Ticket {
    pub fn prepare(
        root: &Path,
        source: &Path,
        route: Route,
        protected: &[PathBuf],
        cancel: &AtomicBool,
    ) -> io::Result<Self> {
        if !source.starts_with(root) || source == root || has_vault(source) {
            return Err(deny("invalid source"));
        }
        let dir = matches!(route, Route::Empty);
        let maintenance = matches!(route, Route::Maintenance);
        let scope = if maintenance {
            Some(maintenance_dir(source)?)
        } else {
            None
        };
        if maintenance && !eligible(source, protected, false) {
            return Err(deny("cleanup rule changed"));
        }
        policy::chain(source, protected, scope.as_deref(), false).map_err(deny)?;
        if dir && !crate::visible_empty_directory(root, source, protected) {
            return Err(deny("not an eligible empty folder"));
        }
        let (_file, expected) = inspect(source, dir, cancel)?;
        let mut copy = None;
        let mut keeper = None;
        let held = if let Route::Move(dest) = route {
            if has_vault(&dest) {
                return Err(deny("invalid target"));
            }
            dest
        } else {
            match route {
                Route::Migrate(dest) => {
                    if has_vault(&dest) {
                        return Err(deny("invalid target"));
                    }
                    ensure_new(&dest, protected, None)?;
                    copy = Some(dest);
                }
                Route::Duplicate { keep, hash } => {
                    if hash != expected.sha256
                        || !keep.starts_with(root)
                        || keep == source
                        || has_vault(&keep)
                    {
                        return Err(deny("duplicate changed"));
                    }
                    keeper = Some(keep);
                }
                _ => {}
            }
            let vault = if maintenance {
                maintenance_vault()?
            } else {
                parent(source)?.join(VAULT)
            };
            vault.join(format!("{:x}-{:x}.hold", expected.id.0, expected.id.1))
        };
        ensure_new(&held, protected, scope.as_deref())?;
        let t = Self {
            source: source.to_owned(),
            held,
            migration_id: copy
                .as_ref()
                .map(|_| {
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_nanos())
                        .map_err(io::Error::other)
                })
                .transpose()?,
            destination: std::sync::Mutex::default(),
            copy,
            expected,
            dir,
            maintenance,
            keeper,
        };
        t.check_keeper(protected, cancel)?;
        Ok(t)
    }
    pub fn size(&self) -> u64 {
        self.expected.size
    }
    pub fn digest(&self) -> &str {
        &self.expected.sha256
    }
    fn check_keeper(&self, protected: &[PathBuf], cancel: &AtomicBool) -> io::Result<Option<File>> {
        let Some(keep) = &self.keeper else {
            return Ok(None);
        };
        policy::chain(keep, protected, None, false).map_err(deny)?;
        let (file, other) = inspect(keep, false, cancel)?;
        if other.id == self.expected.id || other.sha256 != self.expected.sha256 {
            return Err(deny("retained copy changed"));
        }
        Ok(Some(file))
    }
    fn inside_vault(&self) -> bool {
        let previous = self.source.parent().map(|p| p.join(VAULT));
        let recovery =
            self.maintenance && maintenance_vault().is_ok_and(|p| self.held.parent() == Some(&p));
        !has_vault(&self.source)
            && (self.held.parent() == previous.as_deref() || recovery)
            && self.held.file_name().is_some_and(|n| {
                n == std::ffi::OsStr::new(&format!(
                    "{:x}-{:x}.hold",
                    self.expected.id.0, self.expected.id.1
                ))
            })
    }
    fn is_isolated(&self) -> bool {
        !self.dir && self.inside_vault()
    }
    fn valid_shape(&self) -> bool {
        // A replayed database row is not an arbitrary path capability.
        let special = [
            self.dir,
            self.maintenance,
            self.keeper.is_some(),
            self.copy.is_some(),
        ];
        if has_vault(&self.source) || special.into_iter().filter(|v| *v).count() > 1 {
            return false;
        }
        if self
            .copy
            .as_ref()
            .is_some_and(|p| has_vault(p) || *p == self.source)
            || self
                .keeper
                .as_ref()
                .is_some_and(|p| has_vault(p) || *p == self.source)
        {
            return false;
        }
        if special.contains(&true) || has_vault(&self.held) {
            self.inside_vault()
        } else {
            self.held != self.source
        }
    }
    pub fn can_purge(&self) -> bool {
        self.copy.is_none() && self.is_isolated()
    }
    pub fn can_finalize(&self) -> bool {
        self.is_isolated()
            && !self.maintenance
            && self.keeper.is_none()
            && self.migration_id.is_some()
            && self
                .copy
                .as_deref()
                .is_some_and(|p| !has_vault(p) && p != self.source)
            && self
                .destination
                .lock()
                .is_ok_and(|d| d.as_ref().is_some_and(|fp| self.matches_copy(fp)))
    }
    fn matches_copy(&self, fp: &Fingerprint) -> bool {
        fp.id != self.expected.id
            && fp.size == self.expected.size
            && fp.sha256 == self.expected.sha256
    }
    pub fn free(&self) -> Option<u64> {
        platform::free(self.source.parent()?).ok()
    }
    // A migration copies bytes to a different inode. The digest alone
    // cannot establish that the destination is still the published object.
    fn bind_copy(&self, output: &File, dest: &Path, log: &mut File) -> io::Result<()> {
        let binding = CopyBinding {
            stage: "copy-bound".into(),
            migration_id: self.migration_id.ok_or_else(|| deny("unbound migration"))?,
            source: self.source.clone(),
            destination: dest.to_owned(),
            source_id: self.expected.id,
            target: Fingerprint {
                id: policy::identity(output).map_err(deny)?,
                modified: output.metadata()?.modified()?,
                size: output.metadata()?.len(),
                sha256: self.expected.sha256.clone(),
            },
        };
        if !self.matches_copy(&binding.target) {
            return Err(deny("invalid migration copy"));
        }
        serde_json::to_writer(&mut *log, &binding)?;
        writeln!(log)?;
        log.sync_all()?;
        *self
            .destination
            .lock()
            .map_err(|_| deny("copy binding unavailable"))? = Some(binding.target);
        Ok(())
    }
    fn recover_binding(&self, mut log: &File) -> io::Result<()> {
        use std::io::{BufRead, BufReader};
        let (Some(dest), Some(id)) = (&self.copy, self.migration_id) else {
            return Ok(());
        };
        let mut binding = self
            .destination
            .lock()
            .map_err(|_| deny("copy binding unavailable"))?;
        if binding.is_some() {
            return Ok(());
        }
        log.rewind()?;
        let mut reader = BufReader::new(log);
        loop {
            // Bounded even if an interrupted or damaged journal has no newline.
            let mut row = Vec::new();
            if reader
                .by_ref()
                .take(2_097_152)
                .read_until(b'\n', &mut row)?
                == 0
            {
                break;
            }
            if row.last() != Some(&b'\n') {
                return Err(deny("incomplete journal record"));
            }
            if let Ok(b) = serde_json::from_slice::<CopyBinding>(&row) {
                if b.stage == "copy-bound"
                    && b.source == self.source
                    && b.destination == *dest
                    && b.migration_id == id
                    && b.source_id == self.expected.id
                    && self.matches_copy(&b.target)
                {
                    *binding = Some(b.target);
                    return Ok(());
                }
            }
        }
        Ok(())
    }
    fn verified_destination(
        &self,
        protected: &[PathBuf],
        cancel: &AtomicBool,
    ) -> io::Result<(impl Sized, File)> {
        let dest = self.copy.as_deref().ok_or_else(|| deny("missing target"))?;
        policy::chain(dest, protected, None, false).map_err(deny)?;
        let pins = platform::pin(parent(dest)?)?;
        ensure_new(&partial_path(dest, &self.expected)?, protected, None)?;
        let (output, actual) = inspect(dest, false, cancel)?;
        #[cfg(windows)]
        platform::require_single_stream(&output)?;
        if !self.matches_copy(&actual)
            || !self
                .destination
                .lock()
                .is_ok_and(|d| d.as_ref().is_some_and(|expected| expected.id == actual.id))
        {
            return Err(deny("migration copy identity or digest changed"));
        }
        Ok((pins, output))
    }
    /// A migration whose destination has become suspect may still have
    /// a fully intact original in the vault. Never derive a finalize grant
    /// from this check; restore reopens the backup and refuses any conflict.
    pub fn can_rescue(&self, protected: &[PathBuf]) -> bool {
        self.copy.is_some()
            && self.valid_shape()
            && self.is_isolated()
            && ensure_new(&self.source, protected, None).is_ok()
            && self.source.parent().is_some_and(|dir| dir.is_dir())
            && policy::chain(&self.held, protected, None, false).is_ok()
            && inspect(&self.held, false, &AtomicBool::new(false))
                .is_ok_and(|(_, v)| v == self.expected)
    }
    pub fn locate(&self) -> &'static str {
        self.locate_with(&[])
    }
    pub fn reconcile(&self, log: &File, protected: &[PathBuf]) -> &'static str {
        if self.recover_binding(log).is_err() {
            return "unknown";
        }
        self.locate_with(protected)
    }
    fn locate_with(&self, protected: &[PathBuf]) -> &'static str {
        if !self.valid_shape() {
            return "unknown";
        }
        let scope = if self.maintenance {
            let Ok(dir) = maintenance_dir(&self.source) else {
                return "unknown";
            };
            Some(dir)
        } else {
            None
        };
        let cancel = AtomicBool::new(false);
        let matches = |p: &Path| {
            policy::chain(p, protected, scope.as_deref(), false).is_ok()
                && inspect(p, self.dir, &cancel).is_ok_and(|(_, v)| v == self.expected)
        };
        let held = matches(&self.held);
        let original = matches(&self.source);
        if held == original {
            return "unknown";
        }
        if let Some(dest) = &self.copy {
            let Ok(temp) = partial_path(dest, &self.expected) else {
                return "unknown";
            };
            if ensure_new(&temp, protected, None).is_err() {
                return "unknown";
            }
            if ensure_new(dest, protected, None).is_err() {
                // A published destination with the source still in place is
                // an interrupted migration (or a restore before SQLite commit).
                // Keep both and flag the extra copy for manual inspection.
                if original || self.verified_destination(protected, &cancel).is_err() {
                    return "unknown";
                }
            } else if held || self.can_finalize() {
                return "unknown";
            }
        }
        if held {
            "held"
        } else {
            "original"
        }
    }
    pub fn recovery_detail(&self) -> String {
        if let Some(dest) = &self.copy {
            if let Ok(part) = partial_path(dest, &self.expected) {
                if ensure_new(&part, &[], None).is_err() {
                    return format!("Check partial copy / 请检查临时副本 · {}", part.display());
                }
            }
            return format!(
                "Check migration target / 请检查迁移目标 · {}",
                dest.display()
            );
        }
        "Check original and recovery paths / 请检查原路径和恢复路径".into()
    }
    pub fn apply(
        &self,
        action: &str,
        protected: &[PathBuf],
        log: &mut File,
        cancel: &AtomicBool,
    ) -> io::Result<()> {
        running(cancel)?;
        if !self.valid_shape() {
            return Err(deny("invalid recovery ticket"));
        }
        let scope = if self.maintenance {
            Some(maintenance_dir(&self.source)?)
        } else {
            None
        };
        let temp = scope.as_deref();
        if action == "apply" && self.maintenance && !eligible(&self.source, protected, false) {
            return Err(deny("no longer eligible"));
        }
        let (from, to) = match action {
            "apply" => (&self.source, &self.held),
            "copy" => (
                &self.source,
                self.copy
                    .as_ref()
                    .ok_or_else(|| deny("missing destination"))?,
            ),
            "restore" | "purge" | "finalize" => (&self.held, &self.source),
            _ => return Err(deny("invalid action")),
        };
        policy::chain(from, protected, temp, false).map_err(deny)?;
        let _src = platform::pin(parent(from)?)?;
        let _keep = if action == "apply" || action == "purge" {
            self.check_keeper(protected, cancel)?
        } else {
            None
        };
        let (mut file, live) = inspect(from, self.dir, cancel)?;
        if live != self.expected {
            return Err(deny("identity or content changed"));
        }
        if self.maintenance && action == "apply" {
            file.rewind()?;
            if !maintenance::eligible_handle(parent(from)?, from, &file, false) {
                return Err(deny("locked file is no longer eligible"));
            }
        }
        let write = |log: &mut File, stage: &str| {
            record(
                log,
                stage,
                &self.source,
                &self.held,
                self.copy.as_deref(),
                &self.expected,
            )
        };
        if action == "copy" {
            // No source rename, deletion or quarantine on this route. The only
            // disposable object is our still-open private staging file.
            #[cfg(windows)]
            platform::require_single_stream(&file)?;
            ensure_new(to, protected, None)?;
            ensure_parents(parent(to)?, protected, None)?;
            let output =
                verified_copy(&mut file, to, &self.expected, log, from, protected, cancel)?;
            if fingerprint(&mut file, cancel)? != self.expected {
                return Err(deny("source changed during copy"));
            }
            self.bind_copy(&output, to, log)?;
            return write(log, "copied");
        }
        if action == "finalize" {
            if !self.can_finalize() {
                return Err(deny("no verified migration binding"));
            }
            ensure_new(&self.source, protected, None)?;
            #[cfg(windows)]
            platform::require_single_stream(&file)?;
            // Hold the destination file and ancestors exclusively until the
            // source backup disposal and final journal flush have completed.
            let _target = self.verified_destination(protected, cancel)?;
            write(log, "finalize-request")?;
            running(cancel)?;
            platform::dispose(file, from)?;
            return write(log, "finalized");
        }
        if action == "purge" {
            if !self.can_purge() {
                return Err(deny("only isolated files may be purged"));
            }
            #[cfg(windows)]
            platform::require_single_stream(&file)?;
            write(log, "purge-request")?;
            running(cancel)?;
            platform::dispose(file, from)?;
            return write(log, "purged");
        }
        ensure_new(to, protected, temp)?;
        write(
            log,
            if action == "apply" {
                "move-request"
            } else {
                "restore-request"
            },
        )?;
        if action == "apply" {
            ensure_parents(parent(to)?, protected, temp)?;
        }
        let _dst = platform::pin(parent(to)?)?;
        let _verified = if action == "apply" {
            if let Some(dest) = &self.copy {
                #[cfg(windows)]
                platform::require_single_stream(&file)?;
                ensure_parents(parent(dest)?, protected, None)?;
                let output = verified_copy(
                    &mut file,
                    dest,
                    &self.expected,
                    log,
                    from,
                    protected,
                    cancel,
                )?;
                if fingerprint(&mut file, cancel)? != self.expected {
                    return Err(deny("source changed during copy"));
                }
                self.bind_copy(&output, dest, log)?;
                Some(output)
            } else {
                None
            }
        } else {
            None
        };
        running(cancel)?;
        ensure_new(to, protected, temp)?;
        if self.dir && !platform::empty(&file, from)? {
            return Err(deny("folder changed"));
        }
        platform::rename(&file, from, to)?;
        write(
            log,
            if action == "apply" {
                "preserved"
            } else {
                "restored"
            },
        )
    }
}
#[cfg(test)]
mod tests {
    use super::maintenance::eligible_under;
    use super::*;
    #[test]
    fn cleanup_rules_filter_extensions_ages_protection_and_links() {
        let b = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let temp = b.path().join("Temp");
        let cache = b.path().join("D3DSCache");
        for p in [&temp, &cache] {
            fs::create_dir(p).unwrap();
        }
        for (parent, name, days, manual, auto) in [
            (&temp, "unrelated.pdf", 80, false, false),
            (&temp, "recent.tmp", 6, false, false),
            (&temp, "old.TMP", 9, true, false),
            (&temp, "expired.tmp", 31, true, true),
            (&cache, "part.bin", 22, false, false),
            (&cache, "shader.cache", 31, true, true),
        ] {
            let file = parent.join(name);
            fs::write(&file, b"temporary text").unwrap();
            #[cfg(windows)]
            super::super::tests::own_fixture(&file);
            File::options()
                .write(true)
                .open(&file)
                .unwrap()
                .set_modified(SystemTime::now() - std::time::Duration::from_secs(86400 * days))
                .unwrap();
            assert_eq!(eligible_under(parent, &file, &[], false), manual, "{name}");
            assert_eq!(eligible_under(parent, &file, &[], true), auto, "{name}");
            assert!(!eligible_under(
                parent,
                &file,
                std::slice::from_ref(parent),
                false
            ));
            assert!(!eligible(&file, &[], true)); // the actual unattended path requires a trusted LocalAppData root
            fs::hard_link(&file, b.path().join(name)).unwrap();
            assert!(!eligible_under(parent, &file, &[], false));
        }
    }
}
