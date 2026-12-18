//! One checked, journaled mutation per ticket. Only the service keeps tickets.
//! Deserialization is reserved for the local recovery database, never IPC.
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
}
pub enum Route {
    Move(PathBuf),
    Isolate,
    Empty,
    Migrate(PathBuf),
    Maintenance,
    Duplicate { keep: PathBuf, hash: String },
}

pub fn cleanup_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(t) = policy::local_temp() {
        if let Some(local) = t.parent() {
            roots.push(local.join("D3DSCache"));
        }
        roots.push(t);
    }
    #[cfg(windows)]
    if let Some(t) = policy::system_temp() {
        roots.push(t);
    }
    roots
}
pub fn in_system_temp(path: &Path) -> bool {
    path.parent().is_some_and(policy::is_system_temp)
}
fn maintenance_dir(path: &Path) -> io::Result<PathBuf> {
    let p = parent(path)?;
    cleanup_roots()
        .into_iter()
        .find(|t| policy::key(p) == policy::key(t))
        .ok_or_else(|| deny("outside cleanup rules"))
}
pub fn eligible(path: &Path, protected: &[PathBuf], automatic: bool) -> bool {
    let Ok(p) = maintenance_dir(path) else {
        return false;
    };
    if automatic && !policy::local_temp().is_some_and(|t| policy::key(&p) == policy::key(&t)) {
        return false;
    }
    eligible_under(&p, path, protected, automatic)
}
fn eligible_under(p: &Path, path: &Path, protected: &[PathBuf], automatic: bool) -> bool {
    if path.parent() != Some(p) {
        return false;
    }
    let Ok(f) = policy::open_source(p, path, protected, Some(p)) else {
        return false;
    };
    let Ok(meta) = f.metadata() else { return false };
    let ext = path.extension().unwrap_or_default();
    let cache = p
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("D3DSCache"));
    let allowed = if cache {
        ext.eq_ignore_ascii_case("cache")
            || ext.eq_ignore_ascii_case("bin")
            || ext.eq_ignore_ascii_case("idx")
    } else {
        ext.eq_ignore_ascii_case("tmp")
    };
    allowed
        && meta
            .modified()
            .ok()
            .and_then(|m| m.elapsed().ok())
            .is_some_and(|a| a.as_secs() >= 86400 * if automatic || cache { 30 } else { 7 })
        && crate::classify::bucket("type", path, &f, &meta).is_ok_and(|b| b == "Other")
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
            parent(source)?
                .join(VAULT)
                .join(format!("{:x}-{:x}.hold", expected.id.0, expected.id.1))
        };
        ensure_new(&held, protected, scope.as_deref())?;
        let t = Self {
            source: source.to_owned(),
            held,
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
    pub fn can_purge(&self) -> bool {
        !self.dir
            && self.held.parent() == self.source.parent().map(|p| p.join(VAULT)).as_deref()
            && self.held.file_name().is_some_and(|n| {
                n == std::ffi::OsStr::new(&format!(
                    "{:x}-{:x}.hold",
                    self.expected.id.0, self.expected.id.1
                ))
            })
    }
    pub fn free(&self) -> Option<u64> {
        platform::free(self.source.parent()?).ok()
    }
    pub fn locate(&self) -> &'static str {
        let mut state = "unknown";
        for (p, found) in [(&self.source, "original"), (&self.held, "held")] {
            let scope = if self.maintenance {
                maintenance_dir(&self.source).ok()
            } else {
                None
            };
            if policy::chain(p, &[], scope.as_deref(), false).is_ok()
                && inspect(p, self.dir, &AtomicBool::new(false))
                    .is_ok_and(|(_, v)| v == self.expected)
            {
                state = found;
            }
        }
        state
    }
    pub fn apply(
        &self,
        action: &str,
        protected: &[PathBuf],
        log: &mut File,
        cancel: &AtomicBool,
    ) -> io::Result<()> {
        running(cancel)?;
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
            "restore" | "purge" => (&self.held, &self.source),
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
        if action == "purge" {
            if !self.can_purge() {
                return Err(deny("only isolated files may be purged"));
            }
            if let Some(dest) = &self.copy {
                policy::chain(dest, protected, None, false).map_err(deny)?;
                let (_copy, fp) = inspect(dest, false, cancel)?;
                if fp.sha256 != self.expected.sha256 {
                    return Err(deny("migration copy changed"));
                }
                return Err(deny("retain migration backup"));
            }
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
