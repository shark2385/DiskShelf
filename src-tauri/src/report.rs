//! Export an immutable snapshot. CSV and JSON are streamed to a sibling
//! temporary file which is published once, without replacing an existing file.
use crate::{check_local, engine, lock, Result, Service};
use serde_json::{json, Value};
use std::{
    fs::File,
    io::{self, BufWriter, Write},
    path::Path,
};
use tempfile::NamedTempFile;

fn quoted(input: &str) -> String {
    let trimmed =
        input.trim_start_matches(|c: char| c.is_whitespace() || c.is_control() || c == '\u{feff}');
    let guard = if trimmed.starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
        || input.starts_with(['\t', '\r', '\n'])
    {
        "'"
    } else {
        ""
    };
    format!("\"{guard}{}\"", input.replace('"', "\"\""))
}
fn write_error(_: io::Error) -> String {
    "Could not write report".into()
}

// An explicit allow-list prevents a new field on an internal record from
// silently becoming part of an exported report (e.g. stable volume IDs).
fn columns(kind: &str) -> Result<&'static str> {
    Ok(match kind {
        "scan" => "path,name,kind,directory,bytes,allocated,modified_unix,created_unix,files,dirs",
        "duplicates" => "group,sha256,keeper,path,kind,bytes,allocated,modified_unix",
        "history" => "at,root,total,free,bytes,allocated,files,dirs,skipped",
        "operations" | "cleanup" | "migration" | "recovery" =>
            "id,at,mode,status,source,held,copy,bytes,delta",
        "weather" => "drive,record,at,day_ahead,total,free,sky,today,growth,days_left,confidence,alert,anomaly",
        _ => return Err("Unsupported report type".into())
    })
}

struct Rows<'a> {
    out: BufWriter<&'a mut File>,
    columns: &'static str,
    json: bool,
    count: u64,
}
impl<'a> Rows<'a> {
    fn start(file: &'a mut File, format: &str, columns: &'static str) -> Result<Self> {
        let mut out = BufWriter::new(file);
        let json = format == "json";
        if json {
            out.write_all(b"[").map_err(write_error)?;
        } else {
            write!(out, "\u{feff}{columns}\r\n").map_err(write_error)?;
        }
        Ok(Self {
            out,
            columns,
            json,
            count: 0,
        })
    }
    fn json_row(&mut self, row: &impl serde::Serialize) -> Result<()> {
        if self.count > 0 {
            self.out.write_all(b",").map_err(write_error)?;
        }
        serde_json::to_writer(&mut self.out, row).map_err(|_| "Could not write JSON record")?;
        self.count += 1;
        Ok(())
    }
    fn row(&mut self, row: Value) -> Result<()> {
        if self.json {
            return self.json_row(&row);
        }
        for (i, key) in self.columns.split(',').enumerate() {
            if i != 0 {
                self.out.write_all(b",").map_err(write_error)?;
            }
            match &row[key] {
                Value::String(s) => self
                    .out
                    .write_all(quoted(s).as_bytes())
                    .map_err(write_error)?,
                Value::Null => (),
                Value::Number(_) | Value::Bool(_) => {
                    write!(self.out, "{}", row[key]).map_err(write_error)?
                }
                _ => return Err("Invalid report field".into()),
            }
        }
        self.out.write_all(b"\r\n").map_err(write_error)?;
        self.count += 1;
        Ok(())
    }
    fn scan(&mut self, mut e: engine::Entry, redact: bool) -> Result<()> {
        if redact {
            e.name.clear();
            e.path.clear();
        }
        // Keep legacy scan JSON field names and the existing CSV schema.
        if self.json {
            return self.json_row(&e);
        }
        write!(
            self.out,
            "{},{},{},{},{},{},{},{},{},{}\r\n",
            quoted(&e.path),
            quoted(&e.name),
            quoted(&e.kind),
            e.dir,
            e.bytes,
            e.allocated.map(|n| n.to_string()).unwrap_or_default(),
            e.modified,
            e.created,
            e.files,
            e.dirs
        )
        .map_err(write_error)?;
        self.count += 1;
        Ok(())
    }
    fn finish(mut self) -> Result<()> {
        if self.json {
            self.out.write_all(b"]\n").map_err(write_error)?;
        }
        self.out.flush().map_err(write_error)
    }
}

fn matches_operation(kind: &str, mode: &str, status: &str) -> bool {
    match kind {
        "cleanup" => matches!(
            mode,
            "cleanup" | "auto" | "empty" | "quarantine" | "duplicate"
        ),
        "migration" => matches!(mode, "migrate" | "copy"),
        "recovery" => matches!(
            status,
            "restored" | "purged" | "finalized" | "review" | "pending" | "held"
        ),
        _ => kind == "operations",
    }
}

fn guarded(path: &Path, protected: &Path) -> bool {
    #[cfg(windows)]
    {
        let path = path.to_string_lossy().to_lowercase();
        Path::new(&path).starts_with(protected.to_string_lossy().to_lowercase())
    }
    #[cfg(not(windows))]
    path.starts_with(protected)
}

impl Service {
    pub fn save_card(&self, png: &[u8], file: &Path) -> Result<()> {
        if png.len() > 2 * 1024 * 1024
            || !png.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\xc0\0\0\x02\x1c")
            || !png.ends_with(b"IEND\xaeB\x60\x82")
            || !file
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("png"))
            || file
                .file_name()
                .is_none_or(|v| v.to_string_lossy().contains(':'))
        {
            return Err("Invalid weather card or extension".into());
        }
        let parent = file.parent().ok_or("Choose a folder")?;
        check_local(parent, true)?;
        if file.symlink_metadata().is_ok()
            || ds_safety::operations::has_vault(file)
            || self.guards()?.iter().any(|p| guarded(file, p))
        {
            return Err("Choose a new, unprotected file".into());
        }
        let mut tmp = NamedTempFile::new_in(parent).map_err(write_error)?;
        tmp.write_all(png).map_err(write_error)?;
        tmp.as_file().sync_all().map_err(write_error)?;
        check_local(parent, true)?;
        tmp.persist_noclobber(file)
            .map_err(|_| "Choose a new destination")?;
        Ok(())
    }
    /// Compatibility entry point for callers exporting the full scan.
    pub fn export_to(&self, root: &str, format: &str, file: &Path) -> Result<()> {
        self.export_report_to(root, format, "scan", false, file)
    }
    /// The desktop adapter obtains the destination from a native save dialog.
    pub fn export_report_to(
        &self,
        root: &str,
        format: &str,
        kind: &str,
        redact: bool,
        file: &Path,
    ) -> Result<()> {
        let fields = columns(kind)?;
        self.authorized(root)?;
        if !matches!(format, "csv" | "json")
            || !file
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case(format))
            || file
                .file_name()
                .is_none_or(|name| name.to_string_lossy().contains(':'))
        {
            return Err("Use the selected report extension".into());
        }
        let _export = self
            .export
            .try_lock()
            .map_err(|_| "A report is already being written")?;
        let parent = file.parent().ok_or("Choose a folder")?;
        check_local(parent, true)?;
        if file.symlink_metadata().is_ok()
            || ds_safety::operations::has_vault(file)
            || self.guards()?.iter().any(|p| guarded(file, p))
        {
            return Err("Choose a new, unprotected file".into());
        }
        if lock(&self.job)?.active() {
            return Err("Wait for the current task before exporting".into());
        }
        if matches!(kind, "scan" | "history" | "duplicates") && self.history(root)?.is_empty() {
            return Err("Scan this folder first".into());
        }
        let prefs: Value =
            serde_json::from_str(&self.get_settings()?).map_err(|_| "Invalid preferences")?;
        let redact = redact || prefs["privacy"] == true;
        self.store.log(root, "export", "running")?;
        let result = (|| {
            let mut tmp = NamedTempFile::new_in(parent).map_err(write_error)?;
            let mut rows = Rows::start(tmp.as_file_mut(), format, fields)?;
            self.write_report(root, kind, redact, &mut rows)?;
            rows.finish()?;
            tmp.as_file().sync_all().map_err(write_error)?;
            check_local(parent, true)?;
            tmp.persist_noclobber(file)
                .map_err(|_| "Could not create a new report at this location")?;
            Ok(())
        })();
        self.store.log(
            root,
            "export",
            if result.is_ok() { "done" } else { "failed" },
        )?;
        result
    }
    fn write_report(
        &self,
        root: &str,
        kind: &str,
        redact: bool,
        rows: &mut Rows<'_>,
    ) -> Result<()> {
        match kind {
            "scan" => engine::visit(&self.index, Path::new(root), |e| rows.scan(e, redact))?,
            "duplicates" => {
                let mut group = 0u64;
                let mut previous = String::new();
                self.visit_duplicates(root, |sha, keeper, e| {
                    if sha != previous {
                        group += 1;
                        previous = sha.to_owned();
                    }
                    rows.row(
                        json!({"group":group, "sha256":(!redact).then_some(sha), "keeper":keeper,
                        "path":(!redact).then_some(e.path),"kind":e.kind,"bytes":e.bytes,
                        "allocated":e.allocated,"modified_unix":e.modified}),
                    )
                })?;
            }
            "history" => {
                for point in self.history(root)? {
                    let s = point.snapshot;
                    rows.row(json!({"at":s.at,"root":(!redact).then_some(s.root),"total":point.total,"free":point.free,
                    "bytes":s.bytes,"allocated":s.allocated,"files":s.files,"dirs":s.dirs,"skipped":s.skipped}))?;
                }
            }
            "weather" => {
                for (i, reading) in self.disk_weather()?.into_iter().enumerate() {
                    let drive = if redact {
                        format!("Drive {}", i + 1)
                    } else {
                        reading.volume.root.clone()
                    };
                    let v = serde_json::to_value(reading).map_err(|_| "Invalid weather reading")?;
                    rows.row(json!({"drive":drive,"record":"current","at":v["at"],"day_ahead":0,
                        "total":v["total"],"free":v["free"],"sky":v["sky"],"today":v["today"],
                        "growth":v["growth"],"days_left":v["days_left"],"confidence":v["confidence"],
                        "alert":v["alert"],"anomaly":v["anomaly"]}))?;
                    if let Some(history) = v["history"].as_array() {
                        for entry in history.iter().filter(|day| day["at"] != v["at"]) {
                            rows.row(json!({"drive":drive,"record":"observed","at":entry["at"],"total":v["total"],
                                "free":entry["free"],"sky":entry["sky"]}))?;
                        }
                    }
                    if let Some(forecast) = v["forecast"].as_array() {
                        for (d, entry) in forecast.iter().enumerate() {
                            rows.row(json!({"drive":drive,"record":"forecast","at":v["at"],"day_ahead":d+1,
                                "total":v["total"],"free":entry["free"],"sky":entry["sky"],"confidence":v["confidence"]}))?;
                        }
                    }
                }
                if rows.count == 0 {
                    return Err("No readable local volumes".into());
                }
            }
            _ => {
                self.visit_changes(0,-1,|c| {
                    if !matches_operation(kind,&c.mode,&c.status){return Ok(())}
                    rows.row(json!({"id":c.id,"at":c.at,"mode":c.mode,"status":c.status,
                        "source":(!redact).then_some(c.source),"held":(!redact && c.mode!="copy").then_some(c.held),
                        "copy":(!redact).then_some(c.copy),"bytes":c.bytes,"delta":c.delta}))
                })?;
                if rows.count == 0 {
                    return Err("No matching operations".into());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spreadsheet_formulas_and_quotes_are_escaped() {
        assert_eq!(quoted(" =1,2"), "\"' =1,2\"");
        assert_eq!(quoted("a\"b"), "\"a\"\"b\"");
        assert_eq!(quoted("中文"), "\"中文\"");
    }
    #[test]
    fn all_report_categories_are_allow_listed() {
        for kind in [
            "scan",
            "history",
            "duplicates",
            "cleanup",
            "operations",
            "recovery",
            "migration",
            "weather",
        ] {
            assert!(columns(kind).is_ok());
        }
        assert!(columns("../../.hidden").is_err());
        assert!(matches_operation("cleanup", "auto", "held"));
        assert!(matches_operation("recovery", "rename", "restored"));
        assert!(matches_operation("migration", "migrate", "finalized"));
        assert!(!matches_operation("cleanup", "migrate", "held"));
        assert!(!matches_operation("recovery", "rename", "failed"));
        assert_eq!(quoted("\u{feff} =2"), "\"'\u{feff} =2\"");
        assert_eq!(quoted("\t@HYPERLINK()"), "\"'\t@HYPERLINK()\"");
    }

    #[test]
    fn private_reports_stream_scan_history_duplicates_and_weather() {
        use std::{
            fs,
            sync::Arc,
            thread,
            time::{Duration, Instant},
        };
        let dir = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let folder = dir.path().join("private-folder");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("secret-a.txt"), b"equal reports").unwrap();
        fs::write(folder.join("secret-b.txt"), b"equal reports").unwrap();
        let service = Arc::new(Service::new(dir.path().join("app"), None).unwrap());
        let root = service.grant_folder(&folder).unwrap();
        let task = |kind: &str| {
            service.start(root.clone(), kind.to_owned()).unwrap();
            let start = Instant::now();
            loop {
                let status = service.status().unwrap();
                if !matches!(status.state, "running" | "paused") {
                    assert_eq!(status.state, "done", "{}", status.error);
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(30));
                thread::sleep(Duration::from_millis(10));
            }
        };
        task("scan");
        service.save_settings(r#"{"privacy":true}"#).unwrap();
        let failed = dir.path().join("duplicates.json");
        assert!(service
            .export_report_to(&root, "json", "duplicates", true, &failed)
            .is_err());
        assert!(!failed.exists());
        task("duplicates");
        for kind in ["duplicates", "history", "scan", "weather"] {
            for format in ["csv", "json"] {
                let output = dir.path().join(format!("{kind}.{format}"));
                service
                    .export_report_to(&root, format, kind, false, &output)
                    .unwrap();
                let data = fs::read_to_string(&output).unwrap();
                assert!(!data.contains("secret-") && !data.contains("private-folder"));
                if format == "json" {
                    let rows: Vec<Value> = serde_json::from_str(&data).unwrap();
                    assert!(!rows.is_empty());
                    if kind == "duplicates" {
                        assert_eq!(rows.len(), 2);
                        assert!(rows[0]["sha256"].is_null());
                        assert_eq!(rows[0]["group"], rows[1]["group"]);
                        assert_eq!(rows.iter().filter(|v| v["keeper"] == true).count(), 1);
                    }
                    if kind == "weather" {
                        assert!(rows[0]["drive"].as_str().unwrap().starts_with("Drive "));
                        assert_eq!(rows[0]["record"], "current");
                        assert!(!data.contains("identity"));
                    }
                } else {
                    assert!(data.starts_with('\u{feff}') && data.lines().count() >= 2);
                }
            }
        }
        let guarded = folder.join("guarded.csv");
        service
            .save_settings(&json!({"protected":[root]}).to_string())
            .unwrap();
        assert!(service.export_to(&root, "csv", &guarded).is_err());
        assert!(!guarded.exists());
        let missing = dir.path().join("empty.csv");
        assert!(service
            .export_report_to(&root, "csv", "operations", true, &missing)
            .is_err());
        assert!(!missing.exists());
    }
}
