//! V2Open desktop (Windows / Linux) — a thin Tauri shell over the shared Rust core.
//!
//! The web UI (`desktop/ui`) calls one command, `rpc(method, args)`, which goes through the same
//! C ABI the macOS app (`v2_init` / `v2_call` / `v2_free`) and the Android app (JNI) use, so the
//! envelope is the same `{ok, data | error}` and panics in the core come back as `internal error`.
//! Every call runs on a blocking thread: many RPCs (ping, connect, subscription refresh) are slow.

use serde_json::{json, Value};
use std::ffi::{CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::ManagerExt;

mod files;
mod tray;
mod update;

/// Argument the login item starts the app with (`start at login`).
const AUTOSTART_ARG: &str = "--autostart";

/// Engine file names in the bundled `binaries/` folder.
const EXE: &str = if cfg!(windows) { ".exe" } else { "" };

/// Where the core keeps its library, logs and configs; the engine it launches.
struct Paths {
    data: PathBuf,
    singbox: PathBuf,
}

static PATHS: OnceLock<Paths> = OnceLock::new();
static OPENED: OnceLock<bool> = OnceLock::new();

/// Per-user data folder: `%APPDATA%\V2Open` on Windows, `$XDG_DATA_HOME/V2Open` (or
/// `~/.local/share/V2Open`) on Linux. On macOS (development only) a separate
/// `V2Open-Desktop-Dev` folder, so a test run never touches the real Mac app's library.
/// `V2OPEN_DATA_DIR` overrides it everywhere.
fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("V2OPEN_DATA_DIR") {
        return PathBuf::from(dir);
    }
    let home = || std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    if cfg!(windows) {
        let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| home().join("AppData").join("Roaming"));
        return base.join("V2Open");
    }
    if cfg!(target_os = "macos") {
        return home().join("Library/Application Support/V2Open-Desktop-Dev");
    }
    let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".local/share"));
    base.join("V2Open")
}

/// The sing-box binary: `V2OPEN_SINGBOX`, then the bundle's `binaries/` resource folder, then (dev
/// builds) `src-tauri/binaries/` and, on a Mac, the repo's `binaries/macos/`.
fn singbox_path(app: &AppHandle) -> PathBuf {
    if let Some(path) = std::env::var_os("V2OPEN_SINGBOX") {
        return PathBuf::from(path);
    }
    let name = format!("sing-box{EXE}");
    let mut candidates = Vec::new();
    if let Ok(dir) = app.path().resource_dir() {
        candidates.push(dir.join("binaries").join(&name));
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    candidates.push(manifest.join("binaries").join(&name));
    if cfg!(target_os = "macos") {
        candidates.push(manifest.join("../../binaries/macos/sing-box"));
    }
    candidates.iter().find(|p| p.is_file()).cloned().unwrap_or_else(|| candidates[0].clone())
}

/// Opens the core once. Returns false when it could not open (the UI then shows the error).
fn open_core(app: &AppHandle) -> bool {
    *OPENED.get_or_init(|| {
        let paths = PATHS.get_or_init(|| Paths { data: data_dir(), singbox: singbox_path(app) });
        let _ = std::fs::create_dir_all(&paths.data);
        let rules = paths.data.join("rulesets");
        let (Ok(d), Ok(b), Ok(r)) = (
            CString::new(paths.data.display().to_string()),
            CString::new(paths.singbox.display().to_string()),
            CString::new(rules.display().to_string()),
        ) else {
            return false;
        };
        v2core::v2_init(d.as_ptr(), b.as_ptr(), r.as_ptr()) == 0
    })
}

/// One core call through the C ABI: `{ok, data}` or `{ok: false, error}`.
fn call(method: &str, args: &Value) -> Value {
    let (Ok(m), Ok(a)) = (CString::new(method), CString::new(args.to_string())) else {
        return json!({"ok": false, "error": "bad call"});
    };
    let ptr = v2core::v2_call(m.as_ptr(), a.as_ptr());
    if ptr.is_null() {
        return json!({"ok": false, "error": "internal error"});
    }
    let text = unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned();
    v2core::v2_free(ptr);
    serde_json::from_str(&text).unwrap_or_else(|_| json!({"ok": false, "error": "bad reply"}))
}

/// `rpc(method, args)` from the UI. Runs off the main thread.
#[tauri::command]
async fn rpc(app: AppHandle, method: String, args: Option<Value>) -> Value {
    let args = args.unwrap_or_else(|| json!({}));
    let changes = matches!(method.as_str(), "connect" | "disconnect" | "select");
    let handle = app.clone();
    let reply = tauri::async_runtime::spawn_blocking(move || {
        if !open_core(&handle) {
            return json!({"ok": false, "error": "not ready"});
        }
        call(&method, &args)
    })
    .await
    .unwrap_or_else(|_| json!({"ok": false, "error": "internal error"}));
    if changes {
        let _ = app.emit("core-changed", ());
    }
    reply
}

/// Platform facts for About and for hiding controls the OS cannot do.
#[tauri::command]
fn platform() -> Value {
    let paths = PATHS.get();
    json!({
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "shell_version": env!("CARGO_PKG_VERSION"),
        "data_dir": paths.map(|p| p.data.display().to_string()).unwrap_or_default(),
        "engine": paths.map(|p| p.singbox.display().to_string()).unwrap_or_default(),
        "engine_found": paths.map(|p| p.singbox.is_file()).unwrap_or(false),
    })
}

/// Connect to the selected config (tray menu).
pub(crate) fn tray_connect(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if !open_core(&app) {
            return;
        }
        let state = call("state", &json!({}));
        let settings = &state["data"]["settings"];
        let id = settings["selected_id"].as_str().unwrap_or("").to_string();
        let smart = settings["smart_connect"].as_bool().unwrap_or(false);
        let _ = call("connect", &json!({"id": id, "smart": smart}));
        let _ = app.emit("core-changed", ());
    });
}

pub(crate) fn tray_disconnect(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = call("disconnect", &json!({}));
        let _ = app.emit("core-changed", ());
    });
}

/// The session monitor, like the Mac's tick timer (`Model.performTick`): `tick` every second while
/// a tunnel is up, connecting or reconnecting, every 4 s otherwise. `tick` notices an engine that
/// died by itself and, with `auto_reconnect` on, reconnects on the core's schedule (docs/rpc.md).
/// Running here instead of in the page keeps it going while the window is hidden in the tray.
/// Each tick's `runtime` goes to the UI as `core-tick`; a change of connected / phase also sends
/// `core-changed` so the page reloads the full state.
fn start_monitor(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last = (false, String::new());
        loop {
            let busy = last.0 || matches!(last.1.as_str(), "connecting" | "reconnecting");
            std::thread::sleep(Duration::from_millis(if busy { 1000 } else { 4000 }));
            if !OPENED.get().copied().unwrap_or(false) {
                continue;
            }
            let reply = call("tick", &json!({}));
            let runtime = &reply["data"]["runtime"];
            if !runtime.is_object() {
                continue;
            }
            let now = (runtime["connected"].as_bool().unwrap_or(false), runtime["phase"].as_str().unwrap_or("").to_string());
            let _ = app.emit("core-tick", runtime.clone());
            if now != last {
                last = now;
                let _ = app.emit("core-changed", ());
            }
        }
    });
}

/// `autostart_get()` → whether the app starts at login.
#[tauri::command]
fn autostart_get(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

/// `autostart_set(on)`: adds or removes the login item (Windows `Run` key, Linux
/// `~/.config/autostart/*.desktop`). Error: `could not change start at login`.
#[tauri::command]
fn autostart_set(app: AppHandle, on: bool) -> Result<bool, String> {
    let launcher = app.autolaunch();
    let result = if on { launcher.enable() } else { launcher.disable() };
    result.map_err(|_| "could not change start at login".to_string())?;
    Ok(launcher.is_enabled().unwrap_or(on))
}

static QUITTING: AtomicBool = AtomicBool::new(false);

pub fn run() {
    let app = tauri::Builder::default()
        // A second launch (desktop shortcut, login item) shows the running window instead of
        // opening a second core on the same library.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| tray::show_main(app)))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![AUTOSTART_ARG])))
        .invoke_handler(tauri::generate_handler![
            rpc,
            platform,
            autostart_get,
            autostart_set,
            tray::set_tray_labels,
            files::pick_file,
            files::read_import_file,
            update::check_update,
            update::download_update,
            update::open_release_page
        ])
        .setup(|app| {
            // A tray is optional: Linux desktops without an AppIndicator host just have none.
            if let Err(err) = tray::build(app) {
                eprintln!("[v2open] no tray icon: {err}");
            }
            let handle = app.handle().clone();
            // Open the core and clean up after a crash (system proxy pointing at a dead port) off
            // the main thread. The window starts hidden and shows once the core says whether to
            // start in the tray (`start_minimized`, only when a tray icon exists).
            std::thread::spawn(move || {
                let mut minimized = false;
                if open_core(&handle) {
                    let _ = call("recover", &json!({}));
                    let state = call("state", &json!({}));
                    minimized = state["data"]["settings"]["start_minimized"].as_bool().unwrap_or(false);
                }
                if !(minimized && tray::has_tray(&handle)) {
                    let main = handle.clone();
                    let _ = handle.run_on_main_thread(move || tray::show_main(&main));
                }
                let _ = handle.emit("core-changed", ());
            });
            start_monitor(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            // With a tray icon, closing the window keeps the app (and the tunnel) running in the
            // tray, like the Mac menu bar app; Quit is in the tray menu.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if tray::has_tray(window.app_handle()) && !QUITTING.load(Ordering::SeqCst) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building the V2Open desktop app");
    app.run(|_app, event| match event {
        RunEvent::ExitRequested { .. } => QUITTING.store(true, Ordering::SeqCst),
        RunEvent::Exit => {
            // Leaving: stop the engine and put the system proxy back.
            if OPENED.get().copied().unwrap_or(false) {
                let _ = call("disconnect", &json!({}));
            }
        }
        _ => {}
    });
}
