mod shell;
use diskshelf::{Activity, History, Plan, PlanRequest, Result, Service, Status};
use ds_engine::{Duplicate, Page, Query, Volume};
use std::sync::Arc;
use tauri::{Manager, State, WebviewWindow};

// This flag is fixed at compilation. The desktop cannot change it via settings.
fn native_reviewed() -> bool {
    cfg!(target_env = "msvc") && option_env!("DISKSHELF_NATIVE_REVIEWED") == Some("1")
}
struct Desktop {
    service: Arc<Service>,
    mica: bool,
}

/// Database calls, shell dialogs and system discovery run off the webview thread.
async fn work<T: Send + 'static>(worker: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(worker)
        .await
        .map_err(|_| "Background service stopped")?
}
#[tauri::command]
async fn save_weather_card(
    state: State<'_, Desktop>,
    window: WebviewWindow,
    png: Vec<u8>,
) -> Result<bool> {
    let service = state.service.clone();
    work(move || {
        let Some(file) = rfd::FileDialog::new()
            .set_parent(&window)
            .set_file_name("DiskShelf-Weather.png")
            .add_filter("PNG", &["png"])
            .save_file()
        else {
            return Ok(false);
        };
        service.save_card(&png, &file)?;
        Ok(true)
    })
    .await
}
#[tauri::command]
async fn disk_weather(state: State<'_, Desktop>) -> Result<Vec<diskshelf::Weather>> {
    let service = state.service.clone();
    work(move || service.disk_weather()).await
}
#[tauri::command]
async fn volumes(state: State<'_, Desktop>) -> Result<Vec<Volume>> {
    let service = state.service.clone();
    work(move || service.volumes()).await
}
#[tauri::command]
async fn choose_folder(state: State<'_, Desktop>, window: WebviewWindow) -> Result<Option<String>> {
    let service = state.service.clone();
    work(move || {
        rfd::FileDialog::new()
            .set_parent(&window)
            .pick_folder()
            .map(|path| service.grant_folder(&path))
            .transpose()
    })
    .await
}
#[tauri::command]
async fn temp_folder(state: State<'_, Desktop>) -> Result<String> {
    let service = state.service.clone();
    work(move || service.temp_folder()).await
}
#[tauri::command]
async fn history(state: State<'_, Desktop>, root: String) -> Result<Vec<History>> {
    let service = state.service.clone();
    work(move || service.history(&root)).await
}
#[tauri::command]
async fn query(state: State<'_, Desktop>, q: Query) -> Result<Page> {
    let service = state.service.clone();
    work(move || service.query(&q)).await
}
#[tauri::command]
async fn start(state: State<'_, Desktop>, root: String, task: String) -> Result<()> {
    let service = state.service.clone();
    work(move || service.start(root, task)).await
}
#[tauri::command]
fn control(state: State<'_, Desktop>, action: String) -> Result<()> {
    state.service.control(&action)
}
#[tauri::command]
fn status(state: State<'_, Desktop>) -> Result<Status> {
    state.service.status()
}
#[tauri::command]
async fn duplicates(state: State<'_, Desktop>, root: String) -> Result<Vec<Duplicate>> {
    let service = state.service.clone();
    work(move || service.duplicates(&root)).await
}
#[tauri::command]
#[allow(clippy::too_many_arguments)] // Flat IPC argument names match the typed frontend contract.
async fn plan(
    state: State<'_, Desktop>,
    root: String,
    mode: String,
    target: Option<String>,
    group: String,
    offset: u64,
    limit: u64,
    paths: Vec<String>,
) -> Result<Plan> {
    let service = state.service.clone();
    work(move || {
        service.plan(PlanRequest {
            root,
            mode,
            target,
            group,
            offset,
            limit,
            paths,
        })
    })
    .await
}
#[tauri::command]
async fn reveal(state: State<'_, Desktop>, root: String, path: String) -> Result<()> {
    let service = state.service.clone();
    work(move || {
        let item = service.for_explorer(&root, &path)?;
        std::thread::Builder::new()
            .name("diskshelf-explorer".into())
            .spawn(move || shell::show_item(&item))
            .map_err(|_| "Could not launch Explorer")?
            .join()
            .map_err(|_| "Windows Explorer unavailable")?
    })
    .await
}
#[tauri::command]
async fn get_settings(state: State<'_, Desktop>) -> Result<String> {
    let service = state.service.clone();
    let mica = state.mica;
    work(move || {
        let mut object = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(
            &service.get_settings()?,
        )
        .map_err(|_| "Invalid settings")?;
        object.insert("_mica".into(), mica.into());
        object.insert("_reviewed".into(), native_reviewed().into());
        serde_json::to_string(&object).map_err(|_| "Invalid settings".into())
    })
    .await
}
#[tauri::command]
async fn save_settings(state: State<'_, Desktop>, json: String) -> Result<()> {
    let service = state.service.clone();
    work(move || service.save_settings(&json)).await
}
#[tauri::command]
async fn logs(state: State<'_, Desktop>) -> Result<Vec<Activity>> {
    let service = state.service.clone();
    work(move || service.logs()).await
}
#[tauri::command]
async fn apps() -> Result<Vec<shell::AppInfo>> {
    work(shell::apps).await
}
#[tauri::command]
fn open_apps() -> Result<()> {
    shell::open_settings()
}
#[tauri::command]
async fn export_report(
    state: State<'_, Desktop>,
    window: WebviewWindow,
    root: String,
    format: String,
) -> Result<bool> {
    let service = state.service.clone();
    work(move || {
        if !matches!(format.as_str(), "csv" | "json") {
            return Err("Unsupported report type".into());
        }
        let destination = rfd::FileDialog::new()
            .set_parent(&window)
            .set_file_name(format!("DiskShelf-scan.{format}"))
            .add_filter(format.to_uppercase(), &[format.as_str()])
            .save_file();
        let Some(file) = destination else {
            return Ok(false);
        };
        service.export_to(&root, &format, &file)?;
        Ok(true)
    })
    .await
}

use diskshelf::{Change, Outcome, Proposal, Request, Schedule};
fn approve(msg: String) -> bool {
    rfd::MessageDialog::new()
        .set_title("DiskShelf · 确认 / Confirm")
        .set_description(msg)
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}
#[tauri::command]
async fn prepare_changes(state: State<'_, Desktop>, request: Request) -> Result<Proposal> {
    let service = state.service.clone();
    if !native_reviewed()
        && (matches!(request.mode.as_str(), "purge" | "migrate")
            || (request.mode == "cleanup"
                && request
                    .paths
                    .iter()
                    .any(|p| ds_safety::operations::in_system_temp(std::path::Path::new(p)))))
    {
        return Err("Disabled until Windows verification / 等待 Windows 安全验证".into());
    }
    work(move || service.prepare_changes(request)).await
}
#[tauri::command]
async fn commit_changes(
    state: State<'_, Desktop>,
    token: usize,
    phrase: String,
) -> Result<Outcome> {
    let service = state.service.clone();
    work(move||service.commit_changes(token,&phrase,|mode,count,path|{
        let warning=if mode=="purge" {"永久删除隔离文件，无法撤销。\nPermanently delete the isolated file? This cannot be undone."}
        else {"确认执行已检查的操作？\nApply these reviewed changes?"};
        approve(format!("{warning}\n\n{mode} · {count}\n{}",path.display()))
    })).await
}
#[tauri::command]
async fn changes(state: State<'_, Desktop>, offset: u64) -> Result<Vec<Change>> {
    let service = state.service.clone();
    work(move || service.changes(offset)).await
}
#[tauri::command]
fn cancel_changes(state: State<'_, Desktop>) {
    state.service.cancel_changes();
}
#[tauri::command]
fn operation_progress(state: State<'_, Desktop>) -> [usize; 2] {
    state.service.operation_progress()
}
#[tauri::command]
async fn reconcile(state: State<'_, Desktop>) -> Result<usize> {
    let service = state.service.clone();
    work(move || service.reconcile()).await
}
#[tauri::command]
async fn cleanup_locations(state: State<'_, Desktop>) -> Result<Vec<String>> {
    let service = state.service.clone();
    work(move || service.cleanup_locations()).await
}
#[tauri::command]
async fn schedule(state: State<'_, Desktop>) -> Result<Schedule> {
    let service = state.service.clone();
    work(move || service.schedule()).await
}
#[tauri::command]
async fn set_schedule(state: State<'_, Desktop>, schedule: Schedule) -> Result<()> {
    let service = state.service.clone();
    work(move||{
        if schedule.cleanup && !native_reviewed(){return Err("Automatic cleanup disabled".into())}
        if schedule.minutes!=0{
            let note=if schedule.cleanup {"允许自动隔离 30 天以上的用户 .tmp 文件？不会永久删除。\nAllow automatic quarantine of user .tmp files older than 30 days?"}
            else {"仅在应用打开时定时扫描？\nSchedule scans while DiskShelf is open?"};
            if !approve(format!("{note}\n{} min · {}",schedule.minutes,schedule.root)){return Err("Not confirmed".into())}
        }
        service.set_schedule(schedule)
    }).await
}
#[tauri::command]
async fn recycle_info() -> Result<[i64; 2]> {
    work(shell::recycle_info).await
}
#[tauri::command]
async fn open_recycle() -> Result<()> {
    work(shell::open_recycle).await
}

// The runner verifies that the installed WebView can load the embedded UI
// and call settings, drive discovery and status over the real IPC channel.
#[tauri::command]
fn ui_ready(app: tauri::AppHandle) {
    if std::env::args_os().any(|arg| arg == "--smoke-test") {
        app.exit(17); // Distinct from an ordinary user closing the window.
    }
}

pub fn run() {
    if tauri::webview_version().is_err() {
        if !std::env::args_os().any(|arg| arg == "--smoke-test") {
            rfd::MessageDialog::new()
                .set_title("DiskShelf")
                .set_level(rfd::MessageLevel::Error)
                .set_description("需要 Microsoft Edge WebView2 运行时。请联网后重新运行安装程序。\nInstall Microsoft Edge WebView2 Runtime or run Setup again while online.")
                .show();
        }
        std::process::exit(2);
    }
    let result = tauri::Builder::default()
        .setup(|app| {
            let window = app
                .get_webview_window("main")
                .ok_or("Missing main window")?;
            // The configured size is logical. Clamp physical bounds to the
            // monitor work area so the title bar survives high DPI and taskbars.
            if let (Ok(Some(monitor)), Ok(size)) = (window.current_monitor(), window.outer_size()) {
                let work = monitor.work_area();
                if size.width > work.size.width || size.height > work.size.height {
                    let width = size.width.min(work.size.width);
                    let height = size.height.min(work.size.height);
                    let min = tauri::LogicalSize::new(890.0, 620.0)
                        .to_physical::<u32>(monitor.scale_factor());
                    window.set_min_size(Some(tauri::PhysicalSize::new(
                        min.width.min(width),
                        min.height.min(height),
                    )))?;
                    window.set_size(tauri::PhysicalSize::new(width, height))?;
                    window.set_position(tauri::PhysicalPosition::new(
                        work.position.x + ((work.size.width - width) / 2) as i32,
                        work.position.y + ((work.size.height - height) / 2) as i32,
                    ))?;
                }
            }
            let mica = window_vibrancy::apply_mica(&window, None).is_ok();
            let local = app.path().app_local_data_dir()?;
            let temp = app.path().local_data_dir().ok().map(|d| d.join("Temp"));
            let service = Arc::new(Service::new(local, temp)?);
            let timer = Arc::downgrade(&service);
            std::thread::Builder::new()
                .name("diskshelf-schedule".into())
                .spawn(move || {
                    while let Some(s) = timer.upgrade() {
                        if let Err(e) = s.tick_with_policy(native_reviewed()) {
                            eprintln!("Scheduled scan: {e}");
                        }
                        drop(s);
                        std::thread::sleep(std::time::Duration::from_secs(30));
                    }
                })?;
            app.manage(Desktop { service, mica });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                if let Some(state) = window.try_state::<Desktop>() {
                    state.service.cancel_changes();
                    let _ = state.service.control("cancel");
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            prepare_changes,
            commit_changes,
            changes,
            cancel_changes,
            operation_progress,
            reconcile,
            cleanup_locations,
            schedule,
            set_schedule,
            recycle_info,
            open_recycle,
            ui_ready,
            save_weather_card,
            disk_weather,
            volumes,
            choose_folder,
            temp_folder,
            history,
            query,
            start,
            control,
            status,
            duplicates,
            plan,
            reveal,
            get_settings,
            save_settings,
            export_report,
            logs,
            apps,
            open_apps
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        if !std::env::args_os().any(|arg| arg == "--smoke-test") {
            rfd::MessageDialog::new()
                .set_title("DiskShelf")
                .set_level(rfd::MessageLevel::Error)
                .set_description(format!("无法启动。请检查 Microsoft Edge WebView2 运行时和本地数据目录权限。\nStartup failed. Check Microsoft Edge WebView2 Runtime and local data access.\n\n{error}"))
                .show();
        }
        std::process::exit(1);
    }
}
