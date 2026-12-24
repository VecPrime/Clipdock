mod download;
mod errors;
mod metadata;
mod naming;
mod process;
mod settings;
mod srt;

use std::path::PathBuf;

use base64::Engine;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use download::{DownloadOutcome, DownloadTask};
use metadata::VideoInfo;
use process::{Jobs, Tool};
use settings::Settings;

#[tauri::command]
async fn fetch_metadata(app: AppHandle, url: String) -> Result<VideoInfo, String> {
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
    settings::save(&app, &settings)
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
async fn update_downloader(jobs: State<'_, Jobs>) -> Result<String, String> {
    if jobs.any_active() {
        return Err("Wait for current downloads to finish, then update.".into());
    }
    let mut cmd = process::command(Tool::YtDlp)?;
    cmd.args(["--ignore-config", "-U"]);
    let out = process::output(cmd, 300).await?;
    if !out.success {
        return Err("The update didn't go through. Check your connection and try again.".into());
    }
    downloader_version().await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Jobs::default())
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
