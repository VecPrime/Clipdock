//! Notices when a web address is copied. Nothing is stored or sent anywhere,
//! and the clipboard is left alone while the setting is off.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Emitter};

pub static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn watch(app: AppHandle) {
    thread::spawn(move || {
        let mut clipboard = None;
        // None until the first look, so what was copied earlier is ignored.
        let mut last: Option<String> = None;
        loop {
            thread::sleep(Duration::from_millis(900));
            if !ENABLED.load(Ordering::Relaxed) {
                last = None;
                continue;
            }
            if clipboard.is_none() {
                clipboard = arboard::Clipboard::new().ok();
            }
            let Some(board) = clipboard.as_mut() else { continue };
            let now = board.get_text().unwrap_or_default().trim().to_string();
            if last.as_ref().is_some_and(|old| *old != now) && looks_like_link(&now) {
                let _ = app.emit("link-copied", &now);
            }
            last = Some(now);
        }
    });
}

fn looks_like_link(text: &str) -> bool {
    (text.starts_with("https://") || text.starts_with("http://"))
        && text.len() < 2000
        && !text.contains(char::is_whitespace)
}
