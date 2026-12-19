//! DiskShelf scan index. The scanner only writes its own local database.
//! Callers select and authorize roots before invoking the engine.
mod classify;
mod db;
mod duplicates;
pub use duplicates::DuplicateIndex;
mod platform;
mod scan;

use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

macro_rules! model {
    ($name:ident { $($key:ident : $value:ty),* $(,)? }) => {
        #[derive(Serialize,Deserialize,Clone,Debug,Default,PartialEq)]
        pub struct $name { $(pub $key: $value),* }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Volume {
    pub root: String,
    pub label: String,
    pub total: u64,
    pub free: u64,
    pub fs: String,
    // Keep volume identity out of IPC, logs and shared cards.
    #[serde(skip)]
    pub identity: String,
}
model!(Entry {path:String,name:String,kind:String,dir:bool,bytes:u64,allocated:Option<u64>,modified:u64,created:u64,files:u64,dirs:u64});
model!(Bucket {
    kind: String,
    bytes: u64,
    files: u64
});
model!(Snapshot {root:String,at:u64,bytes:u64,allocated:Option<u64>,files:u64,dirs:u64,skipped:u64,types:Vec<Bucket>,directory_count:Option<u64>,directories:Vec<Bucket>});
model!(Query {root:String,parent:Option<String>,search:String,kind:String,min:u64,max:Option<u64>,sort:String,desc:bool,offset:u64,limit:u64,before:Option<u64>,after:Option<u64>,prefix:Option<String>,extension:Option<String>});
model!(Page {items:Vec<Entry>,total:u64,bytes:u64,map_bytes:u64});
model!(Duplicate {hash:String,items:Vec<Entry>,savings:u64,count:u64});
model!(DuplicatePage {items:Vec<Duplicate>,total:u64,copies:u64,savings:u64});
model!(Progress {
    files: u64,
    dirs: u64,
    bytes: u64,
    skipped: u64
});

#[derive(Default)]
struct Counters {
    files: AtomicU64,
    dirs: AtomicU64,
    bytes: AtomicU64,
    skipped: AtomicU64,
    paused: AtomicBool,
    cancelled: AtomicBool,
}

/// One control per scan or duplicate job. Cancellation always wins over pause.
#[derive(Default, Clone)]
pub struct Control(Arc<Counters>);

impl Control {
    pub fn pause(&self, value: bool) {
        self.0.paused.store(value, Ordering::Release);
    }
    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::Release);
    }
    fn running(&self) -> bool {
        while self.0.paused.load(Ordering::Acquire) && !self.0.cancelled.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(30));
        }
        !self.0.cancelled.load(Ordering::Acquire)
    }
    fn check(&self) -> anyhow::Result<()> {
        anyhow::ensure!(self.running(), "cancelled");
        Ok(())
    }
    fn skip(&self) {
        self.0.skipped.fetch_add(1, Ordering::Relaxed);
    }
    fn count(&self, bytes: u64) {
        self.0.bytes.fetch_add(bytes, Ordering::Relaxed);
        self.0.files.fetch_add(1, Ordering::Relaxed);
    }
    pub fn progress(&self) -> Progress {
        Progress {
            files: self.0.files.load(Ordering::Relaxed),
            dirs: self.0.dirs.load(Ordering::Relaxed),
            bytes: self.0.bytes.load(Ordering::Relaxed),
            skipped: self.0.skipped.load(Ordering::Relaxed),
        }
    }
}

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn path_str(path: &Path) -> anyhow::Result<&str> {
    path.to_str()
        .ok_or_else(|| anyhow::anyhow!("Unsupported path encoding"))
}
fn error(e: anyhow::Error) -> String {
    e.to_string()
}

pub fn volumes() -> Result<Vec<Volume>, String> {
    platform::volumes().map_err(error)
}
pub fn scan(
    db: &Path,
    root: &Path,
    excluded: &[PathBuf],
    threads: usize,
    control: &Control,
) -> Result<Snapshot, String> {
    scan::scan(db, root, excluded, threads, control).map_err(error)
}
pub fn history(db: &Path, root: &Path) -> Result<Vec<Snapshot>, String> {
    db::history(db, root).map_err(error)
}
pub fn query(db: &Path, q: &Query) -> Result<Page, String> {
    db::query(db, q, None).map_err(error)
}
pub fn scope_key(root: &Path) -> Result<String, String> {
    db::scope_key(root).map_err(error)
}
pub fn empty_query(
    db: &Path,
    q: &Query,
    mut accept: impl FnMut(&Entry) -> bool,
) -> Result<Page, String> {
    db::query(db, q, Some(&mut accept)).map_err(error)
}
pub fn lookup(db: &Path, root: &Path, path: &Path) -> Result<Option<Entry>, String> {
    db::lookup(db, root, path).map_err(error)
}
pub fn duplicate_index(
    db: &Path,
    root: &Path,
    control: &Control,
) -> Result<DuplicateIndex, String> {
    duplicates::detect(db, root, control).map_err(error)
}
/// Convenience accessor for the first page. Interactive clients retain the
/// index and request additional group and member pages as needed.
pub fn duplicates(db: &Path, root: &Path, control: &Control) -> Result<Vec<Duplicate>, String> {
    duplicate_index(db, root, control)?
        .page(0, "savings", None)
        .map(|p| p.items)
        .map_err(error)
}

/// Visit a consistent, path-ordered snapshot without materializing the full
/// index in memory. Dropping the statement ends the read-only transaction.
pub fn visit(
    db: &Path,
    root: &Path,
    mut visitor: impl FnMut(Entry) -> Result<(), String>,
) -> Result<(), String> {
    let con = db::connect(db).map_err(error)?;
    let key = scope_key(root)?;
    let mut stmt = con
        .prepare(&format!(
            "SELECT {} FROM entries WHERE scope=(SELECT id FROM roots WHERE path=?) ORDER BY path",
            db::COLUMNS
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([key], db::entry)
        .map_err(|e| e.to_string())?;
    for row in rows {
        visitor(row.map_err(|e| e.to_string())?)?;
    }
    Ok(())
}
/// Require the very same physical file, length and high-resolution write time
/// seen by the scan. A reused path alone is never sufficient.
pub fn verify_index(db: &Path, root: &Path, path: &Path) -> Result<(), String> {
    let (file, meta) = platform::open(path).map_err(|e| e.to_string())?;
    let con = db::connect(db).map_err(error)?;
    let ok:bool=con.query_row("SELECT EXISTS(SELECT 1 FROM entries WHERE scope=(SELECT id FROM roots WHERE path=?1) AND path=?2 AND links=1 AND identity=?3 AND stamp=?4)",
        rusqlite::params![scope_key(root)?,path.to_str(),meta.id,meta.stamp], |r|r.get(0)).map_err(|e|e.to_string())?;
    drop(file);
    if ok {
        Ok(())
    } else {
        Err("File changed or linked. Rescan first.".into())
    }
}
