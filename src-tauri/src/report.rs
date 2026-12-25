//! Puts a failed link's details on the clipboard, ready to paste into a message.

use std::sync::Mutex;

use tauri::AppHandle;

use crate::{errors, metadata};

/// Kept alive, because some systems forget the text when its owner goes away.
static CLIPBOARD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

pub fn copy(app: &AppHandle, link: &str, message: &str, settings: &str, downloader: &str) -> Result<(), String> {
    let key = metadata::check_url(link).map(|(url, _)| url.to_string()).unwrap_or_default();
    let text = format!(
        "Clipdock {} on {}, downloader {downloader}\nLink: {link}\nSettings: {settings}\nError: {message}\n\n{}",
        app.package_info().version,
        std::env::consts::OS,
        errors::details(&key).unwrap_or_else(|| "No output from the downloader.".into()),
    );
    let fail = |_| "The clipboard couldn't be used. Try again.".to_string();
    let mut held = CLIPBOARD.lock().map_err(|_| "The clipboard is busy.".to_string())?;
    if held.is_none() {
        *held = Some(arboard::Clipboard::new().map_err(fail)?);
    }
    match held.as_mut() {
        Some(board) => board.set_text(text).map_err(fail),
        None => Ok(()),
    }
}
