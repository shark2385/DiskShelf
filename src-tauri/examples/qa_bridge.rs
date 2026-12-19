//! Playwright transport for the actual Rust service. No socket or arbitrary
//! path parameters. All inputs, grants and databases live in this TempDir.
use diskshelf::{Result, Service};
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, BufRead},
    sync::Arc,
};

fn dispatch(s: &Arc<Service>, root: &str, req: &Value) -> Result<Value> {
    let a = &req["args"];
    let field = |name: &str| a[name].as_str().unwrap_or_default().to_owned();
    Ok(match req["cmd"].as_str().unwrap_or_default() {
        "prepare_changes"
            if a["request"]["root"] == root
                && a["request"]["target"].is_null()
                && matches!(
                    a["request"]["mode"].as_str(),
                    Some(
                        "rename"
                            | "quarantine"
                            | "duplicate"
                            | "restore"
                            | "empty"
                            | "organize"
                            | "custom"
                            | "rules"
                    )
                ) =>
        {
            json!(s.prepare_changes(
                serde_json::from_value(a["request"].clone()).map_err(|e| e.to_string())?
            )?)
        }
        "commit_changes" => json!(s.commit_changes(
            a["token"].as_u64().ok_or("token")? as usize,
            "",
            |_, _, _| true
        )?),
        "operation_progress" => json!(s.operation_progress()),
        "cancel_changes" => json!(s.cancel_changes()),
        "changes" => json!(s.changes(a["offset"].as_u64().unwrap_or_default())?),
        "reconcile" => json!(s.reconcile()?),
        "cleanup_locations" => json!(Vec::<String>::new()),
        "schedules" => json!(s.schedules()?),
        "schedule" => json!(s.schedule()?),
        "set_schedule" if a["schedule"]["root"] == root => json!(s.set_schedule(
            serde_json::from_value(a["schedule"].clone()).map_err(|e| e.to_string())?
        )?),
        "get_settings" => json!(s.get_settings()?),
        "save_settings" => json!(s.save_settings(&field("json"))?),
        "export_report" if field("root") == root => {
            // No IPC path reaches the filesystem. Export into a fresh sandbox.
            let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
            let format = field("format");
            let file = tmp.path().join(match format.as_str() {
                "csv" => "test.csv",
                "json" => "test.json",
                _ => return Err("Unsupported format".into()),
            });
            s.export_report_to(
                root,
                &format,
                a["kind"].as_str().unwrap_or("scan"),
                a["redact"].as_bool().unwrap_or(false),
                &file,
            )?;
            let data = fs::read_to_string(file).map_err(|e| e.to_string())?;
            if data.is_empty() || (a["redact"] == true && data.contains("Pacific.mp4")) {
                return Err("Invalid report".into());
            }
            json!(true)
        }
        "save_weather_card" => {
            let png: Vec<u8> =
                serde_json::from_value(a["png"].clone()).map_err(|e| e.to_string())?;
            let output = std::path::Path::new(root).join("weather.png");
            s.save_card(&png, &output)?;
            if fs::read(&output).map_err(|e| e.to_string())? != png {
                return Err("PNG mismatch".into());
            }
            json!(true)
        }
        "disk_weather" => json!(s.disk_weather()?),
        "volumes" => json!(s.volumes()?),
        "ui_ready" => Value::Null,
        "choose_folder" => json!(root),
        "status" => json!(s.status()?),
        "logs" => json!(s.logs()?),
        "history" => json!(s.history(&field("root"))?),
        "start" if field("root") == root => json!(s.start(root.to_owned(), field("task"))?),
        "control" => json!(s.control(&field("action"))?),
        "query" => {
            json!(s.query(&serde_json::from_value(a["q"].clone()).map_err(|e| e.to_string())?)?)
        }
        "duplicates" => json!(s.duplicate_page(
            root,
            a["offset"].as_u64().unwrap_or_default(),
            a["sort"].as_str().unwrap_or("savings"),
            a["hash"].as_str()
        )?),
        "plan" => json!(s.plan(serde_json::from_value(a.clone()).map_err(|e| e.to_string())?)?),
        _ => return Err("Native OS integration unavailable in this test".into()),
    })
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let input = tmp.path().join("磁盘分析");
    for folder in ["Videos", "Pictures", "Documents", "Archive", "Empty"] {
        fs::create_dir_all(input.join(folder))?;
    }
    // Real sparse files of distinct lengths exercise metadata without writing GBs.
    for (name, size) in [
        ("Videos/Pacific.mp4", 240_000_000),
        ("Videos/海岸.mp4", 101_000_000),
        ("Pictures/旅行.jpg", 180_000_000),
        ("Archive/2026.zip", 77_000_000),
        ("Documents/报告.pdf", 32_000_000),
        ("录音.wav", 16_000_000),
    ] {
        fs::File::create(input.join(name))?.set_len(size)?;
    }
    for name in ["Documents/甲.txt", "Documents/乙.txt"] {
        fs::write(input.join(name), "DiskShelf 文件校验")?;
    }
    let rows = if std::env::args().any(|arg| arg == "--many-files") {
        12_000
    } else {
        215
    };
    for n in 0..rows {
        fs::write(
            input.join(format!("Documents/记录{n:03}.csv")),
            n.to_string(),
        )?;
    }
    let service = Arc::new(Service::new(tmp.path().join("app"), None)?);
    let root = service.grant_folder(&input)?;
    for line in io::stdin().lock().lines() {
        let request: Value = serde_json::from_str(&line?)?;
        let result = dispatch(&service, &root, &request);
        println!("{}", json!({"id":request["id"],"result":result}));
    }
    Ok(())
}
