//! All candidate sets stay on disk until their full digest agrees. A cached hash
//! is a sorting hint only: timestamps can be preserved across in-place changes.
use crate::{db, path_str, platform, Control, Duplicate, Entry};
use anyhow::{ensure, Result};
use rusqlite::{params, Row, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

const CHUNK: usize = 128 * 1024;
const MAX_MATCHES: usize = 20_000;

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

fn group(
    members: Vec<Candidate>,
    hash: &str,
    root: &Path,
    control: &Control,
    buffer: &mut [u8],
) -> Result<Option<Duplicate>> {
    let mut candidates = members.into_iter().filter(|c| {
        if c.open(root).is_err() {
            control.skip();
            false
        } else {
            true
        }
    });
    let Some(first) = candidates.next() else {
        return Ok(None);
    };
    let mut items = vec![first.entry.clone()];
    let mut savings = 0;
    for next in candidates {
        control.check()?;
        if first.same_content(&next, root, control, buffer).is_ok() {
            // Allocated bytes only. Do not substitute logical length on sparse
            // or compressed files without allocation information.
            savings += next.entry.allocated.unwrap_or(0);
            items.push(next.entry);
        } else {
            control.skip();
        }
    }
    if items.len() < 2 || first.open(root).is_err() {
        return Ok(None);
    }
    Ok(Some(Duplicate {
        hash: hash.into(),
        items,
        savings,
    }))
}

pub fn detect(db: &Path, root: &Path, control: &Control) -> Result<Vec<Duplicate>> {
    control.check()?;
    let mut con = db::connect(db)?;
    let watcher = control.clone();
    con.progress_handler(8192, Some(move || !watcher.running()))?;
    let tx = con.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let scope: i64 = tx.query_row(
        "SELECT id FROM roots WHERE path=?",
        [path_str(root)?],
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
    let mut results = vec![];
    {
        let mut select = tx.prepare(&format!(
            "SELECT {},identity,stamp,sha256 FROM entries WHERE scope=? AND id IN (
            SELECT entry FROM digested WHERE (bytes,hash) IN
            (SELECT bytes,hash FROM digested GROUP BY bytes,hash HAVING count(*)>1))
            ORDER BY sha256, path",
            db::COLUMNS
        ))?;
        let mut rows = select.query([scope])?;
        let mut previous = String::new();
        let mut members = vec![];
        let mut count = 0;
        let mut path_bytes = 0;
        while let Some(r) = rows.next()? {
            control.check()?;
            let hash: String = r.get(12)?;
            if previous != hash {
                if let Some(item) = group(
                    std::mem::take(&mut members),
                    &previous,
                    root,
                    control,
                    &mut scratch,
                )? {
                    results.push(item);
                }
                previous = hash;
            }
            let candidate = Candidate::row(r)?;
            count += 1;
            path_bytes += candidate.entry.path.len();
            ensure!(
                count <= MAX_MATCHES && path_bytes <= 32 * 1024 * 1024,
                "Duplicate set too large. Scan a smaller folder."
            );
            members.push(candidate);
        }
        if let Some(item) = group(members, &previous, root, control, &mut scratch)? {
            results.push(item);
        }
    }
    results.sort_by_key(|d| std::cmp::Reverse(d.savings));
    control.check()?;
    tx.commit()?;
    Ok(results)
}
