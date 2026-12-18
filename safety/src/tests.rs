use super::*;
use std::{
    fs::{self, File},
    time::SystemTime,
};

pub(crate) fn sandbox() -> tempfile::TempDir {
    // All fixtures live below this unique directory. Never scan the real
    // system temp folder, even when emulating the cleanup rule.
    tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap()
}

fn organize(root: &Path, file: &Path) -> PlanItem {
    preview(root, &[file.to_owned()], &[], "organize", None, "type").remove(0)
}

#[test]
fn preview_uses_signature_and_never_creates_directories() {
    let tmp = sandbox();
    let root = tmp.path();
    let p = root.join("报告.jpg");
    fs::write(&p, b"%PDF-1.7").unwrap();
    let row = organize(root, &p);
    assert_eq!(row.reason, "organize");
    assert_eq!(row.risk, "review");
    assert_eq!(row.bytes, 8);
    assert_eq!(
        PathBuf::from(row.target.unwrap()),
        root.join("PDF").join("报告.jpg")
    );
    assert!(!root.join("PDF").exists());
    assert_eq!(fs::read(&p).unwrap(), b"%PDF-1.7");
}

#[test]
fn all_buckets_and_unknown_group() {
    let tmp = sandbox();
    let root = tmp.path();
    let p = root.join("note.TXT");
    fs::write(&p, b"hi").unwrap();
    File::options()
        .write(true)
        .open(&p)
        .unwrap()
        .set_modified(
            time::OffsetDateTime::from_unix_timestamp(1_700_000_000)
                .unwrap()
                .into(),
        )
        .unwrap();
    for (group, bucket) in [
        ("year", "2023"),
        ("month", "2023-11"),
        ("extension", "txt"),
        ("size", "Under 1 MiB"),
        ("type", "Documents"),
    ] {
        let row = preview(root, std::slice::from_ref(&p), &[], "organize", None, group).remove(0);
        assert_eq!(
            PathBuf::from(row.target.unwrap()),
            root.join(bucket).join("note.TXT")
        );
    }
    assert_eq!(
        preview(root, &[p], &[], "organize", None, "invalid")[0].reason,
        "invalid_target"
    );
}

#[test]
fn destination_and_internal_case_collisions_block_both() {
    let tmp = sandbox();
    let root = tmp.path();
    fs::create_dir(root.join("other")).unwrap();
    let paths = [root.join("memo.txt"), root.join("other/MEMO.TXT")];
    for path in &paths {
        fs::write(path, b"file").unwrap();
    }
    let rows = preview(root, &paths, &[], "organize", None, "type");
    assert!(rows.iter().all(|row| row.conflict && row.risk == "blocked"));
    fs::create_dir(root.join("Documents")).unwrap();
    fs::write(root.join("Documents/memo.txt"), b"existing").unwrap();
    assert_eq!(organize(root, &paths[0]).reason, "conflict");
}

#[test]
fn path_traversal_reserved_names_and_non_files() {
    let tmp = sandbox();
    let root = tmp.path();
    for text in [
        "../outside.txt",
        "sub/../../another",
        "a:stream",
        "aux.txt",
        "COM2",
        "Nul",
        "space.",
    ] {
        assert_eq!(organize(root, &root.join(text)).reason, "outside_scope");
    }
    assert_eq!(organize(root, root).reason, "unavailable");
    assert_eq!(organize(root, &root.join("missing")).reason, "unavailable");
    assert_eq!(
        organize(root, Path::new("relative")).reason,
        "outside_scope"
    );
    assert_eq!(
        organize(&root.join("dir"), &root.join("directory/a")).reason,
        "outside_scope"
    );
}

#[test]
fn protects_system_app_and_user_paths_in_both_directions() {
    let tmp = sandbox();
    let root = tmp.path();
    for component in [
        "WINDOWS",
        "System32",
        "WinSxS",
        "WindowsApps",
        "Program Files",
        "AppData",
        "EFI",
        "Recovery",
        "steamapps",
        "DriverStore",
        "ProgramData",
        "$Recycle.Bin",
        ".git",
    ] {
        assert_eq!(
            organize(root, &root.join(component).join("safe.txt")).reason,
            "protected"
        );
    }
    let p = root.join("a.txt");
    fs::write(&p, b"text").unwrap();
    for path in [root.into(), root.join("A.TXT"), root.join("Documents")] {
        assert_eq!(
            preview(
                root,
                std::slice::from_ref(&p),
                &[path],
                "organize",
                None,
                "type"
            )[0]
            .reason,
            "protected"
        );
    }
    assert_eq!(
        preview(root, std::slice::from_ref(&p), &[], "migrate", None, "type")[0].reason,
        "invalid_target"
    );
    assert_eq!(
        preview(
            root,
            &[p],
            &[],
            "migrate",
            Some(&root.join("System32")),
            "type"
        )[0]
        .reason,
        "protected"
    );
}

#[test]
fn rejects_read_only_without_attempting_to_change_it() {
    let tmp = sandbox();
    let p = tmp.path().join("read-only.txt");
    fs::write(&p, b"private").unwrap();
    let original = fs::metadata(&p).unwrap().permissions();
    let mut permissions = original.clone();
    permissions.set_readonly(true);
    fs::set_permissions(&p, permissions).unwrap();
    assert_eq!(organize(tmp.path(), &p).reason, "protected");
    assert!(fs::metadata(&p).unwrap().permissions().readonly());
    fs::set_permissions(&p, original).unwrap();
}

#[test]
fn hard_links_are_excluded() {
    let tmp = sandbox();
    let p = tmp.path().join("source.txt");
    fs::write(&p, b"hard-linked").unwrap();
    fs::hard_link(&p, tmp.path().join("alias")).unwrap();
    assert_eq!(organize(tmp.path(), &p).reason, "link");
}

#[test]
fn directory_link_in_source_or_destination_is_rejected() {
    let tmp = sandbox();
    let root = tmp.path();
    let p = root.join("memo.txt");
    fs::write(&p, b"test").unwrap();
    let alias = root.join("Documents");
    #[cfg(unix)]
    std::os::unix::fs::symlink(root, &alias).unwrap();
    #[cfg(windows)]
    junction::create(root, &alias).unwrap();
    assert_eq!(organize(root, &alias.join("memo.txt")).reason, "link");
    assert_eq!(organize(root, &p).reason, "link");
    #[cfg(windows)]
    junction::delete(&alias).unwrap();
}

#[test]
fn only_old_tmp_directly_under_known_temp_is_low_risk() {
    let tmp = sandbox();
    let root = tmp.path();
    let dir = root.join("Temp");
    fs::create_dir(&dir).unwrap();
    let paths = [
        dir.join("old.TMP"),
        dir.join("new.tmp"),
        dir.join("photo.jpg"),
        root.join("old.tmp"),
    ];
    for (i, path) in paths.iter().enumerate() {
        fs::write(path, b"sample").unwrap();
        if i != 1 {
            File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(SystemTime::now() - TEMP_MIN_AGE - Duration::from_secs(3600))
                .unwrap();
        }
    }
    let policy = Policy {
        root,
        protected: &[],
        temp: Some(dir),
    };
    let rows = policy.rows(&paths, "cleanup", None, "type");
    assert_eq!(rows[0].risk, "low");
    assert_eq!(rows[0].reason, RULE_TEMP_EXPIRED);
    assert!(!rows[0].recoverable);
    assert!(rows[1..]
        .iter()
        .all(|r| r.reason == "not_eligible" && r.risk == "blocked"));
    assert!(preview(root, &paths, &[], "cleanup", None, "type")
        .iter()
        .all(|r| r.risk == "blocked"));
}

#[test]
fn stale_tmp_with_personal_media_signature_is_excluded() {
    let tmp = sandbox();
    let path = tmp.path().join("draft.tmp");
    fs::write(&path, b"%PDF-1.7").unwrap();
    File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(SystemTime::now() - TEMP_MIN_AGE - Duration::from_secs(3600))
        .unwrap();
    let policy = Policy {
        root: tmp.path(),
        protected: &[],
        temp: Some(tmp.path().into()),
    };
    assert_eq!(
        policy.rows(&[path], "cleanup", None, "type")[0].reason,
        "not_eligible"
    );
}
