//! Platform-neutral IPC service. Only the desktop adapter can issue a grant
//! after native volume discovery or a trusted system directory picker.
//! The UI proposes indexed selections. Rust seals each checked batch before approval.
mod actions;
mod rules;
pub use actions::{Change, Outcome, Proposal, Request, Schedule};
mod plans;
mod report;
mod store;
mod weather;
pub use weather::Weather;

use ds_engine::{self as engine, Control, Duplicate, Page, Progress, Query, Snapshot, Volume};
pub use plans::{Plan, PlanRequest};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};
pub use store::Activity;
pub type Result<T> = std::result::Result<T, String>;

fn lock<T>(mutex: &Mutex<T>) -> Result<MutexGuard<'_, T>> {
    mutex
        .lock()
        .map_err(|_| "A previous worker failed. Restart DiskShelf.".into())
}

#[derive(Serialize, Debug)]
pub struct History {
    #[serde(flatten)]
    pub snapshot: Snapshot,
    pub total: Option<u64>,
    pub free: Option<u64>,
}

pub struct Service {
    folder: PathBuf,
    index: PathBuf,
    store: store::Store,
    temp: Option<PathBuf>,
    job: Mutex<Job>,
    // Prevent concurrent index changes during a streamed export.
    export: Mutex<()>,
    actions: actions::Actions,
    // Only the most recent completed duplicate result is retained.
    duplicates: Mutex<Option<(String, engine::DuplicateIndex)>>,
}

#[derive(Serialize, Debug)]
pub struct Status {
    pub sequence: u64,
    pub task: String,
    pub root: String,
    pub state: &'static str,
    pub error: String,
    pub progress: Progress,
}

struct Job {
    sequence: u64,
    task: String,
    root: String,
    state: &'static str,
    error: String,
    control: Control,
    cancellation_requested: bool,
}

impl Default for Job {
    fn default() -> Self {
        Self {
            sequence: 0,
            task: String::new(),
            root: String::new(),
            state: "idle",
            error: String::new(),
            control: Control::default(),
            cancellation_requested: false,
        }
    }
}

impl Job {
    fn active(&self) -> bool {
        matches!(self.state, "running" | "paused")
    }
}

impl Service {
    pub fn new(folder: PathBuf, temp: Option<PathBuf>) -> Result<Self> {
        std::fs::create_dir_all(&folder).map_err(|_| "Unable to create local storage")?;
        check_local(&folder, true)?;
        let store = store::Store::open(&folder.join("settings.sqlite3"))?;
        Ok(Self {
            index: folder.join("index.sqlite3"),
            actions: actions::Actions::open(&folder)?,
            folder,
            store,
            temp,
            job: Mutex::new(Job::default()),
            export: Mutex::new(()),
            duplicates: Mutex::new(None),
        })
    }

    pub fn volumes(&self) -> Result<Vec<Volume>> {
        let volumes = engine::volumes()?;
        for volume in &volumes {
            if let Ok(key) = engine::scope_key(Path::new(&volume.root)) {
                self.store.remember(&key)?;
            }
        }
        Ok(volumes)
    }

    /// Called only by a native picker or trusted Windows known-folder lookup.
    pub fn grant_folder(&self, path: &Path) -> Result<String> {
        check_local(path, true)?;
        let root = path.to_str().ok_or("Unsupported directory name")?;
        if ds_safety::operations::has_vault(path) {
            return Err("Protected recovery folder".into());
        }
        self.store.remember(&engine::scope_key(path)?)?;
        Ok(root.to_owned())
    }
    pub fn temp_folder(&self) -> Result<String> {
        self.grant_folder(self.temp.as_deref().ok_or("Temporary folder unavailable")?)
    }
    fn authorized(&self, root: &str) -> Result<()> {
        if root.len() > 32768
            || !self
                .store
                .authorized(&engine::scope_key(Path::new(root))?)?
        {
            return Err("Select this folder with the system picker first".into());
        }
        Ok(())
    }
    pub fn get_settings(&self) -> Result<String> {
        self.store.settings()
    }
    pub fn save_settings(&self, json: &str) -> Result<()> {
        let _guard = self
            .export
            .try_lock()
            .map_err(|_| "Operation in progress")?;
        rules::validate_saved(json)?;
        self.store.save(json)
    }
    pub fn logs(&self) -> Result<Vec<Activity>> {
        self.store.logs()
    }

    pub fn history(&self, root: &str) -> Result<Vec<History>> {
        self.authorized(root)?;
        engine::history(&self.index, Path::new(root))?
            .into_iter()
            .map(|snapshot| {
                let capacity = self.store.capacity(root, snapshot.at)?;
                Ok(History {
                    snapshot,
                    total: capacity.map(|c| c.0),
                    free: capacity.map(|c| c.1),
                })
            })
            .collect()
    }

    pub fn query(&self, q: &Query) -> Result<Page> {
        self.authorized(&q.root)?;
        if q.search.len() > 32768
            || q.kind.len() > 64
            || q.parent.as_ref().is_some_and(|p| p.len() > 32768)
            || q.prefix.as_ref().is_some_and(|p| p.len() > 32768)
        {
            return Err("Invalid search".into());
        }
        if q.kind == "empty" {
            return self.empty_folders(q);
        }
        engine::query(&self.index, q)
    }

    fn empty_folders(&self, q: &Query) -> Result<Page> {
        let mut protected: Vec<PathBuf> = self
            .store
            .preferences()?
            .protected
            .into_iter()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect();
        protected.push(self.folder.clone());
        let root = Path::new(&q.root);
        engine::empty_query(&self.index, q, |item| {
            ds_safety::visible_empty_directory(root, Path::new(&item.path), &protected)
        })
    }

    pub fn for_explorer(&self, root: &str, path: &str) -> Result<PathBuf> {
        self.authorized(root)?;
        let p = Path::new(path);
        if !p.starts_with(root) || engine::lookup(&self.index, Path::new(root), p)?.is_none() {
            return Err("Choose an item from the current index".into());
        }
        check_local(p, false)?;
        Ok(p.to_owned())
    }

    pub fn duplicates(&self, root: &str) -> Result<Vec<Duplicate>> {
        Ok(self.duplicate_page(root, 0, "savings", None)?.items)
    }

    pub fn duplicate_page(
        &self,
        root: &str,
        offset: u64,
        sort: &str,
        hash: Option<&str>,
    ) -> Result<engine::DuplicatePage> {
        self.authorized(root)?;
        let key = engine::scope_key(Path::new(root))?;
        let index = lock(&self.duplicates)?;
        let Some((_, groups)) = index.as_ref().filter(|(scope, _)| *scope == key) else {
            return Ok(engine::DuplicatePage::default());
        };
        groups.page(offset, sort, hash).map_err(|e| e.to_string())
    }

    pub fn visit_duplicates(
        &self,
        root: &str,
        visitor: impl FnMut(&str, bool, engine::Entry) -> Result<()>,
    ) -> Result<()> {
        self.authorized(root)?;
        let key = engine::scope_key(Path::new(root))?;
        let index = lock(&self.duplicates)?;
        let (_, groups) = index
            .as_ref()
            .filter(|(scope, _)| *scope == key)
            .ok_or("Check duplicates first")?;
        groups.visit(visitor).map_err(|e| e.to_string())
    }

    pub fn status(&self) -> Result<Status> {
        let job = lock(&self.job)?;
        Ok(Status {
            sequence: job.sequence,
            task: job.task.clone(),
            root: job.root.clone(),
            state: job.state,
            error: job.error.clone(),
            progress: job.control.progress(),
        })
    }

    pub fn control(&self, action: &str) -> Result<()> {
        let mut job = lock(&self.job)?;
        if !job.active() {
            return Err("No active task".into());
        }
        match action {
            "pause" => {
                job.control.pause(true);
                job.state = "paused";
            }
            "resume" => {
                job.control.pause(false);
                job.state = "running";
            }
            // Wait for rollback/worker acknowledgement before accepting a new job.
            "cancel" => {
                job.cancellation_requested = true;
                job.control.cancel();
                job.control.pause(false);
                job.state = "running";
            }
            _ => return Err("Unknown task action".into()),
        }
        Ok(())
    }

    pub fn start(self: &Arc<Self>, root: String, task: String) -> Result<()> {
        self.authorized(&root)?;
        if !matches!(task.as_str(), "scan" | "duplicates") {
            return Err("Invalid task".into());
        }
        let _export = self
            .export
            .try_lock()
            .map_err(|_| "A report is being written")?;
        let mut job = lock(&self.job)?;
        if job.active() {
            return Err("Wait for the current task".into());
        }
        self.store.log(&root, &task, "running")?;
        let control = Control::default();
        *job = Job {
            sequence: job.sequence.wrapping_add(1),
            task: task.clone(),
            root: root.clone(),
            state: "running",
            control: control.clone(),
            cancellation_requested: false,
            error: String::new(),
        };
        let service = self.clone();
        let worker = std::thread::Builder::new()
            .name(format!("diskshelf-{task}"))
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    service.execute(&root, &task, &control)
                }))
                .unwrap_or_else(|_| Err("Worker failed".into()));
                if let Ok(mut job) = lock(&service.job) {
                    job.state = match result {
                        Ok(()) => "done",
                        Err(e)
                            if job.cancellation_requested
                                || e.eq_ignore_ascii_case("cancelled") =>
                        {
                            "cancelled"
                        }
                        Err(e) => {
                            job.error = e;
                            "failed"
                        }
                    };
                    if service.store.log(&root, &task, job.state).is_err() {
                        job.error = "Could not save task history".into();
                    }
                }
            });
        if worker.is_err() {
            job.state = "failed";
            job.error = "Unable to start worker".into();
            self.store.log(&job.root, &job.task, "failed")?;
            return Err(job.error.clone());
        }
        Ok(())
    }

    fn execute(&self, root: &str, task: &str, control: &Control) -> Result<()> {
        let path = Path::new(root);
        check_local(path, true)?;
        if task == "scan" {
            let prefs = self.store.preferences()?;
            let mut excluded: Vec<_> = prefs
                .excluded
                .into_iter()
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .collect();
            excluded.push(self.folder.clone());
            let snapshot = engine::scan(
                &self.index,
                path,
                &excluded,
                prefs.threads.unwrap_or(4),
                control,
            )?;
            *lock(&self.duplicates)? = None;
            if let Some(volume) = engine::volumes().ok().and_then(|list| {
                list.into_iter()
                    .find(|v| root.to_lowercase().starts_with(&v.root.to_lowercase()))
            }) {
                self.store
                    .remember_capacity(root, snapshot.at, volume.total, volume.free)?;
            }
        } else {
            *lock(&self.duplicates)? = None;
            let key = engine::scope_key(path)?;
            let groups = engine::duplicate_index(&self.index, path, control)?;
            if engine::scope_key(path)? != key {
                return Err("Drive changed during verification".into());
            }
            *lock(&self.duplicates)? = Some((key, groups));
        }
        Ok(())
    }
}

/// Reject remote namespaces and substituted ancestors before using a path
/// issued earlier. The engine and plan policy perform their own file checks.
fn check_local(path: &Path, dir: bool) -> Result<()> {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("A local absolute path is required".into());
    }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
        let Some(Component::Prefix(prefix)) = path.components().next() else {
            return Err("Invalid drive".into());
        };
        let Prefix::Disk(letter) = prefix.kind() else {
            return Err("Choose a local drive".into());
        };
        let drive = [u16::from(letter), 58, 92, 0];
        // SAFETY: static-length drive designator terminated with a NUL.
        if !matches!(unsafe { GetDriveTypeW(drive.as_ptr()) }, 2 | 3 | 5 | 6) {
            return Err("Choose a local drive".into());
        }
    }
    for part in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let info = part.symlink_metadata().map_err(|_| "Path unavailable")?;
        if info.is_symlink() || ((part != path || dir) && !info.is_dir()) {
            return Err("Path changed or contains a link".into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            use windows_sys::Win32::Storage::FileSystem::{
                FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_REPARSE_POINT,
            };
            if info.file_attributes() & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_REPARSE_POINT) != 0
            {
                return Err("Offline or redirected path".into());
            }
        }
    }
    Ok(())
}

/// Installed-build diagnostic. Never accepts a path or an operation from IPC.
pub fn verify_embedded_scan() -> Result<()> {
    let sandbox = tempfile::tempdir().map_err(|e| e.to_string())?;
    // Windows TEMP may use a DOS short name. The scanner intentionally
    // checks the full opened-file path against the requested path; use the
    // private fixture's long spelling without relaxing that handle check.
    #[cfg(windows)]
    let canonical = sandbox.path().canonicalize().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    let sandbox_path = {
        let name = canonical
            .to_str()
            .ok_or("Unsupported diagnostic folder name")?;
        let local = Path::new(name.strip_prefix(r"\\?\").unwrap_or(name));
        check_local(local, true)?;
        local
    };
    #[cfg(not(windows))]
    let sandbox_path = sandbox.path();
    let dir = sandbox_path.join("磁盘检查");
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let sample = dir.join("只读检查.txt");
    let bytes = b"DiskShelf read-only installation check";
    std::fs::write(&sample, bytes).map_err(|e| e.to_string())?;
    let service = Arc::new(Service::new(sandbox_path.join("local"), None)?);
    let root = service.grant_folder(&dir)?;
    service.start(root.clone(), "scan".into())?;
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(40);
    loop {
        let state = service.status()?;
        if state.state == "done" {
            break;
        }
        if state.state != "running" || std::time::Instant::now() >= limit {
            let _ = service.control("cancel");
            return Err("Installed scan failed".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    let history = service.history(&root)?;
    let snapshot = &history
        .first()
        .ok_or("Installed scan did not produce a snapshot")?
        .snapshot;
    if snapshot.files != 1 || snapshot.bytes != bytes.len() as u64 || snapshot.skipped != 0 {
        return Err(format!(
            "Installed scan expected one {}-byte file; found {} files, {} bytes, {} skipped",
            bytes.len(),
            snapshot.files,
            snapshot.bytes,
            snapshot.skipped
        ));
    }
    if std::fs::read(&sample).map_err(|e| e.to_string())? != bytes {
        return Err("Installed scan did not preserve the test file".into());
    }
    Ok(())
}
#[test]
fn embedded_scan_uses_an_isolated_folder() {
    verify_embedded_scan().unwrap();
}
