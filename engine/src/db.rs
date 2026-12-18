use crate::{path_str, Bucket, Entry, Page, Query, Snapshot};
use anyhow::{ensure, Result};
use rusqlite::{
    functions::FunctionFlags, params_from_iter, types::Value, Connection, OptionalExtension, Row,
    TransactionBehavior,
};
use std::{path::Path, time::Duration};

pub fn connect(path: &Path) -> Result<Connection> {
    let mut db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF; PRAGMA cache_size=-16384; PRAGMA temp_store=FILE;")?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    ensure!(version <= 1, "Unsupported scan database revision");
    if version == 0 {
        db.pragma_update(None, "journal_mode", "WAL")?;
        let migration = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        migration.execute_batch(include_str!("schema.sql"))?;
        migration.commit()?;
    }
    Ok(db)
}

pub const COLUMNS: &str = "path,name,kind,dir,bytes,allocated,modified,created,files,dirs";
pub fn entry(row: &Row) -> rusqlite::Result<Entry> {
    Ok(Entry {
        path: row.get(0)?,
        name: row.get(1)?,
        kind: row.get(2)?,
        dir: row.get(3)?,
        bytes: row.get(4)?,
        allocated: row.get(5)?,
        modified: row.get(6)?,
        created: row.get(7)?,
        files: row.get(8)?,
        dirs: row.get(9)?,
    })
}

pub fn lookup(db: &Path, root: &Path, path: &Path) -> Result<Option<Entry>> {
    let con = connect(db)?;
    // Windows accepts both separators, but the index stores ReadDir paths verbatim.
    #[cfg(windows)]
    let normalized = path_str(path)?.replace('/', r"\");
    #[cfg(windows)]
    let path = Path::new(&normalized);
    Ok(con.query_row(&format!("SELECT {COLUMNS} FROM entries WHERE scope=(SELECT id FROM roots WHERE path=?) AND path=?"),
        [path_str(root)?,path_str(path)?],entry).optional()?)
}

pub fn read_types(db: &Connection, snapshot: i64) -> Result<Vec<Bucket>> {
    let mut buckets = db.prepare_cached(
        "SELECT kind,bytes,files FROM buckets WHERE snapshot=? ORDER BY bytes DESC,kind",
    )?;
    let result = buckets
        .query_map([snapshot], |r| {
            Ok(Bucket {
                kind: r.get(0)?,
                bytes: r.get(1)?,
                files: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(result)
}

pub fn history(db: &Path, root: &Path) -> Result<Vec<Snapshot>> {
    let con = connect(db)?;
    let root = path_str(root)?;
    let mut stmt=con.prepare("SELECT id,at,bytes,allocated,files,dirs,skipped FROM snapshots WHERE scope=(SELECT id FROM roots WHERE path=?) ORDER BY id DESC")?;
    let mut rows = stmt.query([root])?;
    let mut out = vec![];
    while let Some(r) = rows.next()? {
        out.push(Snapshot {
            root: root.into(),
            at: r.get(1)?,
            bytes: r.get(2)?,
            allocated: r.get(3)?,
            files: r.get(4)?,
            dirs: r.get(5)?,
            skipped: r.get(6)?,
            types: read_types(&con, r.get(0)?)?,
        });
    }
    Ok(out)
}

pub fn query(db: &Path, q: &Query) -> Result<Page> {
    let mut con = connect(db)?;
    con.create_scalar_function(
        "fold",
        1,
        FunctionFlags::SQLITE_DETERMINISTIC | FunctionFlags::SQLITE_UTF8,
        |ctx| Ok(ctx.get::<String>(0)?.to_lowercase()),
    )?;
    // Count and rows must come from the same scan even as another one commits.
    let tx = con.transaction()?;
    let mut filter = "scope = (SELECT id FROM roots WHERE path = ?)".to_owned();
    let mut params = vec![Value::Text(q.root.clone())];
    if let Some(parent) = &q.parent {
        filter.push_str(" AND parent=?");
        params.push(parent.clone().into());
    }
    if !q.search.is_empty() {
        filter.push_str(" AND instr(fold(path),?)>0");
        params.push(q.search.to_lowercase().into());
    }
    if let Some(prefix) = q.prefix.as_deref().filter(|s| !s.is_empty()) {
        filter.push_str(" AND instr(fold(path),?)=1");
        params.push(prefix.to_lowercase().into());
    }
    if let Some(ext) = q.extension.as_deref().filter(|s| !s.is_empty()) {
        ensure!(
            ext.len() <= 256 && !ext.contains(['.', '/', '\\']),
            "Invalid extension"
        );
        filter.push_str(" AND NOT dir AND substr(fold(name), -length(?))=?");
        let value = Value::Text(format!(".{}", ext.to_lowercase()));
        params.extend([value.clone(), value]);
    }
    match q.kind.as_str() {
        "" => {}
        "file" => filter.push_str(" AND NOT dir"),
        "empty" => filter.push_str(" AND dir AND empty"),
        _ => {
            filter.push_str(" AND kind=?");
            params.push(q.kind.clone().into());
        }
    }
    for (sql, n) in [
        (" AND bytes>=?", (q.min > 0).then_some(q.min)),
        (" AND bytes<=?", q.max),
        (" AND modified<=?", q.before),
        (" AND modified>=?", q.after),
    ] {
        if let Some(n) = n {
            filter.push_str(sql);
            params.push(i64::try_from(n)?.into());
        }
    }
    let order = match q.sort.as_str() {
        "name" => "name COLLATE NOCASE",
        "modified" => "modified",
        "kind" => "kind",
        _ => "bytes",
    };
    let direction = if q.desc { "DESC" } else { "ASC" };
    // Sibling directories represent disjoint subtrees. Recursive results overlap,
    // so their map uses file bytes only.
    let file_bytes = "coalesce(sum(CASE WHEN NOT dir THEN bytes ELSE 0 END),0)";
    let map_total = if q.parent.is_some() {
        "coalesce(sum(bytes),0)"
    } else {
        file_bytes
    };
    let (total, bytes, map_bytes) = tx.query_row(
        &format!("SELECT count(*), {file_bytes}, {map_total} FROM entries WHERE {filter}"),
        params_from_iter(params.iter()),
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    params.push((q.limit.clamp(1, 5000) as i64).into());
    params.push(i64::try_from(q.offset)?.into());
    let mut rows=tx.prepare(&format!("SELECT {COLUMNS} FROM entries WHERE {filter} ORDER BY {order} {direction}, path ASC LIMIT ? OFFSET ?"))?;
    let items = rows
        .query_map(params_from_iter(params.iter()), entry)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Page {
        items,
        total,
        map_bytes,
        bytes,
    })
}
