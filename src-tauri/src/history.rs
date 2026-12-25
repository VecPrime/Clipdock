//! Finished downloads, kept in a plain JSON file next to the settings.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

const LIMIT: usize = 500;

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub url: String,
    pub platform: String,
    pub title: String,
    pub summary: String,
    pub path: String,
    pub size: u64,
    /// Milliseconds since 1970.
    pub finished_at: u64,
    /// The clip's in and out points, if it was trimmed.
    #[serde(default)]
    pub trim: Option<serde_json::Value>,
}

fn file(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    Ok(dir.join("history.json"))
}

pub fn load(app: &AppHandle) -> Vec<Entry> {
    file(app)
        .ok()
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save(app: &AppHandle, mut entries: Vec<Entry>) -> Result<(), String> {
    entries.truncate(LIMIT);
    let fail = |e: std::io::Error| format!("History couldn't be saved: {e}");
    let path = file(app)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(fail)?;
    }
    let json = serde_json::to_vec(&entries).map_err(|e| e.to_string())?;
    // Write beside it first, so a crash can't leave half a file.
    let temp = path.with_extension("tmp");
    fs::write(&temp, json).map_err(fail)?;
    fs::rename(&temp, &path).map_err(fail)
}
