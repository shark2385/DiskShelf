//! All candidate sets stay on disk until their full digest agrees. A cached hash
//! is a sorting hint only: timestamps can be preserved across in-place changes.
use crate::{db, platform, Control, Duplicate, DuplicatePage, Entry};
use anyhow::{ensure, Result};
use rusqlite::{params, Row, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

const CHUNK: usize = 128 * 1024;
const PER_GROUP: u64 = 10;
const GROUPS_PER_PAGE: u64 = 6;

/// The connection owns the temporary result tables. Dropping the last completed
/// run discards them as a unit, including on process termination.
pub struct DuplicateIndex {
    db: rusqlite::Connection,
    scope: i64,
    snapshot: i64,
    total: u64,
    copies: u64,
    savings: u64,
}

struct Candidate {
    entry: Entry,
    identity: String,
    stamp: String,
}
impl Candidate {
    fn row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            entry: db::entry(row)?,
            identity: row.get(10)?,
            stamp: row.get(11)?,
        })
    }
    fn verify(&self, physical: platform::Physical) -> Result<()> {
        ensure!(
            physical.links == 1 && self.identity == physical.id && self.stamp == physical.stamp,
            "Changed since scan"
        );
        Ok(())
    }
    fn open(&self, root: &Path) -> Result<File> {
        let path = Path::new(&self.entry.path);
        ensure!(
            path.starts_with(root)
                && !path
                    .components()
                    .any(|c| c == std::path::Component::ParentDir),
            "Outside scan"
        );
        platform::check_ancestors(
            path.parent()
                .ok_or_else(|| anyhow::anyhow!("Invalid path"))?,
        )?;
        let (file, meta) = platform::open(path)?;
        self.verify(meta)?;
        Ok(file)
    }
    fn digest(
        &self,
        root: &Path,
        full: bool,
        control: &Control,
        buffer: &mut [u8],
    ) -> Result<String> {
        let mut file = self.open(root)?;
        let len = self.entry.bytes;
        let mut sha = Sha256::new();
        if full {
            let mut remaining = len;
            while remaining > 0 {
                control.check()?;
                let n = remaining.min(buffer.len() as u64) as usize;
                file.read_exact(&mut buffer[..n])?;
                sha.update(&buffer[..n]);
                remaining -= n as u64;
            }
        } else {
            // Sample at most 8 KiB, including both ends of large files.
            let n = len.min(4096) as usize;
            file.read_exact(&mut buffer[..n])?;
            sha.update(&buffer[..n]);
            if len > n as u64 {
                let tail = (len - n as u64).min(4096) as usize;
                file.seek(SeekFrom::End(-(tail as i64)))?;
                file.read_exact(&mut buffer[..tail])?;
                sha.update(&buffer[..tail]);
            }
        }
        self.verify(platform::inspect(&file)?)?;
        Ok(format!("{:x}", sha.finalize()))
    }

    fn same_content(
        &self,
        other: &Self,
        root: &Path,
        control: &Control,
        buffer: &mut [u8],
    ) -> Result<()> {
        ensure!(
            self.identity != other.identity && self.entry.bytes == other.entry.bytes,
            "Aliased or changed"
        );
        let mut a = self.open(root)?;
        let mut b = other.open(root)?;
        let (x, y) = buffer.split_at_mut(buffer.len() / 2);
        let mut remaining = self.entry.bytes;
        while remaining != 0 {
            control.check()?;
            let n = remaining.min(x.len() as u64) as usize;
            a.read_exact(&mut x[..n])?;
            b.read_exact(&mut y[..n])?;
            ensure!(x[..n] == y[..n], "Content differs");
            remaining -= n as u64;
        }
        self.verify(platform::inspect(&a)?)?;
        other.verify(platform::inspect(&b)?)?;
        Ok(())
    }
}

pub fn detect(db: &Path, root: &Path, control: &Control) -> Result<DuplicateIndex> {
    control.check()?;
    let mut con = db::connect(db)?;
    let watcher = control.clone();
    con.progress_handler(8192, Some(move || !watcher.running()))?;
    let tx = con.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let scope: i64 = tx.query_row(
        "SELECT id FROM roots WHERE path=?",
        [db::scope_key(root)?],
        |r| r.get(0),
    )?;
    tx.execute_batch(
        "CREATE TEMP TABLE sampled (entry INTEGER PRIMARY KEY, bytes INTEGER, hash TEXT);
        CREATE INDEX sample_groups ON sampled(bytes,hash);
        CREATE TEMP TABLE digested (entry INTEGER PRIMARY KEY, bytes INTEGER, hash TEXT);
        CREATE INDEX digest_groups ON digested(bytes,hash);",
    )?;
    let mut scratch = vec![0u8; CHUNK];
    for (full,table,filter) in [
        (false,"sampled","bytes IN (SELECT bytes FROM entries WHERE scope=?1 AND links=1 AND bytes>0 GROUP BY bytes HAVING count(*)>1)"),
        (true,"digested","id IN (SELECT entry FROM sampled WHERE (bytes,hash) IN (SELECT bytes,hash FROM sampled GROUP BY bytes,hash HAVING count(*)>1))")
    ]{
        let mut select=tx.prepare(&format!("SELECT {},identity,stamp,id FROM entries WHERE scope=?1 AND links=1 AND {filter} ORDER BY bytes,sha256", db::COLUMNS))?;
        let mut insert=tx.prepare(&format!("INSERT INTO {table}(entry,bytes,hash) VALUES(?,?,?)"))?;
        let mut rows=select.query([scope])?;
        while let Some(row)=rows.next()? {
            control.check()?;
            let candidate=Candidate::row(row)?;
            let id:i64=row.get(12)?;
            match candidate.digest(root,full,control,&mut scratch){
                Ok(hash)=>{
                    insert.execute(params![id,candidate.entry.bytes,hash])?;
                    if full {control.count(candidate.entry.bytes);}
                },
                Err(_)=>{control.check()?;control.skip();}
            }
        }
    }
    tx.execute_batch(
        "UPDATE entries AS e SET sha256=(SELECT hash FROM digested WHERE entry=e.id)
        WHERE id IN (SELECT entry FROM digested)",
    )?;
    // A single digest can cover hundreds of thousands of files. Only the
    // reference candidate and the current candidate are kept in memory.
    tx.execute_batch(
        "CREATE TEMP TABLE matches(
            entry INTEGER PRIMARY KEY, hash TEXT NOT NULL, ordinal INTEGER NOT NULL,
            UNIQUE(hash,ordinal));
         CREATE TEMP TABLE groups_found(
            hash TEXT PRIMARY KEY, copies INTEGER NOT NULL, savings INTEGER NOT NULL);",
    )?;
    {
        let mut select = tx.prepare(&format!(
            "SELECT {},identity,stamp,sha256,id FROM entries WHERE scope=? AND id IN (
            SELECT entry FROM digested WHERE (bytes,hash) IN
            (SELECT bytes,hash FROM digested GROUP BY bytes,hash HAVING count(*)>1))
            ORDER BY sha256, path",
            db::COLUMNS
        ))?;
        let mut rows = select.query([scope])?;
        let mut previous = String::new();
        let mut reference: Option<(Candidate, i64)> = None;
        let mut ordinal = 0u64;
        let mut insert = tx.prepare("INSERT INTO matches VALUES(?,?,?)")?;
        while let Some(r) = rows.next()? {
            control.check()?;
            let hash: String = r.get(12)?;
            if previous != hash {
                previous = hash;
                reference = None;
                ordinal = 0;
            }
            let next = Candidate::row(r)?;
            let id: i64 = r.get(13)?;
            if let Some((first, initial)) = &reference {
                if first
                    .same_content(&next, root, control, &mut scratch)
                    .is_ok()
                {
                    if ordinal == 0 {
                        insert.execute(params![initial, previous, 0])?;
                    }
                    ordinal += 1;
                    insert.execute(params![id, previous, ordinal])?;
                } else {
                    control.check()?;
                    control.skip();
                }
            } else if next.open(root).is_ok() {
                reference = Some((next, id));
            } else {
                control.skip();
            }
        }
    }
    tx.execute_batch(
        "INSERT INTO groups_found
            SELECT hash,count(*),sum(CASE WHEN ordinal>0 THEN coalesce(allocated,0) ELSE 0 END)
            FROM matches JOIN entries ON entries.id=entry GROUP BY hash;
         CREATE INDEX match_size ON groups_found(savings DESC,hash);
         CREATE INDEX match_count ON groups_found(copies DESC,hash);
         DROP TABLE sampled;
         DROP TABLE digested;",
    )?;
    let (total, copies, savings) = tx.query_row(
        "SELECT count(*), coalesce(sum(copies-1),0), coalesce(sum(savings),0) FROM groups_found",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let snapshot = tx.query_row(
        "SELECT max(id) FROM snapshots WHERE scope=?",
        [scope],
        |r| r.get(0),
    )?;
    control.check()?;
    tx.commit()?;
    con.progress_handler(0, None::<fn() -> bool>)?;
    Ok(DuplicateIndex {
        db: con,
        scope,
        snapshot,
        total,
        copies,
        savings,
    })
}

impl DuplicateIndex {
    fn read(&self) -> Result<rusqlite::Transaction<'_>> {
        let tx = self.db.unchecked_transaction()?;
        let current: Option<i64> = tx.query_row(
            "SELECT max(id) FROM snapshots WHERE scope=?",
            [self.scope],
            |r| r.get(0),
        )?;
        ensure!(
            current == Some(self.snapshot),
            "Scan changed. Check duplicates again."
        );
        Ok(tx)
    }

    /// The reference copy is pinned to every member page. Only extra copies
    /// count against the page limit, so even the final singleton is actionable.
    pub fn page(&self, offset: u64, sort: &str, hash: Option<&str>) -> Result<DuplicatePage> {
        ensure!(matches!(sort, "copies" | "savings"), "Invalid sort");
        let tx = self.read()?;
        let member = hash.is_some();
        let mut groups = tx.prepare(&format!(
            "SELECT hash,copies,savings FROM groups_found WHERE (?1 IS NULL OR hash=?1)
             ORDER BY {sort} DESC,hash LIMIT ?2 OFFSET ?3"
        ))?;
        let mut summaries = groups.query(params![
            hash,
            GROUPS_PER_PAGE,
            if member { 0 } else { offset }
        ])?;
        let mut files = tx.prepare(&format!(
            "SELECT {} FROM matches JOIN entries ON id=entry WHERE hash=? AND ordinal BETWEEN ? AND ?
              ORDER BY ordinal",db::COLUMNS))?;
        let mut items = vec![];
        while let Some(row) = summaries.next()? {
            let digest: String = row.get(0)?;
            let count: u64 = row.get(1)?;
            let start = if member { offset } else { 0 };
            ensure!(start < count - 1, "Invalid duplicate page");
            let mut entries = vec![files.query_row(params![digest, 0, 0], db::entry)?];
            let extra =
                files.query_map(params![digest, start + 1, start + PER_GROUP], db::entry)?;
            for entry in extra {
                entries.push(entry?);
            }
            items.push(Duplicate {
                hash: digest,
                items: entries,
                count,
                savings: row.get(2)?,
            });
        }
        Ok(DuplicatePage {
            items,
            total: self.total,
            copies: self.copies,
            savings: self.savings,
        })
    }

    /// Membership is checked against the completed comparison. The service
    /// reopens both files and verifies this digest again before isolation.
    pub fn pair(&self, source: &str, keep: &str) -> Result<String> {
        let tx = self.read()?;
        Ok(tx.query_row(
            "SELECT a.hash FROM entries AS source JOIN matches AS a ON a.entry=source.id
             JOIN entries AS keeper ON keeper.scope=source.scope
             JOIN matches AS b ON b.entry=keeper.id AND a.hash=b.hash
             WHERE source.scope=? AND source.path=? AND keeper.path=? AND a.entry<>b.entry",
            params![self.scope, source, keep],
            |r| r.get(0),
        )?)
    }

    pub fn visit(
        &self,
        mut visitor: impl FnMut(&str, bool, Entry) -> Result<(), String>,
    ) -> Result<()> {
        let tx = self.read()?;
        let mut select = tx.prepare(&format!(
            "SELECT {},hash,ordinal FROM matches JOIN entries ON id=entry ORDER BY hash,ordinal",
            db::COLUMNS
        ))?;
        let mut rows = select.query([])?;
        while let Some(r) = rows.next()? {
            visitor(
                &r.get::<_, String>(10)?,
                r.get::<_, u64>(11)? == 0,
                db::entry(r)?,
            )
            .map_err(anyhow::Error::msg)?;
        }
        Ok(())
    }
}
