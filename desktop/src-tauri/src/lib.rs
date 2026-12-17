//! V2Open desktop (Windows / Linux) — a thin Tauri shell over the shared Rust core.
//!
//! The web UI (`desktop/ui`) calls one command, `rpc(method, args)`, which goes through the same
//! C ABI the macOS app (`v2_init` / `v2_call` / `v2_free`) and the Android app (JNI) use, so the
//! envelope is the same `{ok, data | error}` and panics in the core come back as `internal error`.
//! Every call runs on a blocking thread: many RPCs (ping, connect, subscription refresh) are slow.

use serde_json::{json, Value};
use std::ffi::{CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, RunEvent};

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
fn tray_connect(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if !open_core(&app) {
            return;
        }
        let state = call("state", &json!({}));
        let id = state["data"]["settings"]["selected_id"].as_str().unwrap_or("").to_string();
        let _ = call("connect", &json!({"id": id}));
        let _ = app.emit("core-changed", ());
    });
}

fn tray_disconnect(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = call("disconnect", &json!({}));
        let _ = app.emit("core-changed", ());
    });
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show V2Open", true, None::<&str>)?;
    let connect = MenuItem::with_id(app, "connect", "Connect", true, None::<&str>)?;
    let disconnect = MenuItem::with_id(app, "disconnect", "Disconnect", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit V2Open", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&show, &sep1, &connect, &disconnect, &sep2, &quit])?;
    let mut builder = TrayIconBuilder::with_id("main").menu(&menu).tooltip("V2Open");
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "connect" => tray_connect(app),
            "disconnect" => tray_disconnect(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .invoke_handler(tauri::generate_handler![rpc, platform])
        .setup(|app| {
            let handle = app.handle().clone();
            // Open the core and clean up after a crash (system proxy pointing at a dead port) off
            // the main thread, so the window shows at once.
            std::thread::spawn(move || {
                if open_core(&handle) {
                    let _ = call("recover", &json!({}));
                }
                let _ = handle.emit("core-changed", ());
            });
            // A tray is optional: Linux desktops without an AppIndicator host just have none.
            if let Err(err) = build_tray(app) {
                eprintln!("[v2open] no tray icon: {err}");
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building the V2Open desktop app");
    app.run(|_app, event| {
        if let RunEvent::Exit = event {
            // Leaving: stop the engine and put the system proxy back.
            if OPENED.get().copied().unwrap_or(false) {
                let _ = call("disconnect", &json!({}));
            }
        }
    });
}
