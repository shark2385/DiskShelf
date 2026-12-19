//! Integration tests use independent, disposable source and private data trees.
//! No scan, export, delete or move targets normal user data.
use diskshelf::{PlanRequest, Service};
use ds_engine::Query;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

struct Sandbox {
    base: TempDir,
    root: String,
    service: Arc<Service>,
}
impl Sandbox {
    fn new() -> Self {
        let base = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let root = base.path().join("sample");
        fs::create_dir(&root).unwrap();
        let service = Arc::new(Service::new(base.path().join("data"), None).unwrap());
        let root = service.grant_folder(&root).unwrap();
        Self {
            base,
            root,
            service,
        }
    }
    fn file(&self, name: &str) -> PathBuf {
        Path::new(&self.root).join(name)
    }
    fn plan(&self) -> PlanRequest {
        PlanRequest {
            root: self.root.clone(),
            mode: "organize".into(),
            target: None,
            group: "type".into(),
            offset: 0,
            limit: 1,
            paths: vec![],
        }
    }
    fn wait_for(&self, expect: &str) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let status = self.service.status().unwrap();
            if !matches!(status.state, "running" | "paused") {
                assert_eq!(status.state, expect, "{}", status.error);
                return;
            }
            assert!(Instant::now() < deadline, "Task timed out");
            thread::sleep(Duration::from_millis(10));
        }
    }
    fn task(&self, kind: &str) {
        self.service.start(self.root.clone(), kind.into()).unwrap();
        self.wait_for("done");
    }
}

#[test]
fn settings_data_is_local_persistent_and_cannot_authorize_roots() {
    let case = Sandbox::new();
    let other = case.base.path().join("data");
    let other = other.to_str().unwrap();
    assert_eq!(case.service.get_settings().unwrap(), "{}");
    let settings = serde_json::json!({"lang":"zh-CN","threads":2,"_mica":true,"defaultRoot":other});
    case.service.save_settings(&settings.to_string()).unwrap();
    assert!(case.service.save_settings(r#"{"threads":4096}"#).is_err());
    assert!(case.service.save_settings(r#"{"threads":0}"#).is_err());
    assert!(case.service.save_settings("null").is_err());
    let reopened = Arc::new(Service::new(case.base.path().join("data"), None).unwrap());
    let restored: Value = serde_json::from_str(&reopened.get_settings().unwrap()).unwrap();
    assert_eq!(restored["lang"], "zh-CN");
    assert_eq!(restored["threads"], 2);
    assert!(restored.get("_mica").is_none());
    assert!(reopened.start(other.into(), "scan".into()).is_err());
    assert!(reopened.history(&case.root).unwrap().is_empty());
    assert!(reopened.start(case.root.clone(), "delete".into()).is_err());
    assert!(reopened.temp_folder().is_err());
}

#[test]
fn task_history_scan_exclusions_rechecks_and_duplicate_invalidation() {
    let case = Sandbox::new();
    fs::write(case.file("one.txt"), b"12345").unwrap();
    fs::write(case.file("two.txt"), b"12345").unwrap();
    fs::write(case.file("excluded.bin"), b"12345").unwrap();
    let settings = serde_json::json!({"excluded":[case.file("excluded.bin")],"threads":2});
    case.service.save_settings(&settings.to_string()).unwrap();
    case.task("scan");
    let history = case.service.history(&case.root).unwrap();
    assert_eq!(history[0].snapshot.files, 2);
    assert_eq!(history[0].snapshot.bytes, 10);
    let page = case
        .service
        .query(&Query {
            root: case.root.clone(),
            limit: 1,
            ..Query::default()
        })
        .unwrap();
    assert_eq!(page.total, 2);
    assert_eq!(page.items.len(), 1);
    let path = case.file("one.txt");
    let selected = case
        .service
        .for_explorer(&case.root, path.to_str().unwrap())
        .unwrap();
    assert_eq!(selected, path);
    assert!(case
        .service
        .for_explorer(&case.root, case.file("excluded.bin").to_str().unwrap())
        .is_err());
    case.task("duplicates");
    let groups = case.service.duplicates(&case.root).unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].items.len(), 2);
    fs::remove_file(&path).unwrap();
    assert!(case
        .service
        .for_explorer(&case.root, path.to_str().unwrap())
        .is_err());
    case.task("scan");
    assert!(case.service.duplicates(&case.root).unwrap().is_empty());
    assert_eq!(case.service.history(&case.root).unwrap().len(), 2);
    let logs = serde_json::to_value(case.service.logs().unwrap()).unwrap();
    assert_eq!(logs[0]["state"], "done");
    assert_eq!(logs[0]["task"], "scan");
    assert_eq!(logs[2]["task"], "duplicates");
}

#[test]
fn explicit_preview_does_not_trust_webview_paths_or_unregistered_targets() {
    let case = Sandbox::new();
    let document = case.file("document.txt");
    fs::write(&document, b"keep this").unwrap();
    case.task("scan");
    let mut req = case.plan();
    req.target = Some(case.base.path().to_str().unwrap().into());
    assert!(case.service.plan(req).is_err());
    let mut req = case.plan();
    req.paths.push(
        case.file("../data/settings.sqlite3")
            .to_str()
            .unwrap()
            .into(),
    );
    assert!(case.service.plan(req).is_err());
    let mut req = case.plan();
    req.paths.push(document.to_str().unwrap().into());
    let settings = serde_json::json!({"protected":[&document]});
    case.service.save_settings(&settings.to_string()).unwrap();
    let plan = case.service.plan(req).unwrap();
    assert_eq!(plan.total, 1);
    assert_eq!(plan.items[0].risk, "blocked");
    assert_eq!(plan.bytes, 0);
    let mut req = case.plan();
    req.mode = "cleanup".into();
    assert_eq!(case.service.plan(req).unwrap().total, 0);
    assert_eq!(fs::read(document).unwrap(), b"keep this");
    assert_eq!(fs::read_dir(&case.root).unwrap().count(), 1);
}

#[test]
fn reports_do_not_overwrite_or_leave_partial_files() {
    let case = Sandbox::new();
    fs::write(case.file("=2+2.txt"), b"test").unwrap();
    let json = case.base.path().join("report.json");
    let csv = case.base.path().join("report.csv");
    assert!(case.service.export_to(&case.root, "json", &json).is_err());
    case.task("scan");
    case.service.export_to(&case.root, "json", &json).unwrap();
    case.service.export_to(&case.root, "csv", &csv).unwrap();
    let values: Value = serde_json::from_slice(&fs::read(&json).unwrap()).unwrap();
    assert_eq!(values[0]["bytes"], 4);
    let contents = fs::read_to_string(&csv).unwrap();
    assert!(contents.contains("\"'=2+2.txt\""));
    assert!(case.service.export_to(&case.root, "json", &csv).is_err());
    assert!(case.service.export_to(&case.root, "csv", &csv).is_err());
    assert_eq!(fs::read_to_string(&csv).unwrap(), contents);
    assert_eq!(fs::read_dir(case.base.path()).unwrap().count(), 4);
}

#[test]
fn pause_cancel_preserves_last_committed_snapshot() {
    let case = Sandbox::new();
    fs::write(case.file("before.txt"), b"old").unwrap();
    case.task("scan");
    for i in 0..128 {
        fs::write(case.file(&format!("{i}.txt")), b"changed").unwrap();
    }
    case.service
        .start(case.root.clone(), "scan".into())
        .unwrap();
    case.service.control("pause").unwrap();
    assert_eq!(case.service.status().unwrap().state, "paused");
    assert!(case
        .service
        .start(case.root.clone(), "duplicates".into())
        .is_err());
    case.service.control("cancel").unwrap();
    case.wait_for("cancelled");
    let history = case.service.history(&case.root).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].snapshot.files, 1);
    assert!(case.service.control("resume").is_err());
}

#[cfg(unix)]
#[test]
fn swapped_directory_links_are_refused() {
    let case = Sandbox::new();
    let folder = case.file("inside");
    fs::create_dir(&folder).unwrap();
    let item = folder.join("example.txt");
    fs::write(&item, b"test").unwrap();
    case.task("scan");
    let moved = case.base.path().join("outside");
    fs::rename(&folder, &moved).unwrap();
    std::os::unix::fs::symlink(moved, &folder).unwrap();
    assert!(case
        .service
        .for_explorer(&case.root, item.to_str().unwrap())
        .is_err());
    assert!(case.service.grant_folder(&folder).is_err());
}

#[test]
fn empty_folder_filter_checks_protection_and_current_contents() {
    let case = Sandbox::new();
    for name in ["show", "locked", "Windows", ".hidden", "changed"] {
        fs::create_dir(case.file(name)).unwrap();
    }
    case.task("scan");
    fs::write(case.file("changed/new.txt"), b"new").unwrap();
    case.service
        .save_settings(&serde_json::json!({"protected":[case.file("locked")]}).to_string())
        .unwrap();
    let page = case
        .service
        .query(&Query {
            root: case.root.clone(),
            kind: "empty".into(),
            limit: 100,
            ..Query::default()
        })
        .unwrap();
    assert_eq!(page.total, 1);
    assert_eq!(page.items[0].name, "show");
}
impl Sandbox {
    fn request(&self, mode: &str, names: &[&str]) -> diskshelf::Request {
        diskshelf::Request {
            mode: mode.into(),
            root: self.root.clone(),
            paths: names
                .iter()
                .map(|n| self.file(n).display().to_string())
                .collect(),
            ..Default::default()
        }
    }
    fn commit(&self, r: diskshelf::Request) -> diskshelf::Outcome {
        let p = self.service.prepare_changes(r).unwrap();
        assert!(p.blocked.is_empty(), "{:?}", p.blocked);
        self.service
            .commit_changes(p.token, "DELETE", |_, _, _| true)
            .unwrap()
    }
    fn undo(&self, id: i64) -> diskshelf::Outcome {
        let mut r = self.request("restore", &[]);
        r.id = id;
        self.commit(r)
    }
    fn write_owned(&self, name: &str, data: &[u8]) {
        let p = self.file(name);
        fs::write(&p, data).unwrap();
        #[cfg(windows)]
        Self::own_fixture(&p);
    }

    #[cfg(windows)]
    fn own_fixture(path: &Path) {
        if std::env::var_os("GITHUB_ACTIONS").is_some() {
            assert!(std::process::Command::new("takeown.exe")
                .arg("/F")
                .arg(path)
                .status()
                .unwrap()
                .success());
        }
    }
}
#[test]
fn quarantine_restore_restart_conflict_and_explicit_purge() {
    let c = Sandbox::new();
    c.write_owned("原稿.txt", b"important");
    c.task("scan");
    let req = || c.request("quarantine", &["原稿.txt"]);
    let p = c.service.prepare_changes(req()).unwrap();
    assert_eq!(p.items.len(), 1, "{:?}", p.blocked);
    assert!(c
        .service
        .commit_changes(p.token, "", |_, _, _| false)
        .is_err());
    assert!(c
        .service
        .commit_changes(p.token, "", |_, _, _| true)
        .is_err());
    assert!(c.file("原稿.txt").exists());
    let result = c.commit(req());
    assert_eq!(result.done, 1, "{:?}", result.errors);
    let row = c.service.changes(0).unwrap().remove(0);
    assert_eq!(fs::read(&row.held).unwrap(), b"important");
    c.task("scan");
    assert_eq!(c.service.history(&c.root).unwrap()[0].snapshot.files, 0);
    let db = rusqlite::Connection::open(c.base.path().join("data/changes.sqlite3")).unwrap();
    db.execute("UPDATE changes SET status='pending'", [])
        .unwrap();
    let restarted = Service::new(c.base.path().join("data"), None).unwrap();
    assert_eq!(restarted.reconcile().unwrap(), 1);
    fs::write(&row.source, b"new").unwrap();
    assert_eq!(c.undo(row.id).done, 0);
    assert_eq!(fs::read(&row.source).unwrap(), b"new");
    fs::rename(&row.source, c.file("conflict")).unwrap();
    assert_eq!(c.undo(row.id).done, 1);
    assert_eq!(fs::read(&row.source).unwrap(), b"important");
    c.task("scan");
    assert_eq!(c.commit(req()).done, 1);
    let mut r = c.request("purge", &[]);
    r.id = c.service.changes(0).unwrap()[0].id;
    let p = c
        .service
        .prepare_changes(c.request_for_id("purge", r.id))
        .unwrap();
    assert!(c
        .service
        .commit_changes(p.token, "", |_, _, _| true)
        .is_err());
    assert!(row.held.exists());
    let o = c.commit(r);
    assert_eq!(o.done, 1, "{:?}", o.errors);
    assert!(!row.held.exists());
    assert_eq!(fs::read(c.file("conflict")).unwrap(), b"new");
}
impl Sandbox {
    fn request_for_id(&self, mode: &str, id: i64) -> diskshelf::Request {
        let mut r = self.request(mode, &[]);
        r.id = id;
        r
    }
}
#[test]
fn rename_rules_batch_conflicts_and_protection() {
    let c = Sandbox::new();
    for name in ["x.txt", "y.txt"] {
        c.write_owned(name, name.as_bytes());
    }
    c.task("scan");
    let rename = || {
        let mut r = c.request("rename", &["x.txt", "y.txt"]);
        r.pattern = "项目-{n}-{name}".into();
        r
    };
    let p = c.service.prepare_changes(rename()).unwrap();
    assert_eq!(p.items.len(), 2, "{:?}", p.blocked);
    fs::write(c.file("项目-001-x.txt"), b"never replace").unwrap();
    let o = c
        .service
        .commit_changes(p.token, "", |_, _, _| true)
        .unwrap();
    assert_eq!(o.done, 1, "{:?}", o.errors);
    assert_eq!(
        fs::read(c.file("项目-001-x.txt")).unwrap(),
        b"never replace"
    );
    assert_eq!(fs::read(c.file("项目-002-y.txt")).unwrap(), b"y.txt");
    let mut r = c.request("custom", &["x.txt"]);
    r.pattern = "Notes".into();
    r.group = "txt".into();
    assert_eq!(c.commit(r).done, 1);
    assert_eq!(fs::read(c.file("Notes/x.txt")).unwrap(), b"x.txt");
    c.task("scan");
    let name = Path::new("Notes").join("x.txt");
    let p = c
        .service
        .prepare_changes(c.request("quarantine", &[name.to_str().unwrap()]))
        .unwrap();
    c.service
        .save_settings(&serde_json::json!({"protected":[c.file("Notes")]}).to_string())
        .unwrap();
    assert_eq!(
        c.service
            .commit_changes(p.token, "", |_, _, _| true)
            .unwrap()
            .done,
        0
    );
    assert!(c.file("Notes/x.txt").exists());
}
#[test]
fn duplicates_recheck_retained_copy_and_empty_directory() {
    let c = Sandbox::new();
    for n in ["a", "b"] {
        c.write_owned(n, b"equal")
    }
    fs::create_dir(c.file("empty")).unwrap();
    #[cfg(windows)]
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        assert!(std::process::Command::new("takeown.exe")
            .arg("/F")
            .arg(c.file("empty"))
            .status()
            .unwrap()
            .success());
    }
    c.task("scan");
    c.task("duplicates");
    let mut r = c.request("duplicate", &["b"]);
    r.keep = c.file("a").display().to_string();
    let p = c.service.prepare_changes(r).unwrap();
    assert_eq!(p.items.len(), 1, "{:?}", p.blocked);
    fs::write(c.file("a"), b"other").unwrap();
    assert_eq!(
        c.service
            .commit_changes(p.token, "", |_, _, _| true)
            .unwrap()
            .done,
        0
    );
    assert!(c.file("b").exists());
    let result = c.commit(c.request("empty", &["empty"]));
    assert_eq!(result.done, 1, "{:?}", result.errors);
    assert!(!c.file("empty").exists());
    assert_eq!(c.undo(c.service.changes(0).unwrap()[0].id).done, 1);
    assert!(c.file("empty").is_dir());
}
#[test]
fn migration_verifies_bytes_and_undo_keeps_copy() {
    let c = Sandbox::new();
    c.write_owned("source.txt", b"checksum");
    let output = c.base.path().join("target");
    fs::create_dir(&output).unwrap();
    c.task("scan");
    let mut r = c.request("migrate", &["source.txt"]);
    r.target = Some(c.service.grant_folder(&output).unwrap());
    let o = c.commit(r);
    assert_eq!(o.done, 1, "{:?}", o.errors);
    assert_eq!(fs::read(output.join("source.txt")).unwrap(), b"checksum");
    assert_eq!(c.undo(c.service.changes(0).unwrap()[0].id).done, 1);
    assert_eq!(
        fs::read(output.join("source.txt")).unwrap(),
        fs::read(c.file("source.txt")).unwrap()
    );
}
#[test]
fn scheduler_is_persistent_and_rejects_unsafe_auto_roots() {
    let c = Sandbox::new();
    let mut s = diskshelf::Schedule {
        root: c.root.clone(),
        minutes: 60,
        cleanup: true,
        ..Default::default()
    };
    assert!(c.service.set_schedule(s.clone()).is_err());
    s.cleanup = false;
    c.service.set_schedule(s).unwrap();
    assert!(c.service.schedule().unwrap().next > 0);
    let db = rusqlite::Connection::open(c.base.path().join("data/changes.sqlite3")).unwrap();
    db.execute("UPDATE timer SET json=json_set(json,'$.next',0)", [])
        .unwrap();
    c.service.tick_with_policy(false).unwrap();
    c.wait_for("done");
    assert_eq!(c.service.history(&c.root).unwrap().len(), 1);
}
#[test]
fn explicit_moves_reject_protected_paths_links_and_changed_files() {
    let c = Sandbox::new();
    let output = c.base.path().join("target");
    fs::create_dir(&output).unwrap();
    for n in ["a.txt", "b.txt", "c.txt"] {
        c.write_owned(n, n.as_bytes());
    }
    c.task("scan");
    let mut r = c.request("move", &["a.txt", "b.txt", "c.txt"]);
    r.target = Some(c.service.grant_folder(&output).unwrap());
    let p = c.service.prepare_changes(r).unwrap();
    assert_eq!(p.items.len(), 3, "{:?}", p.blocked);
    fs::hard_link(c.file("a.txt"), c.file("linked")).unwrap();
    fs::write(c.file("b.txt"), b"edited").unwrap();
    let result = c
        .service
        .commit_changes(p.token, "", |_, _, _| true)
        .unwrap();
    assert_eq!(result.done, 1, "{:?}", result.errors);
    assert_eq!(fs::read(c.file("a.txt")).unwrap(), b"a.txt");
    assert_eq!(fs::read(c.file("b.txt")).unwrap(), b"edited");
    assert_eq!(fs::read(output.join("c.txt")).unwrap(), b"c.txt");
    let id = c
        .service
        .changes(0)
        .unwrap()
        .into_iter()
        .find(|r| r.status == "held")
        .unwrap()
        .id;
    assert_eq!(c.undo(id).done, 1);
    assert_eq!(fs::read(c.file("c.txt")).unwrap(), b"c.txt");
}
#[test]
fn cancelled_batch_and_invalid_template_never_modify_files() {
    let c = Sandbox::new();
    c.write_owned("a.txt", b"abc");
    c.task("scan");
    let mut r = c.request("rename", &["a.txt"]);
    r.pattern = "../unsafe".into();
    assert!(c.service.prepare_changes(r).unwrap().items.is_empty());
    let p = c
        .service
        .prepare_changes(c.request("quarantine", &["a.txt"]))
        .unwrap();
    c.service.cancel_changes();
    assert_eq!(
        c.service
            .commit_changes(p.token, "", |_, _, _| true)
            .unwrap()
            .done,
        0
    );
    assert_eq!(fs::read(c.file("a.txt")).unwrap(), b"abc");
}
#[test]
#[cfg(target_os = "linux")]
fn migrate_between_real_filesystems_if_available() {
    use std::os::unix::fs::MetadataExt;
    let c = Sandbox::new();
    let Ok(shm) = fs::metadata("/dev/shm") else {
        return;
    };
    if shm.dev() == fs::metadata(&c.root).unwrap().dev() {
        return;
    }
    let output = tempfile::tempdir_in("/dev/shm").unwrap();
    let content = vec![42u8; 2 * 1024 * 1024];
    c.write_owned("独立目录.txt", &content);
    c.task("scan");
    let mut r = c.request("migrate", &["独立目录.txt"]);
    r.target = Some(c.service.grant_folder(output.path()).unwrap());
    let o = c.commit(r);
    assert_eq!(o.done, 1, "{:?}", o.errors);
    let dest = output.path().join("独立目录.txt");
    assert_eq!(fs::read(&dest).unwrap(), content);
    let id = c.service.changes(0).unwrap()[0].id;
    assert_eq!(c.undo(id).done, 1);
    assert_eq!(fs::read(c.file("独立目录.txt")).unwrap(), content);
    assert_eq!(fs::read(&dest).unwrap(), content);
    println!(
        "Compared bytes of restored source and retained copy across devices {}",
        shm.dev()
    );
}

#[test]
fn non_overwriting_names_batch_restore_and_partial_conflict() {
    let c = Sandbox::new();
    c.write_owned("first.txt", b"one");
    c.write_owned("second.txt", b"two");
    c.write_owned("kept.txt", b"never replace");
    c.task("scan");
    let mut r = c.request("rename", &["first.txt", "second.txt"]);
    r.pattern = "kept".into();
    r.keep_both = true;
    let out = c.commit(r);
    assert_eq!(out.done, 2, "{:?}", out.errors);
    for (file, data) in [
        ("kept.txt", "never replace"),
        ("kept (1).txt", "one"),
        ("kept (2).txt", "two"),
    ] {
        assert_eq!(fs::read_to_string(c.file(file)).unwrap(), data)
    }
    let ids: Vec<_> = c.service.changes(0).unwrap().iter().map(|r| r.id).collect();
    let mut undo = c.request("restore", &[]);
    undo.ids = ids.clone();
    let plan = c.service.prepare_changes(undo).unwrap();
    assert_eq!(plan.items.len(), 2);
    fs::write(c.file("first.txt"), b"new").unwrap();
    let result = c
        .service
        .commit_changes(plan.token, "", |_, n, _| n == 2)
        .unwrap();
    assert_eq!((result.done, result.errors.len()), (1, 1));
    assert_eq!(fs::read(c.file("first.txt")).unwrap(), b"new");
    assert_eq!(fs::read(c.file("kept (1).txt")).unwrap(), b"one");
    assert_eq!(fs::read(c.file("second.txt")).unwrap(), b"two");
    assert!(c
        .service
        .commit_changes(plan.token, "", |_, _, _| true)
        .is_err());
}

#[test]
fn migration_finalization_requires_separate_grant_and_valid_target() {
    let c = Sandbox::new();
    c.write_owned("ok.txt", b"verified");
    c.write_owned("conflict.txt", b"kept");
    let dest = c.base.path().join("other");
    fs::create_dir(&dest).unwrap();
    c.task("scan");
    let mut r = c.request("migrate", &["ok.txt", "conflict.txt"]);
    r.target = Some(c.service.grant_folder(&dest).unwrap());
    assert_eq!(c.commit(r).done, 2);
    // The elevated Windows runner may give newly created copies the group
    // owner. Use individually owned fixtures without changing the guard.
    #[cfg(windows)]
    for name in ["ok.txt", "conflict.txt"] {
        Sandbox::own_fixture(&dest.join(name));
    }
    let db = rusqlite::Connection::open(c.base.path().join("data/changes.sqlite3")).unwrap();
    db.execute("UPDATE changes SET status='pending'", [])
        .unwrap();
    let service = Service::new(c.base.path().join("data"), None).unwrap();
    assert_eq!(service.reconcile().unwrap(), 2);
    for change in service.changes(0).unwrap() {
        assert!(change.finalize && !change.purge);
        assert_eq!(change.status, "held");
        let prepare = || {
            service
                .prepare_changes(c.request_for_id("finalize", change.id))
                .unwrap()
        };
        assert!(service
            .commit_changes(prepare().token, "DELETE", |_, _, _| true)
            .is_err());
        assert!(change.held.exists());
        let token = prepare().token;
        let tampered = change.source.ends_with("conflict.txt");
        if tampered {
            fs::write(dest.join("conflict.txt"), b"edit").unwrap();
        }
        let result = service
            .commit_changes(token, "RELEASE", |_, _, _| true)
            .unwrap();
        if tampered {
            assert_eq!(result.done, 0);
            assert_eq!(fs::read(&change.held).unwrap(), b"kept");
            service.reconcile().unwrap();
            let restore = service
                .prepare_changes(c.request_for_id("restore", change.id))
                .unwrap();
            assert_eq!(
                service
                    .commit_changes(restore.token, "", |_, _, _| true)
                    .unwrap()
                    .done,
                1
            );
            assert_eq!(fs::read(&change.source).unwrap(), b"kept");
            assert_eq!(fs::read(dest.join("conflict.txt")).unwrap(), b"edit");
        } else {
            assert_eq!(result.done, 1, "{:?}", result.errors);
            assert!(!change.held.exists());
            assert_eq!(fs::read(dest.join("ok.txt")).unwrap(), b"verified");
            assert!(service
                .prepare_changes(c.request_for_id("restore", change.id))
                .is_err());
        }
    }
}

#[test]
fn schedules_freeze_rule_consent_and_can_be_disabled_independently() {
    let c = Sandbox::new();
    c.write_owned("move.txt", b"kept");
    let rules = serde_json::json!([{"name":"A","enabled":true,"source":"","extensions":"txt","min":0,"max":0,"days":0,"exclude":"","destination":"Inbox"}]);
    c.service
        .save_settings(&serde_json::json!({"rules":rules}).to_string())
        .unwrap();
    for pattern in [rules.to_string(), String::new()] {
        c.service
            .set_schedule(diskshelf::Schedule {
                minutes: 60,
                root: c.root.clone(),
                pattern,
                ..Default::default()
            })
            .unwrap();
    }
    let tasks = c.service.schedules().unwrap();
    assert_eq!(tasks.len(), 2);
    let db = rusqlite::Connection::open(c.base.path().join("data/changes.sqlite3")).unwrap();
    let due = || {
        db.execute(
            "UPDATE timer SET json=json_set(json,'$.next',0) WHERE id=?",
            [tasks[0].id],
        )
        .unwrap()
    };
    due();
    c.service.tick_scheduled(false, true).unwrap();
    assert_eq!(fs::read(c.file("Inbox/move.txt")).unwrap(), b"kept");
    c.write_owned("second.txt", b"stay");
    c.service.save_settings("{}").unwrap();
    due();
    c.service.tick_scheduled(false, true).unwrap();
    c.wait_for("done");
    assert_eq!(fs::read(c.file("second.txt")).unwrap(), b"stay");
    c.service
        .set_schedule(diskshelf::Schedule {
            id: tasks[0].id,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(c.service.schedule().unwrap().id, tasks[1].id);
}

#[test]
fn verified_copy_never_moves_original_or_replaces_an_existing_file() {
    let c = Sandbox::new();
    c.write_owned("sample.txt", b"source");
    let dest = c.base.path().join("copies");
    fs::create_dir(&dest).unwrap();
    fs::write(dest.join("sample.txt"), b"untouched").unwrap();
    c.task("scan");
    let mut r = c.request("copy", &["sample.txt"]);
    r.target = Some(c.service.grant_folder(&dest).unwrap());
    r.keep_both = true;
    let result = c.commit(r);
    assert_eq!(result.done, 1, "{:?}", result.errors);
    assert_eq!(fs::read(c.file("sample.txt")).unwrap(), b"source");
    assert_eq!(fs::read(dest.join("sample.txt")).unwrap(), b"untouched");
    assert_eq!(fs::read(dest.join("sample (1).txt")).unwrap(), b"source");
    let row = &c.service.changes(0).unwrap()[0];
    assert!(!row.held.exists());
    assert_eq!(row.status, "copied");
    for mode in ["finalize", "restore", "purge"] {
        assert!(c
            .service
            .prepare_changes(c.request_for_id(mode, row.id))
            .is_err())
    }
    let report = c.base.path().join("result.json");
    c.service
        .export_report_to(&c.root, "json", "migration", true, &report)
        .unwrap();
    let data: Value = serde_json::from_slice(&fs::read(report).unwrap()).unwrap();
    assert_eq!(data[0]["status"], "copied");
    assert!(data[0]["source"].is_null() && data[0]["copy"].is_null());
}
