mod shell;
use diskshelf::{Activity, History, Plan, PlanRequest, Result, Service, Status};
use ds_engine::{Duplicate, Page, Query, Volume};
use std::sync::Arc;
use tauri::{Manager, State, WebviewWindow};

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
            app.manage(Desktop { service, mica });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                if let Some(state) = window.try_state::<Desktop>() {
                    let _ = state.service.control("cancel");
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            ui_ready,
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
