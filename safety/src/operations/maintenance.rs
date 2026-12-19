//! Strict, direct-child rules under Windows Known Folders. A path provided
//! by the webview or TEMP environment cannot add new cleanup roots.
use super::*;
use std::ffi::OsStr;

const EXTRA_CACHES: &[&str] = &[
    "AMD/DxCache",
    "AMD/DxcCache",
    "NVIDIA/DXCache",
    "Google/Chrome/User Data/Default/Cache/Cache_Data",
    "Microsoft/Edge/User Data/Default/Cache/Cache_Data",
];

pub fn cleanup_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(t) = policy::local_temp() {
        if let Some(local) = t.parent() {
            roots.push(local.join("D3DSCache"));
            roots.extend(
                EXTRA_CACHES.iter().map(|relative| {
                    local.join(relative.replace('/', std::path::MAIN_SEPARATOR_STR))
                }),
            );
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

pub fn cleanup_risk(path: &Path) -> &'static str {
    let Ok(base) = maintenance_dir(path) else {
        return "blocked";
    };
    if policy::local_temp().is_some_and(|p| p == base) || named(&base, "D3DSCache") {
        "low"
    } else {
        "medium"
    }
}

pub(super) fn maintenance_dir(path: &Path) -> io::Result<PathBuf> {
    let p = parent(path)?;
    cleanup_roots()
        .into_iter()
        .find(|t| policy::key(p) == policy::key(t))
        .ok_or_else(|| deny("outside cleanup rules"))
}

/// Do not store the recovery file in Temp or an application's cache. A
/// different volume fails closed at the non-copying handle rename.
pub(super) fn maintenance_vault() -> io::Result<PathBuf> {
    let local = policy::local_temp().ok_or_else(|| deny("no local storage"))?;
    Ok(parent(&local)?.join("DiskShelf").join(VAULT))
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

fn named(p: &Path, name: &str) -> bool {
    p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name))
}

fn chromium_entry(path: &Path, mut f: &File) -> bool {
    let Some((hash, stream)) = path
        .file_name()
        .and_then(OsStr::to_str)
        .and_then(|name| name.split_once('_'))
    else {
        return false;
    };
    if hash.len() != 16
        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
        || !matches!(stream, "0" | "1")
    {
        return false;
    }
    // Chromium Simple Cache's kSimpleInitialMagicNumber. Skip the index,
    // sparse streams, extensions and any unknown future formats.
    let mut magic = [0; 8];
    f.read_exact(&mut magic).is_ok()
        && magic == 0xfcfb6d1ba7725c30u64.to_le_bytes()
        && f.rewind().is_ok()
}

pub(super) fn eligible_under(
    p: &Path,
    path: &Path,
    protected: &[PathBuf],
    automatic: bool,
) -> bool {
    if path.parent() != Some(p) {
        return false;
    }
    let Ok(f) = policy::open_source(p, path, protected, Some(p)) else {
        return false;
    };
    eligible_handle(p, path, &f, automatic)
}

pub(super) fn eligible_handle(p: &Path, path: &Path, f: &File, automatic: bool) -> bool {
    #[cfg(windows)]
    if platform::check_owner(f).is_err() || platform::require_single_stream(f).is_err() {
        return false;
    }
    let Ok(meta) = f.metadata() else { return false };
    let ext = path.extension().unwrap_or_default();
    let cache = !named(p, "Temp");
    let allowed = if named(p, "D3DSCache") {
        ["cache", "bin", "idx"]
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
    } else if named(p, "Cache_Data") {
        chromium_entry(path, f)
    } else if named(p, "DxCache") || named(p, "DxcCache") {
        let gpu = p.parent();
        if gpu.is_some_and(|d| named(d, "AMD")) {
            ext.eq_ignore_ascii_case("bin")
        } else {
            gpu.is_some_and(|d| named(d, "NVIDIA")) && ext.eq_ignore_ascii_case("nvph")
        }
    } else {
        !cache && ext.eq_ignore_ascii_case("tmp")
    };
    allowed
        && meta
            .modified()
            .ok()
            .and_then(|m| m.elapsed().ok())
            .is_some_and(|a| a.as_secs() >= 86400 * if automatic || cache { 30 } else { 7 })
        && crate::classify::bucket("type", path, f, &meta).is_ok_and(|b| b == "Other")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cache_rules_check_signatures_vendor_names_age_and_parent() {
        let root = crate::tests::sandbox();
        let magic = 0xfcfb6d1ba7725c30u64.to_le_bytes();
        for (folder, name, data, days, ok) in [
            ("Cache_Data", "012345abcdefabcd_0", &magic[..], 31, true),
            ("Cache_Data", "012345abcdefabcd_1", b"%PDF-", 31, false),
            ("Cache_Data", "012345abcdefabcd_s", &magic[..], 31, false),
            ("Cache_Data", "index", &magic[..], 31, false),
            ("Cache_Data", "1234_0", &magic[..], 31, false),
            ("Cache_Data", "0000000000000000_0", &magic[..], 29, false),
            ("NVIDIA/DXCache", "shader.nvph", b"shader", 31, true),
            ("AMD/DxCache", "shader.bin", b"shader", 31, true),
            ("AMD/DxcCache", "file.bin", b"%PDF-", 31, false),
            ("Other/DxCache", "data.bin", b"shader", 31, false),
        ] {
            let folder = root.path().join(folder);
            fs::create_dir_all(&folder).unwrap();
            let path = folder.join(name);
            fs::write(&path, data).unwrap();
            #[cfg(windows)]
            super::super::tests::own_fixture(&path);
            File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(SystemTime::now() - std::time::Duration::from_secs(86400 * days))
                .unwrap();
            assert_eq!(eligible_under(&folder, &path, &[], false), ok, "{name}");
            assert!(!eligible(&path, &[], false));
            assert!(!eligible(&path, &[], true));
            assert!(!eligible_under(root.path(), &path, &[], false));
        }
    }
}
