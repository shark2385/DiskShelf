//! Ordered, local rules only select paths. Every match still has to pass index,
//! ownership, link, destination and digest checks before receiving a ticket.
use crate::{Result, Service};
use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    sync::atomic::Ordering,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    name: String,
    enabled: bool,
    source: String,
    extensions: String,
    min: u64,
    max: u64,
    days: u64,
    exclude: String,
    destination: String,
}

struct Rule {
    source: PathBuf,
    extensions: Vec<String>,
    min: u64,
    max: u64,
    age: u64,
    exclude: Vec<String>,
    destination: PathBuf,
    output_key: PathBuf,
}

const INVALID: &str = "Invalid rule or name / 规则或名称无效";
const MIB: u64 = 1 << 20;
fn safe_component(s: &str) -> Result<&str> {
    let stem = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let device = matches!(
        stem.as_str(),
        "AUX" | "PRN" | "NUL" | "CON" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|p| {
        stem.strip_prefix(p).is_some_and(|d| {
            matches!(
                d,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    });
    if s.is_empty()
        || s.len() > 720
        || s.encode_utf16().count() > 255
        || s.trim() != s
        || s.starts_with('.')
        || s.ends_with('.')
        || s.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        || s.chars().any(char::is_control)
        || device
    {
        return Err(INVALID.into());
    }
    Ok(s)
}
fn folder(s: &str) -> Result<PathBuf> {
    if s.len() > 1024 || s.split(['/', '\\']).count() > 12 {
        return Err(INVALID.into());
    }
    s.split(['/', '\\']).map(safe_component).collect()
}
fn compile(json: &str) -> Result<Vec<Rule>> {
    if json.len() > 65536 {
        return Err(INVALID.into());
    }
    let data: Vec<Input> = serde_json::from_str(json).map_err(|_| INVALID)?;
    if data.len() > 32 {
        return Err(INVALID.into());
    }
    let mut rules = Vec::new();
    for x in data {
        if x.name.trim().is_empty()
            || x.name.len() > 256
            || x.days > 36500
            || (x.max != 0 && x.max < x.min)
            || x.max > 1_000_000_000
            || x.min > 1_000_000_000
            || x.extensions.len() > 256
            || x.exclude.len() > 512
        {
            return Err(INVALID.into());
        }
        let mut extensions = Vec::new();
        for raw in x.extensions.split([',', '，']) {
            let ext = raw
                .trim()
                .strip_prefix('.')
                .unwrap_or(raw.trim())
                .to_lowercase();
            if ext.is_empty()
                || ext.len() > 48
                || !ext
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '+'))
            {
                return Err(INVALID.into());
            }
            extensions.push(ext);
        }
        let source = if x.source.is_empty() {
            PathBuf::new()
        } else {
            folder(&x.source.to_lowercase())?
        };
        let destination = folder(&x.destination)?;
        let output_key = folder(&x.destination.to_lowercase())?;
        if source.starts_with(&output_key) {
            return Err("Source inside destination / 来源不能位于目标目录内".into());
        }
        let exclude = x
            .exclude
            .split([',', '，'])
            .map(|s| s.trim().replace('\\', "/").to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        if x.enabled {
            rules.push(Rule {
                source,
                extensions,
                min: x.min * MIB,
                max: x.max * MIB,
                age: x.days * 86400,
                exclude,
                destination,
                output_key,
            });
        }
    }
    Ok(rules)
}
pub(crate) fn validate_saved(json: &str) -> Result<()> {
    if json.len() > 1024 * 1024 {
        return Err(INVALID.into());
    }
    let data: serde_json::Value = serde_json::from_str(json).map_err(|_| "Invalid settings")?;
    if let Some(value) = data.get("rules") {
        compile(&value.to_string())?;
    }
    Ok(())
}

fn destination<'a>(
    rules: &'a [Rule],
    relative: &Path,
    bytes: u64,
    modified: u64,
    now: u64,
) -> Option<&'a Path> {
    let ext = relative.extension()?.to_str()?.to_lowercase();
    let folded = relative.to_str()?.to_lowercase().replace('\\', "/");
    let path = Path::new(&folded);
    // Do not move outputs again, including those produced by another rule.
    if rules.iter().any(|r| path.starts_with(&r.output_key)) {
        return None;
    }
    let parent = path.parent()?;
    rules
        .iter()
        .find(|r| {
            bytes >= r.min
                && (r.max == 0 || bytes <= r.max)
                && (r.age == 0
                    || (modified > 0
                        && now
                            .checked_sub(modified)
                            .is_some_and(|elapsed| elapsed >= r.age)))
                && parent.starts_with(&r.source)
                && r.extensions.contains(&ext)
                && !r.exclude.iter().any(|p| folded.contains(p))
        })
        .map(|r| r.destination.as_path())
}

fn timestamp(t: SystemTime) -> Result<u64> {
    t.duration_since(UNIX_EPOCH)
        .map(|s| s.as_secs())
        .map_err(|_| "Invalid modification time / 文件日期无效".into())
}
fn modified(path: &Path) -> Result<(u64, u64)> {
    let m = path.symlink_metadata().map_err(|e| e.to_string())?;
    if !m.is_file() {
        return Err(INVALID.into());
    }
    Ok((
        m.len(),
        timestamp(m.modified().map_err(|e| e.to_string())?)?,
    ))
}

impl Service {
    pub(crate) fn rule_candidates(
        &self,
        root: &str,
        json: &str,
        limit: usize,
    ) -> Result<Vec<String>> {
        self.authorized(root)?;
        let rules = compile(json)?;
        if rules.is_empty() || !(1..=2000).contains(&limit) {
            return Err("Enable a rule / 请启用整理规则".into());
        }
        let now = timestamp(SystemTime::now())?;
        let err = |e: rusqlite::Error| e.to_string();
        let db = Connection::open_with_flags(&self.index, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(err)?;
        let mut stmt=db.prepare("SELECT path, bytes, modified FROM entries WHERE scope=(SELECT id FROM roots WHERE path=?) AND NOT dir AND links=1 ORDER BY path").map_err(err)?;
        let mut rows = stmt
            .query([crate::engine::scope_key(Path::new(root))?])
            .map_err(err)?;
        let mut result = Vec::new();
        while let Some(row) = rows.next().map_err(err)? {
            if self.actions.cancel.load(Ordering::Acquire) {
                return Err("Cancelled / 已取消".into());
            }
            let p: String = row.get(0).map_err(err)?;
            let Ok(rel) = Path::new(&p).strip_prefix(root) else {
                continue;
            };
            if destination(
                &rules,
                rel,
                row.get(1).map_err(err)?,
                row.get(2).map_err(err)?,
                now,
            )
            .is_some()
            {
                result.push(p);
                if result.len() >= limit {
                    break;
                }
            }
        }
        Ok(result)
    }

    pub(crate) fn rule_target(&self, root: &Path, source: &Path, json: &str) -> Result<PathBuf> {
        let relative = source.strip_prefix(root).map_err(|_| INVALID)?;
        let rules = compile(json)?;
        let (bytes, stamp) = modified(source)?;
        let folder = destination(
            &rules,
            relative,
            bytes,
            stamp,
            timestamp(SystemTime::now())?,
        )
        .ok_or("No matching rule / 未匹配规则")?;
        Ok(root.join(folder).join(source.file_name().ok_or(INVALID)?))
    }

    pub(crate) fn rename_target(&self, source: &Path, i: usize, pattern: &str) -> Result<PathBuf> {
        safe_component(pattern)?;
        let stem = source.file_stem().and_then(|s| s.to_str()).ok_or(INVALID)?;
        let mut remaining = pattern;
        let mut result = String::new();
        // Interpret placeholders only in the supplied template, never in original names.
        while let Some((head, tail)) = remaining.split_once('{') {
            if head.contains('}') {
                return Err(INVALID.into());
            }
            result.push_str(head);
            let (key, next) = tail.split_once('}').ok_or(INVALID)?;
            match key {
                "n" => result.push_str(&format!("{:03}", i + 1)),
                "name" => result.push_str(stem),
                "date" => {
                    let (_, at) = modified(source)?;
                    let date: String = Connection::open_in_memory()
                        .and_then(|db| {
                            db.query_row("SELECT date(?, 'unixepoch')", [at], |r| r.get(0))
                        })
                        .map_err(|e| e.to_string())?;
                    result.push_str(&date);
                }
                _ => {
                    return Err("Use {n}, {name} or {date} / 只能使用 {n}、{name} 或 {date}".into())
                }
            }
            remaining = next;
        }
        if remaining.contains('}') {
            return Err(INVALID.into());
        }
        result.push_str(remaining);
        safe_component(&result)?;
        if let Some(ext) = source.extension() {
            result.push('.');
            result.push_str(ext.to_str().ok_or(INVALID)?);
        }
        Ok(source.with_file_name(safe_component(&result)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn example() -> serde_json::Value {
        json!({"name":"Reports","enabled":true,"source":"Docs","extensions":".pdf, TXT","min":1,"max":2,"days":1,"exclude":"secret, private/","destination":"Sorted/资料"})
    }
    #[test]
    fn ordered_rules_filter_and_avoid_reprocessing() {
        let first = example();
        let mut second = first.clone();
        second["destination"] = json!("backup");
        second["source"] = json!("");
        let rules = compile(&json!([first, second]).to_string()).unwrap();
        let find =
            |p: &str, size: u64, stamp: u64| destination(&rules, Path::new(p), size, stamp, 86500);
        assert_eq!(
            find("Docs/photo.TXT", MIB, 100),
            Some(Path::new("Sorted/资料"))
        );
        assert_eq!(
            find("DocsOther/photo.pdf", 2 * MIB, 90),
            Some(Path::new("backup"))
        );
        for path in [
            "Docs/secret.pdf",
            "Docs/PRIVATE/photo.PDF",
            "Sorted/资料/photo.PDF",
            "Docs/photo.jpg",
        ] {
            assert!(find(path, MIB, 90).is_none());
        }
        assert!(find("docs/report.pdf", MIB - 1, 100).is_none());
        assert!(find("docs/report.pdf", 2 * MIB + 1, 100).is_none());
        assert!(find("docs/report.pdf", MIB, 101).is_none());
        let mut disabled = example();
        disabled["enabled"] = json!(false);
        assert!(compile(&json!([disabled]).to_string()).unwrap().is_empty());
    }
    #[test]
    fn unsafe_or_ambiguous_targets_rejected() {
        for folder in [
            "../test",
            "C:\\secret",
            "foo/../bar",
            "COM2",
            "lpt¹.txt",
            "folder/",
            ".DiskShelf-Vault",
            "docs",
            "nul  .pdf",
            "x:stream",
        ] {
            let mut input = example();
            input["destination"] = json!(folder);
            assert!(
                validate_saved(&json!({"rules":[input]}).to_string()).is_err(),
                "{folder}"
            );
        }
        assert!(validate_saved(r#"{"rules":[]}"#).is_ok());
    }
    #[test]
    fn date_and_number_substitution_preserve_extension() {
        let tmp = tempfile::tempdir().unwrap();
        let service = Service::new(tmp.path().join("db"), None).unwrap();
        let p = tmp.path().join("文档{n}.PDF");
        let f = std::fs::File::create(&p).unwrap();
        f.set_modified(UNIX_EPOCH + std::time::Duration::from_secs(1_704_067_200))
            .unwrap();
        assert_eq!(
            service.rename_target(&p, 8, "{date}-{n}-{name}").unwrap(),
            tmp.path().join("2024-01-01-009-文档{n}.PDF")
        );
        for pattern in [
            "../escape",
            "x/{n}",
            "{missing}",
            "{date",
            "nul",
            "{name}:stream",
        ] {
            assert!(service.rename_target(&p, 1, pattern).is_err());
        }
    }
}
