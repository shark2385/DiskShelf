//! DiskShelf's read-only plan builder. A serializable row is never a capability.
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};

mod classify;
#[cfg(all(
    feature = "experimental-operations",
    any(windows, all(test, target_os = "linux"))
))]
pub mod operations;
mod policy;
#[cfg(test)]
mod tests;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PlanItem {
    pub path: String,
    pub target: Option<String>,
    pub bytes: u64,
    pub risk: String,
    pub reason: String,
    pub conflict: bool,
    pub recoverable: bool,
}

type Check<T> = Result<T, &'static str>;

impl PlanItem {
    fn set(&mut self, reason: &'static str) {
        self.conflict = reason == "conflict";
        self.reason = reason.into();
        self.risk = match reason {
            "temp_expired" => "low",
            "organize" | "migrate" => "review",
            _ => "blocked",
        }
        .into();
        // The preview cannot promise that the OS will retain a recycled file.
        self.recoverable = self.risk == "review";
    }
}

pub const RULE_TEMP_EXPIRED: &str = "temp_expired";
const TEMP_MIN_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);

struct Policy<'a> {
    root: &'a Path,
    protected: &'a [PathBuf],
    temp: Option<PathBuf>,
}

impl Policy<'_> {
    fn check(
        &self,
        path: &Path,
        row: &mut PlanItem,
        mode: &str,
        target: Option<&Path>,
        group: &str,
    ) -> Check<&'static str> {
        let cleanup = mode == "cleanup";
        let temp = self.temp.as_deref().filter(|p| {
            cleanup
                && path
                    .parent()
                    .is_some_and(|dir| policy::key(dir) == policy::key(p))
        });
        let file = policy::open_source(self.root, path, self.protected, temp)?;
        let meta = file.metadata().map_err(|_| "unavailable")?;
        row.bytes = meta.len();
        let mtime = meta.modified().map_err(|_| "unavailable")?;
        let name = path.file_name().ok_or("outside_scope")?;
        if cleanup {
            if temp.is_none()
                || !path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("tmp"))
                || mtime.elapsed().unwrap_or_default() < TEMP_MIN_AGE
                || classify::bucket("type", path, &file, &meta)? != "Other"
            {
                return Err("not_eligible");
            }
            return Ok(RULE_TEMP_EXPIRED);
        }
        let base = target.unwrap_or(self.root);
        let (dest, reason) = match mode {
            "organize" => (
                base.join(classify::bucket(group, path, &file, &meta)?)
                    .join(name),
                "organize",
            ),
            "migrate" if target.is_some() => (
                base.join(path.strip_prefix(self.root).map_err(|_| "outside_scope")?),
                "migrate",
            ),
            _ => return Err("invalid_target"),
        };
        row.target = Some(dest.to_string_lossy().into_owned());
        policy::check_target(base, &dest, self.protected)?;
        Ok(reason)
    }

    fn rows(
        &self,
        paths: &[PathBuf],
        mode: &str,
        target: Option<&Path>,
        group: &str,
    ) -> Vec<PlanItem> {
        let mut seen = HashMap::<String, usize>::new();
        let mut rows = Vec::<PlanItem>::with_capacity(paths.len());
        for path in paths {
            let mut row = PlanItem {
                path: path.to_string_lossy().into_owned(),
                target: None,
                bytes: 0,
                risk: String::new(),
                reason: String::new(),
                conflict: false,
                recoverable: false,
            };
            let result = self.check(path, &mut row, mode, target, group);
            row.set(result.unwrap_or_else(|reason| reason));
            if row.risk != "blocked" {
                let key = row.target.as_ref().unwrap_or(&row.path).to_lowercase();
                if let Some(index) = seen.insert(key, rows.len()) {
                    // Reject both candidates independently of traversal order.
                    rows[index].set("conflict");
                    row.set("conflict");
                }
            }
            rows.push(row);
        }
        rows
    }
}

/// Build one row per supplied path. The caller must obtain the roots from a
/// trusted picker or an already authorized scan. This API never mutates files.
pub fn preview(
    root: &Path,
    paths: &[PathBuf],
    protected: &[PathBuf],
    mode: &str,
    target: Option<&Path>,
    group: &str,
) -> Vec<PlanItem> {
    Policy {
        root,
        protected,
        temp: policy::local_temp(),
    }
    .rows(paths, mode, target, group)
}

/// Recheck scan-time candidates. Unknown, redirected or no-longer-empty
/// directories are excluded. This is a display filter, never a delete grant.
pub fn visible_empty_directory(root: &Path, path: &Path, protected: &[PathBuf]) -> bool {
    if path == root
        || !path.starts_with(root)
        || policy::chain(path, protected, None, false).is_err()
    {
        return false;
    }
    for ancestor in path.ancestors().take_while(|p| *p != root) {
        if ancestor
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        {
            return false;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            use windows_sys::Win32::Storage::FileSystem::{
                FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM,
            };
            let Ok(meta) = ancestor.symlink_metadata() else {
                return false;
            };
            if meta.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0 {
                return false;
            }
        }
    }
    std::fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
}
