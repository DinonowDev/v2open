//! Tray icon and menu. Labels come from the UI in the current language (`set_tray_labels`), so the
//! tray uses the same locale files as every other string; English until the UI sends them.

use serde_json::Value;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

/// Menu items whose text changes with the language and the connection.
pub struct TrayItems {
    status: MenuItem<Wry>,
    show: MenuItem<Wry>,
    connect: MenuItem<Wry>,
    disconnect: MenuItem<Wry>,
    quit: MenuItem<Wry>,
}

pub struct TrayState(pub Mutex<Option<TrayItems>>);

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn build(app: &tauri::App) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, "status", "Not connected", false, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", "Open V2Open", true, None::<&str>)?;
    let connect = MenuItem::with_id(app, "connect", "Connect", true, None::<&str>)?;
    let disconnect = MenuItem::with_id(app, "disconnect", "Disconnect", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit V2Open", true, None::<&str>)?;
    let sep0 = PredefinedMenuItem::separator(app)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&status, &sep0, &show, &sep1, &connect, &disconnect, &sep2, &quit])?;
    let mut builder = TrayIconBuilder::with_id("main").menu(&menu).tooltip("V2Open").show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main(app),
            "connect" => crate::tray_connect(app),
            "disconnect" => crate::tray_disconnect(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;
    app.manage(TrayState(Mutex::new(Some(TrayItems { status, show, connect, disconnect, quit }))));
    Ok(())
}

/// `set_tray_labels({show, connect, disconnect, quit, status, connected?})` from the UI after the
/// language loads or the connection changes. Missing keys keep their text.
#[tauri::command]
pub fn set_tray_labels(app: AppHandle, labels: Value) {
    let Some(state) = app.try_state::<TrayState>() else { return };
    let guard = state.0.lock().unwrap_or_else(|e| e.into_inner());
    let Some(items) = guard.as_ref() else { return };
    let text = |key: &str| labels[key].as_str().filter(|s| !s.is_empty()).map(String::from);
    if let Some(t) = text("status") {
        let _ = items.status.set_text(&t);
        if let Some(tray) = app.tray_by_id("main") {
            let _ = tray.set_tooltip(Some(format!("V2Open · {t}")));
        }
    }
    if let Some(t) = text("show") {
        let _ = items.show.set_text(t);
    }
    if let Some(t) = text("connect") {
        let _ = items.connect.set_text(t);
    }
    if let Some(t) = text("disconnect") {
        let _ = items.disconnect.set_text(t);
    }
    if let Some(t) = text("quit") {
        let _ = items.quit.set_text(t);
    }
    if let Some(on) = labels["connected"].as_bool() {
        let _ = items.connect.set_enabled(!on);
        let _ = items.disconnect.set_enabled(on);
    }
}

/// Whether a tray icon exists (closing the window then hides it instead of quitting).
pub fn has_tray(app: &AppHandle) -> bool {
    app.try_state::<TrayState>().is_some()
}
