//! Windows notifications. Clicking one shows the file, or brings Clipdock back.

use tauri::AppHandle;

#[cfg(windows)]
pub fn show(app: &AppHandle, title: &str, body: &str, reveal: Option<String>) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    use tauri_winrt_notification::Toast;

    let handle = app.clone();
    Toast::new(&app.config().identifier)
        .title(title)
        .text1(body)
        .on_activated(move |_| {
            match &reveal {
                Some(path) => {
                    let _ = handle.opener().reveal_item_in_dir(path);
                }
                None => crate::tray::show(&handle),
            }
            Ok(())
        })
        .show()
        .map_err(|e| e.to_string())
}

#[cfg(not(windows))]
pub fn show(_: &AppHandle, title: &str, body: &str, _: Option<String>) -> Result<(), String> {
    eprintln!("notification: {title}: {body}");
    Ok(())
}
