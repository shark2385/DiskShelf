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
