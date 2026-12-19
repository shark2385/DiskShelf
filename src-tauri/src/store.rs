//! A small database separate from the long-lived scan transaction. A scan
//! cannot block settings, foreground task status or the operation journal.
use crate::{lock, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct Preferences {
    pub threads: Option<usize>,
    pub excluded: Vec<String>,
    pub protected: Vec<String>,
}

#[derive(Serialize, Debug)]
pub struct Activity {
    at: u64,
    root: String,
    task: String,
    state: String,
}

pub(crate) struct Store(Mutex<Connection>);

fn db_error(_: rusqlite::Error) -> String {
    "The local settings database is unavailable".into()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path).map_err(db_error)?;
        let version: i64 = db
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(db_error)?;
        if version > 1 {
            return Err("Settings created by a newer DiskShelf".into());
        }
        if version == 0 {
            db.execute_batch(
                "BEGIN IMMEDIATE;
                 CREATE TABLE IF NOT EXISTS settings(id INTEGER PRIMARY KEY CHECK (id=1), json TEXT NOT NULL);
                 CREATE TABLE IF NOT EXISTS selected(root TEXT PRIMARY KEY);
                 CREATE TABLE IF NOT EXISTS journal(
                   id INTEGER PRIMARY KEY, at INTEGER NOT NULL, root TEXT NOT NULL,
                   task TEXT NOT NULL, state TEXT NOT NULL);
                 CREATE TABLE IF NOT EXISTS volume_history(
                   root TEXT NOT NULL, at INTEGER NOT NULL, total INTEGER NOT NULL,
                   free INTEGER NOT NULL, PRIMARY KEY(root, at));
                 PRAGMA user_version=1;
                 COMMIT;"
            ).map_err(db_error)?;
        }
        Ok(Self(Mutex::new(db)))
    }

    pub fn settings(&self) -> Result<String> {
        Ok(lock(&self.0)?
            .query_row("SELECT json FROM settings WHERE id=1", [], |r| r.get(0))
            .optional()
            .map_err(db_error)?
            .unwrap_or_else(|| "{}".to_owned()))
    }

    pub fn preferences(&self) -> Result<Preferences> {
        serde_json::from_str(&self.settings()?).map_err(|_| "Invalid preferences".into())
    }

    pub fn save(&self, json: &str) -> Result<()> {
        if json.len() > 1024 * 1024 {
            return Err("Settings too large".into());
        }
        let mut data = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(json)
            .map_err(|_| "Invalid settings")?;
        data.remove("_mica");
        data.remove("_reviewed");
        data.remove("_caps");
        let prefs: Preferences = serde_json::from_str(json).map_err(|_| "Invalid preferences")?;
        if !matches!(prefs.threads, None | Some(1..=8))
            || prefs
                .excluded
                .iter()
                .chain(&prefs.protected)
                .any(|s| s.len() > 32768 || s.contains('\0'))
        {
            return Err("Invalid preferences".into());
        }
        let cleaned = serde_json::to_string(&data).map_err(|_| "Invalid settings")?;
        lock(&self.0)?
            .execute(
                "INSERT OR REPLACE INTO settings(id,json) VALUES(1,?)",
                [cleaned],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn remember(&self, root: &str) -> Result<()> {
        lock(&self.0)?
            .execute("INSERT OR IGNORE INTO selected(root) VALUES(?)", [root])
            .map_err(db_error)?;
        Ok(())
    }

    pub fn authorized(&self, root: &str) -> Result<bool> {
        lock(&self.0)?
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM selected WHERE root=?)",
                [root],
                |r| r.get(0),
            )
            .map_err(db_error)
    }

    pub fn log(&self, root: &str, task: &str, state: &str) -> Result<()> {
        let db = lock(&self.0)?;
        db.execute(
            "INSERT INTO journal(at,root,task,state) VALUES(?,?,?,?)",
            params![now(), root, task, state],
        )
        .map_err(db_error)?;
        db.execute(
            "DELETE FROM journal WHERE id <= (SELECT MAX(id) FROM journal)-1000",
            [],
        )
        .map_err(db_error)?;
        Ok(())
    }

    pub fn logs(&self) -> Result<Vec<Activity>> {
        let db = lock(&self.0)?;
        let mut stmt = db
            .prepare("SELECT at,root,task,state FROM journal ORDER BY id DESC LIMIT 100")
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Activity {
                    at: r.get(0)?,
                    root: r.get(1)?,
                    task: r.get(2)?,
                    state: r.get(3)?,
                })
            })
            .map_err(db_error)?;
        rows.collect::<rusqlite::Result<_>>().map_err(db_error)
    }

    pub fn remember_capacity(&self, root: &str, at: u64, total: u64, free: u64) -> Result<()> {
        lock(&self.0)?
            .execute(
                "INSERT OR REPLACE INTO volume_history VALUES(?,?,?,?)",
                params![root, at, total, free],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn capacity(&self, root: &str, at: u64) -> Result<Option<(u64, u64)>> {
        lock(&self.0)?
            .query_row(
                "SELECT total,free FROM volume_history WHERE root=? AND at=?",
                params![root, at],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_error)
    }
}
