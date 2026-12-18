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

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let window = app
                .get_webview_window("main")
                .ok_or("Missing main window")?;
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
        .run(tauri::generate_context!())
        .expect("DiskShelf could not start. Check the WebView2 runtime and local data access.");
}
