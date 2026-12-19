//! Verified file operations. Experimental shell recycling stays isolated.
//! Requests come from a native, trusted caller, never from serialized rows.
use crate::{policy, preview, PlanItem};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(windows)]
#[path = "windows.rs"]
mod platform;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod platform;

mod maintenance;
mod managed;
pub use maintenance::{cleanup_risk, cleanup_roots, eligible, in_system_temp};
pub use managed::*;

pub enum Intent<'a> {
    Organize {
        output: &'a Path,
        group: &'a str,
    },
    Quarantine {
        vault: &'a Path,
        limit: u64,
    },
    Migrate {
        output: &'a Path,
        vault: &'a Path,
        limit: u64,
    },
    #[cfg(all(windows, feature = "experimental-operations"))]
    Recycle {
        vault: &'a Path,
        limit: u64,
    },
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Eq, PartialEq)]
struct Fingerprint {
    id: (u64, u128),
    size: u64,
    modified: SystemTime,
    sha256: String,
}

/// This value is deliberately opaque and neither serializable nor cloneable.
pub struct Pending {
    row: PlanItem,
    source: PathBuf,
    preserved: PathBuf,
    copy: Option<PathBuf>,
    limit: Option<u64>,
    protected: Vec<PathBuf>,
    expected: Fingerprint,
    cleanup: bool,
    recycle: bool,
}

pub struct Receipt {
    original: PathBuf,
    preserved: PathBuf,
    expected: Fingerprint,
    protected: Vec<PathBuf>,
    cleanup: bool,
}

fn deny(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, reason.to_owned())
}

fn parent(p: &Path) -> io::Result<&Path> {
    p.parent().ok_or_else(|| deny("no parent"))
}

fn running(cancel: &AtomicBool) -> io::Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err(io::Error::other("cancelled"))
    } else {
        Ok(())
    }
}

fn fingerprint(f: &mut File, cancel: &AtomicBool) -> io::Result<Fingerprint> {
    let meta = f.metadata()?;
    policy::safe_kind(&meta).map_err(deny)?;
    if !meta.is_file() || meta.permissions().readonly() {
        return Err(deny("not a writable regular file"));
    }
    let id = policy::identity(f).map_err(deny)?;
    let mut hasher = Sha256::new();
    f.rewind()?;
    let mut buf = [0u8; 64 * 1024];
    let mut bytes = 0u64;
    loop {
        running(cancel)?;
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        bytes += n as u64;
    }
    let after = f.metadata()?;
    if bytes != meta.len() || bytes != after.len() || meta.modified()? != after.modified()? {
        return Err(deny("changed while reading"));
    }
    Ok(Fingerprint {
        id,
        size: bytes,
        modified: meta.modified()?,
        sha256: format!("{:x}", hasher.finalize()),
    })
}

fn validate_vault(vault: &Path, limit: u64, size: u64) -> io::Result<()> {
    let mut total = size;
    for entry in fs::read_dir(vault)? {
        let entry = entry?;
        let meta = fs::symlink_metadata(entry.path())?;
        policy::safe_kind(&meta).map_err(deny)?;
        if !meta.is_file() {
            return Err(deny("vault must be flat"));
        }
        total = total
            .checked_add(meta.len())
            .ok_or_else(|| deny("quota overflow"))?;
    }
    if total > limit {
        return Err(deny("vault capacity exceeded"));
    }
    Ok(())
}

fn validate_dest(dest: &Path, protected: &[PathBuf]) -> io::Result<()> {
    policy::check_target(parent(dest)?, dest, protected).map_err(deny)
}

/// Authorize a single source from a native selection. Every destination folder
/// must already exist. Never auto-create directories through a mutable path.
pub fn prepare(
    root: &Path,
    source: &Path,
    protected: &[PathBuf],
    intent: Intent<'_>,
    cancel: &AtomicBool,
) -> io::Result<Pending> {
    let (mode, output, group, vault, recycle) = match intent {
        Intent::Organize { output, group } => ("organize", Some(output), group, None, false),
        Intent::Quarantine { vault, limit } => ("cleanup", None, "", Some((vault, limit)), false),
        Intent::Migrate {
            output,
            vault,
            limit,
        } => ("migrate", Some(output), "", Some((vault, limit)), false),
        #[cfg(all(windows, feature = "experimental-operations"))]
        Intent::Recycle { vault, limit } => ("cleanup", None, "", Some((vault, limit)), true),
    };
    let mut row = preview(root, &[source.into()], protected, mode, output, group).remove(0);
    if row.risk == "blocked" {
        return Err(deny(&row.reason));
    }
    let cleanup = mode == "cleanup";
    let temp = policy::local_temp().filter(|_| cleanup);
    let mut f = policy::open_source(root, source, protected, temp.as_deref()).map_err(deny)?;
    let expected = fingerprint(&mut f, cancel)?;
    if row.bytes != expected.size {
        return Err(deny("source changed"));
    }
    let dest = row.target.as_ref().map(PathBuf::from);
    let preserved = if let Some((vault, limit)) = vault {
        let key = format!("{:x}-{:x}.hold", expected.id.0, expected.id.1);
        let path = vault.join(key);
        validate_dest(&path, protected)?;
        validate_vault(vault, limit, expected.size)?;
        path
    } else {
        dest.clone().ok_or_else(|| deny("no destination"))?
    };
    validate_dest(&preserved, protected)?;
    if cleanup {
        row.target = Some(preserved.to_string_lossy().into());
        row.recoverable = true;
    }
    let copy = if mode == "migrate" {
        dest
    } else if recycle {
        Some(preserved.clone())
    } else {
        None
    };
    if let Some(path) = &copy {
        validate_dest(path, protected)?;
    }
    if mode == "migrate" && copy.as_ref() == Some(&preserved) {
        return Err(deny("migration cannot target vault"));
    }
    Ok(Pending {
        row,
        source: source.into(),
        preserved,
        copy,
        limit: vault.map(|v| v.1),
        protected: protected.to_vec(),
        expected,
        cleanup,
        recycle,
    })
}

fn record(
    log: &mut File,
    stage: &str,
    original: &Path,
    held: &Path,
    copy: Option<&Path>,
    expected: &Fingerprint,
) -> io::Result<()> {
    let utc_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_millis();
    let value = json!({"utc_ms":utc_ms,"stage":stage,"original":original,"preserved":held,
        "copy":copy, "size":expected.size, "sha256":expected.sha256,
        "volume":expected.id.0, "file_id":format!("{:x}",expected.id.1)});
    writeln!(log, "{value}")?;
    log.sync_all()
}

fn stream_copy(f: &mut impl Read, output: &mut impl Write, cancel: &AtomicBool) -> io::Result<()> {
    let mut block = [0u8; 64 * 1024];
    loop {
        running(cancel)?;
        let n = f.read(&mut block)?;
        if n == 0 {
            break;
        }
        running(cancel)?;
        output.write_all(&block[..n])?;
    }
    Ok(())
}

fn partial_path(dest: &Path, expected: &Fingerprint) -> io::Result<PathBuf> {
    Ok(parent(dest)?.join(format!(
        ".diskshelf-{:x}-{:x}.part",
        expected.id.0, expected.id.1
    )))
}

fn verified_copy(
    f: &mut File,
    dest: &Path,
    expected: &Fingerprint,
    log: &mut File,
    source: &Path,
    protected: &[PathBuf],
    cancel: &AtomicBool,
) -> io::Result<File> {
    let dir = parent(dest)?;
    let _pins = platform::pin(dir)?;
    validate_dest(dest, protected)?;
    let free = platform::free(dir)?;
    ensure_space(free, expected.size)?;
    let temp = partial_path(dest, expected)?;
    validate_dest(&temp, protected)?;
    record(log, "copy-start", source, &temp, Some(dest), expected)?;
    let mut output = platform::create(&temp)?;
    let publish = (|| {
        f.rewind()?;
        stream_copy(f, &mut output, cancel)?;
        output.sync_all()?;
        let result = fingerprint(&mut output, cancel)?;
        if result.size != expected.size || result.sha256 != expected.sha256 {
            return Err(deny("copy failed SHA-256 verification"));
        }
        running(cancel)?;
        validate_dest(dest, protected)?;
        platform::rename(&output, &temp, dest)
    })();
    if let Err(error) = publish {
        // Only discard the unpublished file created by this call, by its
        // still-open handle. Never remove an object found later by name.
        if platform::dispose(output, &temp).is_ok() {
            let _ = record(
                log,
                "partial-discarded",
                source,
                &temp,
                Some(dest),
                expected,
            );
        }
        return Err(error);
    }
    output.sync_all()?;
    record(log, "copy-verified", source, &temp, Some(dest), expected)?;
    Ok(output)
}

fn ensure_space(available: u64, size: u64) -> io::Result<()> {
    if size > available {
        Err(deny("insufficient space"))
    } else {
        Ok(())
    }
}

impl Pending {
    pub fn preview(&self) -> &PlanItem {
        &self.row
    }
    pub fn preserved_path(&self) -> &Path {
        &self.preserved
    }

    /// The host supplies a private append-only journal, current exclusions and
    /// a fresh, per-operation confirmation. Checkpoints are single-use.
    pub fn execute(
        mut self,
        protected: &[PathBuf],
        log: &mut File,
        cancel: &AtomicBool,
        confirm: impl FnOnce(&Self) -> bool,
    ) -> io::Result<Receipt> {
        if !confirm(&self) {
            return Err(deny("not confirmed"));
        }
        running(cancel)?;
        self.protected.extend_from_slice(protected);
        let from = &self.source;
        let held = &self.preserved;
        let _src = platform::pin(parent(from)?)?;
        let _dst = platform::pin(parent(held)?)?;
        let temp = policy::local_temp().filter(|_| self.cleanup);
        if self.cleanup {
            let row = preview(
                parent(from)?,
                std::slice::from_ref(from),
                &self.protected,
                "cleanup",
                None,
                "",
            )
            .remove(0);
            if row.risk != "low" {
                return Err(deny("cleanup rule no longer applies"));
            }
        }
        policy::chain(from, &self.protected, temp.as_deref(), false).map_err(deny)?;
        validate_dest(held, &self.protected)?;
        if let Some(limit) = self.limit {
            validate_vault(parent(held)?, limit, self.expected.size)?;
        }
        let mut f = platform::exclusive(from)?;
        if fingerprint(&mut f, cancel)? != self.expected {
            return Err(deny("source changed"));
        }
        let stage = if self.recycle {
            "recycle-request"
        } else if self.cleanup {
            "quarantine-request"
        } else if self.copy.is_some() {
            "migration-request"
        } else {
            "organize-request"
        };
        record(log, stage, from, held, self.copy.as_deref(), &self.expected)?;
        #[cfg(windows)]
        if self.copy.is_some() {
            platform::require_single_stream(&f)?;
        }
        let _verified = self
            .copy
            .as_deref()
            .map(|dest| {
                verified_copy(
                    &mut f,
                    dest,
                    &self.expected,
                    log,
                    from,
                    &self.protected,
                    cancel,
                )
            })
            .transpose()?;
        running(cancel)?;
        if fingerprint(&mut f, cancel)? != self.expected {
            return Err(deny("source changed after copy"));
        }
        #[cfg(all(windows, feature = "experimental-operations"))]
        let expected = if self.recycle {
            // A separately verified vault copy remains available even if the
            // operating system later empties its Recycle Bin.
            let mut backup = _verified.ok_or_else(|| deny("missing recovery copy"))?;
            let expected = fingerprint(&mut backup, cancel)?;
            record(log, "recycle-backup", from, held, None, &expected)?;
            platform::recycle(f, from)?;
            expected
        } else {
            validate_dest(held, &self.protected)?;
            platform::rename(&f, from, held)?;
            self.expected
        };
        #[cfg(not(all(windows, feature = "experimental-operations")))]
        let expected = {
            validate_dest(held, &self.protected)?;
            platform::rename(&f, from, held)?;
            self.expected
        };
        record(
            log,
            "preserved",
            from,
            held,
            self.copy.as_deref(),
            &expected,
        )?;
        Ok(Receipt {
            original: self.source,
            preserved: self.preserved,
            expected,
            protected: self.protected,
            cleanup: self.cleanup,
        })
    }
}

impl Receipt {
    pub fn originals(&self) -> (&Path, &Path) {
        (&self.original, &self.preserved)
    }

    /// An error leaves the receipt usable for a later, separately confirmed
    /// retry. Restoring a migration leaves the verified destination copy alone.
    pub fn restore(
        &self,
        protected: &[PathBuf],
        log: &mut File,
        cancel: &AtomicBool,
        confirm: impl FnOnce(&Self) -> bool,
    ) -> io::Result<()> {
        if !confirm(self) {
            return Err(deny("restore not confirmed"));
        }
        let from = &self.preserved;
        let to = &self.original;
        let _src = platform::pin(parent(from)?)?;
        let _dst = platform::pin(parent(to)?)?;
        let mut exclusions = self.protected.clone();
        exclusions.extend_from_slice(protected);
        policy::chain(from, &exclusions, None, false).map_err(deny)?;
        let temp = policy::local_temp().filter(|_| self.cleanup);
        if self.cleanup
            && !temp.as_ref().is_some_and(|p| {
                to.parent()
                    .is_some_and(|q| policy::key(p) == policy::key(q))
            })
        {
            return Err(deny("original Temp root changed"));
        }
        policy::chain(to, &exclusions, temp.as_deref(), true).map_err(deny)?;
        if to.try_exists()? {
            return Err(deny("restore conflict"));
        }
        let mut f = platform::exclusive(from)?;
        if fingerprint(&mut f, cancel)? != self.expected {
            return Err(deny("recovery file changed"));
        }
        record(log, "restore-request", to, from, None, &self.expected)?;
        running(cancel)?;
        platform::rename(&f, from, to)?;
        record(log, "restored", to, from, None, &self.expected)
    }
}

#[cfg(test)]
mod tests;
