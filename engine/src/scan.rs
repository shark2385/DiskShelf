use crate::{classify, db, path_str, platform, seconds, Control, Entry, Snapshot};
use anyhow::{ensure, Result};
use crossbeam_channel::{bounded, Receiver, Sender, TrySendError};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::{
    fs::{self, ReadDir},
    io::Read,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, SystemTime},
};

struct Record {
    entry: Entry,
    identity: Option<String>,
    links: Option<u64>,
    stamp: Option<String>,
    depth: u64,
    empty: bool,
}

struct Directory {
    path: PathBuf,
    depth: u64,
    children: ReadDir,
    empty: bool,
}
impl Directory {
    fn open(path: PathBuf, depth: u64) -> std::io::Result<Self> {
        platform::check_ancestors(&path)?;
        let children = fs::read_dir(&path)?;
        Ok(Self {
            path,
            depth,
            children,
            empty: true,
        })
    }
}

fn record(file: &Path, depth: u64, empty: bool) -> Result<Record> {
    let name = file
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| anyhow::anyhow!("Invalid file name"))?;
    let meta = file.symlink_metadata()?;
    ensure!(!platform::blocked(&meta), "Offline or reparse entry");
    let mut entry = Entry {
        path: path_str(file)?.into(),
        name: name.into(),
        ..Entry::default()
    };
    let (identity, links, stamp) = if meta.is_dir() {
        entry.dir = true;
        entry.modified = meta.modified().map(seconds).unwrap_or_default();
        entry.created = meta.created().map(seconds).unwrap_or_default();
        entry.kind = "folder".into();
        (None, None, None)
    } else {
        ensure!(meta.is_file(), "Not a regular file");
        let (mut input, physical) = platform::open(file)?;
        let mut header = [0u8; 32];
        let amount = (physical.len.min(header.len() as u64)) as usize;
        input.read_exact(&mut header[..amount])?;
        entry.kind = classify::kind(file, &header[..amount]).into();
        entry.bytes = physical.len;
        entry.allocated = physical.allocated;
        entry.modified = physical.modified;
        entry.created = physical.created;
        (
            Some(physical.id),
            Some(physical.links),
            Some(physical.stamp),
        )
    };
    Ok(Record {
        entry,
        identity,
        links,
        stamp,
        depth,
        empty,
    })
}

fn same_tree(path: &Path, exclude: &Path) -> bool {
    #[cfg(windows)]
    {
        let left = path.to_string_lossy().to_lowercase();
        let right = exclude.to_string_lossy().to_lowercase();
        Path::new(&left).starts_with(right)
    }
    #[cfg(not(windows))]
    {
        path.starts_with(exclude)
    }
}

struct Pool<'a> {
    send: Sender<(PathBuf, u64)>,
    queue: Receiver<(PathBuf, u64)>,
    pending: AtomicUsize,
    ignore: &'a [PathBuf],
    control: &'a Control,
}
impl Pool<'_> {
    /// Never wait for space on the directory queue. When saturated, descend
    /// locally, using at most one open iterator per level of the current path.
    fn worker(&self, sink: Sender<Record>) {
        while self.control.running() && self.pending.load(Ordering::Acquire) > 0 {
            let Ok((path, depth)) = self.queue.recv_timeout(Duration::from_millis(10)) else {
                continue;
            };
            let mut stack = vec![];
            match Directory::open(path, depth) {
                Ok(d) => stack.push(d),
                Err(_) => self.control.skip(),
            }
            while let Some(current) = stack.last_mut() {
                if !self.control.running() {
                    return;
                }
                let (path, depth, empty) = match current.children.next() {
                    None => {
                        let done = stack.pop().expect("directory stack is nonempty");
                        if done.depth == 0 {
                            continue;
                        }
                        (done.path, done.depth, done.empty)
                    }
                    Some(row) => {
                        current.empty = false;
                        let Ok(row) = row else {
                            self.control.skip();
                            continue;
                        };
                        let path = row.path();
                        let depth = current.depth + 1;
                        if row.file_name().eq_ignore_ascii_case(".DiskShelf-Vault")
                            || self.ignore.iter().any(|exclude| same_tree(&path, exclude))
                            || path.to_str().is_none()
                        {
                            self.control.skip();
                            continue;
                        }
                        let Ok(info) = path.symlink_metadata() else {
                            self.control.skip();
                            continue;
                        };
                        if platform::blocked(&info) {
                            self.control.skip();
                            continue;
                        }
                        if info.is_dir() {
                            self.pending.fetch_add(1, Ordering::AcqRel);
                            if let Err(TrySendError::Full((path, depth))) =
                                self.send.try_send((path, depth))
                            {
                                self.pending.fetch_sub(1, Ordering::AcqRel);
                                match Directory::open(path, depth) {
                                    Ok(d) => stack.push(d),
                                    Err(_) => self.control.skip(),
                                }
                            }
                            continue;
                        }
                        (path, depth, false)
                    }
                };
                match record(&path, depth, empty) {
                    Ok(r) => {
                        if sink.send(r).is_err() {
                            return;
                        }
                    }
                    Err(_) => self.control.skip(),
                }
            }
            self.pending.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

fn collect(
    con: &Connection,
    id: i64,
    root: &str,
    rx: Receiver<Record>,
    control: &Control,
) -> Result<u64> {
    // Reuse unchanged rows (and their hash hints) on refresh. A temporary
    // set records membership in this walk without rewriting every row.
    let incremental: bool = con.query_row(
        "SELECT EXISTS(SELECT 1 FROM entries WHERE scope=?)",
        [id],
        |r| r.get(0),
    )?;
    con.execute_batch("CREATE TEMP TABLE seen(id INTEGER PRIMARY KEY)")?;
    let mut reuse=con.prepare(
        "SELECT id FROM entries WHERE scope=? AND path=? AND parent=? AND kind=? AND dir=? AND empty=?
         AND identity IS ? AND links IS ? AND stamp IS ? AND modified=? AND created=?
         AND (dir OR (bytes=? AND allocated IS ?))")?;
    let mut stale_path =
        con.prepare("DELETE FROM entries WHERE scope=? AND path=? AND id NOT IN seen")?;
    let mut stale_identity =
        con.prepare("DELETE FROM entries WHERE scope=? AND identity=? AND id NOT IN seen")?;
    let mut mark = con.prepare("INSERT OR IGNORE INTO seen VALUES(?)")?;
    let mut insert=con.prepare(
        "INSERT INTO entries(scope,path,parent,name,kind,dir,empty,bytes,allocated,modified,created,depth,identity,links,stamp)
        VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?) ON CONFLICT DO NOTHING")?;
    let mut max_depth = 0;
    for r in rx {
        control.check()?;
        let e = r.entry;
        let parent = if r.depth == 1 {
            root
        } else {
            path_str(
                Path::new(&e.path)
                    .parent()
                    .ok_or_else(|| anyhow::anyhow!("Missing parent"))?,
            )?
        };
        let existing = if incremental {
            reuse
                .query_row(
                    params![
                        id,
                        e.path,
                        parent,
                        e.kind,
                        e.dir,
                        r.empty,
                        r.identity,
                        r.links,
                        r.stamp,
                        e.modified,
                        e.created,
                        e.bytes,
                        e.allocated
                    ],
                    |row| row.get::<_, i64>(0),
                )
                .optional()?
        } else {
            None
        };
        let row_id = if let Some(row_id) = existing {
            row_id
        } else {
            if incremental {
                stale_path.execute(params![id, e.path])?;
                if let Some(identity) = r.identity.as_ref() {
                    stale_identity.execute(params![id, identity])?;
                }
            }
            let changed = insert.execute(params![
                id,
                e.path,
                parent,
                e.name,
                e.kind,
                e.dir,
                r.empty,
                e.bytes,
                e.allocated,
                e.modified,
                e.created,
                r.depth,
                r.identity,
                r.links,
                r.stamp
            ])?;
            if changed == 0 {
                control.skip();
                continue;
            }
            con.last_insert_rowid()
        };
        if incremental && mark.execute([row_id])? == 0 {
            control.skip();
            continue;
        }
        if e.dir {
            max_depth = max_depth.max(r.depth);
            control.0.dirs.fetch_add(1, Ordering::Relaxed);
        } else {
            control.count(e.bytes);
        }
    }
    control.check()?;
    if incremental {
        con.execute("DELETE FROM entries WHERE scope=? AND id NOT IN seen", [id])?;
    }
    Ok(max_depth)
}

fn finish(
    con: &Connection,
    scope: i64,
    root: &str,
    depth: u64,
    control: &Control,
) -> Result<Snapshot> {
    let mut aggregate=con.prepare(
        "UPDATE entries AS e SET (bytes,allocated,files,dirs)=(
            SELECT coalesce(sum(bytes),0),
            CASE WHEN count(allocated)=count(*) THEN coalesce(sum(allocated),0) END,
            coalesce(sum(CASE WHEN dir THEN files ELSE 1 END),0), coalesce(sum(CASE WHEN dir THEN dirs+1 ELSE 0 END),0)
            FROM entries AS c WHERE c.scope=e.scope AND c.parent=e.path)
         WHERE e.scope=? AND e.depth=? AND e.dir")?;
    for level in (1..=depth).rev() {
        control.check()?;
        aggregate.execute(params![scope, level])?;
    }
    let p = control.progress();
    let at = seconds(SystemTime::now());
    let allocated:Option<u64>=con.query_row(
        "SELECT CASE WHEN count(*)=count(allocated) THEN coalesce(sum(allocated),0) END FROM entries WHERE scope=? AND NOT dir",
        [scope],|r|r.get(0))?;
    con.execute(
        "INSERT INTO snapshots(scope,at,bytes,allocated,files,dirs,skipped) VALUES(?,?,?,?,?,?,?)",
        params![scope, at, p.bytes, allocated, p.files, p.dirs, p.skipped],
    )?;
    let sid = con.last_insert_rowid();
    con.execute(
        "INSERT INTO buckets(snapshot,kind,bytes,files)
        SELECT ?,kind,sum(bytes),count(*) FROM entries WHERE scope=? AND NOT dir GROUP BY kind",
        params![sid, scope],
    )?;
    let types = db::read_types(con, sid)?;
    con.execute("INSERT INTO directory_summary SELECT ?,count(*) FROM entries WHERE scope=? AND parent=? AND dir",params![sid,scope,root])?;
    con.execute("INSERT INTO directory_sizes SELECT ?,name,bytes,files FROM entries WHERE scope=? AND parent=? AND dir ORDER BY bytes DESC,name LIMIT 32",params![sid,scope,root])?;
    let (directory_count, directories) = db::read_directories(con, sid)?;
    Ok(Snapshot {
        directory_count,
        directories,
        root: root.into(),
        at,
        bytes: p.bytes,
        allocated,
        files: p.files,
        dirs: p.dirs,
        skipped: p.skipped,
        types,
    })
}

pub fn scan(
    db: &Path,
    root: &Path,
    excluded: &[PathBuf],
    threads: usize,
    control: &Control,
) -> Result<Snapshot> {
    control.check()?;
    ensure!(
        root.is_absolute()
            && !root
                .components()
                .any(|x| x == std::path::Component::ParentDir),
        "Invalid scan root"
    );
    ensure!(
        !excluded.iter().any(|p| same_tree(root, p)),
        "Root is excluded"
    );
    platform::check_ancestors(root)?;
    fs::read_dir(root)?;
    let mut ignore = excluded.to_vec();
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let mut name = db.as_os_str().to_owned();
        name.push(suffix);
        ignore.push(name.into());
    }
    let mut con = db::connect(db)?;
    let watcher = control.clone();
    con.progress_handler(8192, Some(move || !watcher.running()))?;
    let tx = con.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let key = path_str(root)?;
    let scope_key = db::scope_key(root)?;
    tx.execute("INSERT OR IGNORE INTO roots(path) VALUES(?)", [&scope_key])?;
    let id: i64 = tx.query_row("SELECT id FROM roots WHERE path=?", [&scope_key], |r| {
        r.get(0)
    })?;
    let (send, queue) = bounded(128);
    let pool = Pool {
        send,
        queue,
        pending: AtomicUsize::new(1),
        ignore: &ignore,
        control,
    };
    pool.send.send((root.to_owned(), 0))?;
    let depth = thread::scope(|s| {
        let (tx_rows, rx) = bounded(512);
        for _ in 0..threads.clamp(1, 8) {
            let channel = tx_rows.clone();
            let shared = &pool;
            s.spawn(move || shared.worker(channel));
        }
        drop(tx_rows);
        let result = collect(&tx, id, key, rx, control);
        if result.is_err() {
            control.cancel();
        }
        result
    })?;
    control.check()?;
    // An unplugged or replaced root must not overwrite the last good scan.
    platform::check_ancestors(root)?;
    fs::read_dir(root)?;
    let snapshot = finish(&tx, id, key, depth, control)?;
    control.check()?;
    ensure!(
        db::scope_key(root)? == scope_key,
        "Drive changed during scan"
    );
    tx.commit()?;
    Ok(snapshot)
}
