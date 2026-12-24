//! The notification-area icon, shown only while the window is tucked away.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::process::Jobs;

const ID: &str = "main";

pub fn hide(app: &AppHandle) -> Result<(), String> {
    let fail = |e: tauri::Error| format!("Clipdock couldn't move to the tray: {e}");
    match app.tray_by_id(ID) {
        Some(icon) => icon.set_visible(true).map_err(fail)?,
        None => create(app).map_err(fail)?,
    }
    // Only hide once there is something to bring it back with.
    match app.get_webview_window("main") {
        Some(window) => window.hide().map_err(fail),
        None => Ok(()),
    }
}

pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    if let Some(icon) = app.tray_by_id(ID) {
        let _ = icon.set_visible(false);
    }
}

fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Clipdock", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Close Clipdock", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip("Clipdock")
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show(app),
            // With downloads running, ask in the window before stopping them.
            "quit" if app.state::<Jobs>().any_active() => {
                show(app);
                let _ = app.emit("ask-to-close", ());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|icon, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(icon.app_handle());
            }
        });
    if let Some(image) = app.default_window_icon() {
        tray = tray.icon(image.clone());
    }
    tray.build(app)?;
    Ok(())
}
