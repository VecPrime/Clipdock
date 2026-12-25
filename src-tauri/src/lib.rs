mod clipboard;
mod download;
mod errors;
mod history;
mod metadata;
mod naming;
mod notify;
mod process;
mod report;
mod settings;
mod srt;
mod tray;
mod updates;

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use base64::Engine;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use download::{DownloadOutcome, DownloadTask};
use metadata::VideoInfo;
use process::{Jobs, Tool, TOOL_LOCK};
use settings::Settings;
use updates::ReadyUpdate;

#[tauri::command]
async fn fetch_metadata(app: AppHandle, url: String) -> Result<VideoInfo, String> {
    let _tool = TOOL_LOCK.read().await;
    let cookies = settings::load(&app).cookies_file;
    metadata::fetch(&url, cookies.as_deref()).await
}

/// Thumbnails go through Rust because Instagram's image host refuses to be
/// embedded by other origins.
#[tauri::command]
async fn fetch_thumbnail(url: String) -> Result<String, String> {
    const MAX_BYTES: usize = 12 * 1024 * 1024;
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("Not an image address.".into());
    }
    let fail = |_| "The thumbnail couldn't be loaded.".to_string();
    let mut res = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(fail)?
        .get(&url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(fail)?;
    let mime = res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .filter(|m| m.starts_with("image/"))
        .unwrap_or("image/jpeg")
        .to_string();
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(fail)? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_BYTES {
            return Err("The thumbnail is too large to preview.".into());
        }
    }
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:{mime};base64,{data}"))
}

/// Resolves when the file is finished. Progress arrives meanwhile as
/// `download-progress` events.
#[tauri::command]
async fn start_download(
    app: AppHandle,
    jobs: State<'_, Jobs>,
    task: DownloadTask,
) -> Result<DownloadOutcome, String> {
    let ctl = jobs.register(&task.id)?;
    let id = task.id.clone();
    let _tool = TOOL_LOCK.read().await;
    let result = download::run(&app, task, ctl).await;
    jobs.remove(&id);
    result
}

#[tauri::command]
fn cancel_download(jobs: State<'_, Jobs>, id: String) {
    jobs.cancel(&id);
}

#[tauri::command]
fn load_settings(app: AppHandle) -> Settings {
    settings::load(&app)
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    clipboard::ENABLED.store(settings.catch_links, Ordering::Relaxed);
    settings::save(&app, &settings)
}

#[tauri::command]
async fn fetch_playlist(app: AppHandle, url: String) -> Result<metadata::Playlist, String> {
    let _tool = TOOL_LOCK.read().await;
    let cookies = settings::load(&app).cookies_file;
    metadata::playlist(&url, cookies.as_deref()).await
}

#[tauri::command]
async fn copy_error_report(app: AppHandle, url: String, message: String, settings: String) -> Result<(), String> {
    let downloader = downloader_version().await.unwrap_or_else(|_| "unknown".into());
    report::copy(&app, &url, &message, &settings, &downloader)
}

#[tauri::command]
fn load_history(app: AppHandle) -> Vec<history::Entry> {
    history::load(&app)
}

#[tauri::command]
fn save_history(app: AppHandle, entries: Vec<history::Entry>) -> Result<(), String> {
    history::save(&app, entries)
}

#[tauri::command]
fn notify_user(app: AppHandle, title: String, body: String, reveal: Option<String>) -> Result<(), String> {
    notify::show(&app, &title, &body, reveal)
}

#[tauri::command]
async fn pick_folder(app: AppHandle, current: Option<String>) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app.dialog().file().set_title("Choose where downloads are saved");
    if let Some(dir) = current.filter(|d| PathBuf::from(d).is_dir()) {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_folder(move |p| {
        let _ = tx.send(p);
    });
    let picked = rx.await.ok().flatten()?.into_path().ok()?;
    Some(picked.to_string_lossy().into_owned())
}

#[tauri::command]
async fn pick_cookies_file(app: AppHandle) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Choose a cookies.txt file")
        .add_filter("Cookies file", &["txt"])
        .pick_file(move |p| {
            let _ = tx.send(p);
        });
    let picked = rx.await.ok().flatten()?.into_path().ok()?;
    Some(picked.to_string_lossy().into_owned())
}

#[tauri::command]
fn reveal_file(app: AppHandle, path: String) -> Result<(), String> {
    if !PathBuf::from(&path).exists() {
        return Err("That file has been moved or deleted.".into());
    }
    app.opener()
        .reveal_item_in_dir(&path)
        .map_err(|e| format!("The folder couldn't be opened: {e}"))
}

#[tauri::command]
async fn downloader_version() -> Result<String, String> {
    let mut cmd = process::command(Tool::YtDlp)?;
    cmd.args(["--ignore-config", "--version"]);
    let out = process::output(cmd, 60).await?;
    Ok(out.stdout.trim().to_string())
}

/// Sites change often enough that yt-dlp needs updating more than the app does.
#[tauri::command]
async fn update_downloader() -> Result<String, String> {
    replace_downloader()
        .await?
        .ok_or_else(|| "Wait for current downloads to finish, then update.".into())
}

/// The background version: does nothing when the downloader is busy.
#[tauri::command]
async fn auto_update_downloader() -> Result<Option<String>, String> {
    replace_downloader().await
}

async fn replace_downloader() -> Result<Option<String>, String> {
    let Ok(_alone) = TOOL_LOCK.try_write() else { return Ok(None) };
    let mut cmd = process::command(Tool::YtDlp)?;
    cmd.args(["--ignore-config", "-U"]);
    let out = process::output(cmd, 300).await?;
    if !out.success {
        return Err("The update didn't go through. Check your connection and try again.".into());
    }
    downloader_version().await.map(Some)
}

#[tauri::command]
fn hide_to_tray(app: AppHandle) -> Result<(), String> {
    tray::hide(&app)
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

/// Looks for a newer Clipdock and downloads it. Returns its version once it is
/// ready to install, or None when this is already the newest.
#[tauri::command]
async fn prepare_app_update(
    app: AppHandle,
    ready: State<'_, ReadyUpdate>,
) -> Result<Option<String>, String> {
    updates::prepare(&app, &ready).await
}

/// Closes Clipdock, installs the prepared update and opens the new version.
#[tauri::command]
async fn install_app_update(
    app: AppHandle,
    jobs: State<'_, Jobs>,
    ready: State<'_, ReadyUpdate>,
) -> Result<(), String> {
    if jobs.any_active() {
        return Err("Wait for current downloads to finish, then update.".into());
    }
    updates::install(&app, &ready).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Opening Clipdock again brings back the one already running.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| tray::show(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_drag::init())
        .setup(|app| {
            let on = settings::load(app.handle()).catch_links;
            clipboard::ENABLED.store(on, Ordering::Relaxed);
            clipboard::watch(app.handle().clone());
            Ok(())
        })
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Jobs::default())
        .manage(ReadyUpdate::default())
        .invoke_handler(tauri::generate_handler![
            fetch_metadata,
            fetch_thumbnail,
            start_download,
            cancel_download,
            load_settings,
            save_settings,
            pick_folder,
            pick_cookies_file,
            reveal_file,
            downloader_version,
            update_downloader,
            auto_update_downloader,
            app_version,
            prepare_app_update,
            install_app_update,
            hide_to_tray,
            quit_app,
            fetch_playlist,
            load_history,
            save_history,
            notify_user,
            copy_error_report,
        ])
        .build(tauri::generate_context!())
        .expect("Clipdock failed to start")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                use tauri::Manager;
                app.state::<Jobs>().cancel_all();
            }
        });
}
