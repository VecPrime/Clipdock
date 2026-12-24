//! Updating Clipdock itself from its GitHub releases.
//!
//! The updater plugin refuses any file that wasn't signed with the private key
//! matching `plugins.updater.pubkey` in tauri.conf.json.

use tauri::AppHandle;
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex;

/// An update that has been downloaded and is waiting for a restart. The lock is
/// held while downloading, so two checks can't fetch the same file twice.
#[derive(Default)]
pub struct ReadyUpdate(Mutex<Option<(Update, Vec<u8>)>>);

const UNREACHABLE: &str = "Clipdock couldn't check for updates. Try again later.";

pub async fn prepare(app: &AppHandle, ready: &ReadyUpdate) -> Result<Option<String>, String> {
    let mut slot = ready.0.lock().await;
    let found = app
        .updater()
        .map_err(|_| UNREACHABLE)?
        .check()
        .await
        .map_err(|_| UNREACHABLE)?;
    let Some(update) = found else {
        *slot = None;
        return Ok(None);
    };
    let version = update.version.clone();
    if slot.as_ref().is_some_and(|(have, _)| have.version == version) {
        return Ok(Some(version));
    }
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|_| "The update didn't download correctly. Try again later.")?;
    *slot = Some((update, bytes));
    Ok(Some(version))
}

pub async fn install(app: &AppHandle, ready: &ReadyUpdate) -> Result<(), String> {
    let slot = ready.0.lock().await;
    let (update, bytes) = slot.as_ref().ok_or("There's no update ready to install.")?;
    // On Windows this starts the installer and exits; the installer reopens the app.
    update
        .install(bytes)
        .map_err(|e| format!("The update couldn't be installed: {e}"))?;
    app.restart()
}
