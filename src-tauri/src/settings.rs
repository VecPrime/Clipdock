//! Preferences, kept as plain JSON in the app's config folder.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub save_dir: String,
    /// Preset applied to every new link, or empty to follow the detected format.
    pub default_preset: String,
    pub filename_template: String,
    pub thumbnail_format: String,
    /// Convert anything Premiere Pro or CapCut may reject to H.264/AAC MP4.
    pub editor_ready: bool,
    pub max_parallel: u32,
    pub cookies_file: Option<String>,
    /// The minimize button hides to the notification area.
    pub minimize_to_tray: bool,
    pub animations: bool,
    /// Say when downloads finish while Clipdock is in the background.
    pub notify: bool,
    /// Offer to download links as they are copied.
    pub catch_links: bool,
    pub update_downloader: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            save_dir: String::new(),
            default_preset: String::new(),
            filename_template: "{platform}_{title}_{date}".into(),
            thumbnail_format: "jpg".into(),
            editor_ready: true,
            max_parallel: 2,
            cookies_file: None,
            minimize_to_tray: false,
            animations: true,
            notify: true,
            catch_links: true,
            update_downloader: true,
        }
    }
}

fn file(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|d| d.join("settings.json"))
        .map_err(|e| e.to_string())
}

pub fn load(app: &AppHandle) -> Settings {
    let mut s: Settings = file(app)
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    // First run, or the saved folder was on a drive that is gone.
    if s.save_dir.is_empty() || !PathBuf::from(&s.save_dir).is_dir() {
        if let Ok(dir) = app.path().download_dir().or_else(|_| app.path().home_dir()) {
            s.save_dir = dir.to_string_lossy().into_owned();
        }
    }
    s
}

pub fn save(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let path = file(app)?;
    let fail = |e: std::io::Error| format!("Settings couldn't be saved: {e}");
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(fail)?;
    }
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    // Write beside, then swap, so a crash can't leave half a file.
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(fail)?;
    std::fs::rename(&tmp, &path).map_err(fail)
}
