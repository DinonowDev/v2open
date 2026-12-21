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
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;

mod files;
mod notify;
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

/// AppImage only: the bundle is a FUSE mount that only this user can read, so the root TUN
/// supervisor (pkexec) gets "Permission denied" on the engines inside it. Runs the engines from a
/// copy in the library folder instead (made once per app version). `None` outside an AppImage.
fn appimage_engines(singbox: &Path, data: &Path) -> Option<PathBuf> {
    if !cfg!(target_os = "linux") || std::env::var_os("APPIMAGE").is_none() {
        return None;
    }
    let src = singbox.parent()?;
    let name = singbox.file_name()?;
    match copy_engines(src, &data.join("engines").join("appimage"), env!("CARGO_PKG_VERSION")) {
        Ok(dir) => Some(dir.join(name)),
        Err(err) => {
            eprintln!("V2Open: could not copy the engines out of the AppImage: {err}");
            None
        }
    }
}

/// Copies the files of `src` into `dest` (permissions kept) unless `dest` already holds this
/// `version`. Writes to a temporary folder first, so a half-done copy is never used.
fn copy_engines(src: &Path, dest: &Path, version: &str) -> std::io::Result<PathBuf> {
    let stamp = dest.join(".version");
    if std::fs::read_to_string(&stamp).ok().as_deref() == Some(version) {
        return Ok(dest.to_path_buf());
    }
    let mut tmp = dest.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            std::fs::copy(entry.path(), tmp.join(entry.file_name()))?;
        }
    }
    std::fs::write(tmp.join(".version"), version)?;
    let _ = std::fs::remove_dir_all(dest);
    std::fs::rename(&tmp, dest)?;
    Ok(dest.to_path_buf())
}

/// Opens the core once. Returns false when it could not open (the UI then shows the error).
fn open_core(app: &AppHandle) -> bool {
    *OPENED.get_or_init(|| {
        let paths = PATHS.get_or_init(|| {
            let data = data_dir();
            let singbox = singbox_path(app);
            Paths { singbox: appimage_engines(&singbox, &data).unwrap_or(singbox), data }
        });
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
    if matches!(method.as_str(), "disconnect" | "select") {
        user_stop();
    }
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
    user_stop();
    std::thread::spawn(move || {
        let _ = call("disconnect", &json!({}));
        let _ = app.emit("core-changed", ());
    });
}

/// Notification state shared by the monitor and the commands that stop the tunnel on purpose.
static WATCHER: Mutex<Option<notify::Watcher>> = Mutex::new(None);

fn watcher<R>(f: impl FnOnce(&mut notify::Watcher) -> R) -> R {
    let mut guard = WATCHER.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(|| notify::Watcher::new(PATHS.get().map(|p| p.data.as_path()))))
}

/// Disconnect or a config switch from the user: the drop that follows is not "unexpected".
pub(crate) fn user_stop() {
    watcher(|w| w.user_stop());
}

fn show_notes(app: &AppHandle, notes: Vec<notify::Note>) {
    for note in notes {
        let _ = app.notification().builder().title(&note.title).body(&note.body).show();
    }
}

/// The session monitor, like the Mac's tick timer (`Model.performTick`): `tick` every second while
/// a tunnel is up, connecting or reconnecting, every 4 s otherwise. `tick` notices an engine that
/// died by itself and, with `auto_reconnect` on, reconnects on the core's schedule (docs/rpc.md).
/// Running here instead of in the page keeps it going while the window is hidden in the tray.
/// Each tick's `runtime` goes to the UI as `core-tick`; a change of connected / phase also sends
/// `core-changed` so the page reloads the full state.
///
/// It also shows the notifications (`notify.rs`: unexpected disconnect, connection errors,
/// subscription limits every 10 minutes) and handles a wake from sleep (`stop_on_sleep`,
/// `reconnect_after_wake`). Settings are re-read from `state` when the phase changes and every minute.
fn start_monitor(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last = (false, String::new());
        let mut settings = Value::Null;
        let mut settings_at: Option<Instant> = None;
        let mut subs_at: Option<Instant> = None;
        loop {
            let busy = last.0 || matches!(last.1.as_str(), "connecting" | "reconnecting");
            let pause = if busy { 1000 } else { 4000 };
            let before = SystemTime::now();
            std::thread::sleep(Duration::from_millis(pause));
            if !OPENED.get().copied().unwrap_or(false) {
                continue;
            }
            let elapsed = SystemTime::now().duration_since(before).map(|d| d.as_millis() as u64).unwrap_or(0);
            if settings_at.map_or(true, |t| t.elapsed() > Duration::from_secs(60)) {
                let state = call("state", &json!({}));
                settings = state["data"]["settings"].clone();
                settings_at = Some(Instant::now());
                if subs_at.map_or(true, |t| t.elapsed() > Duration::from_secs(600)) {
                    subs_at = Some(Instant::now());
                    let unix = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                    show_notes(&app, watcher(|w| w.subscriptions(&state["data"], unix)));
                }
            }
            if notify::woke(pause, elapsed) {
                let (stop, connect) = notify::wake_actions(&settings, last.0);
                if stop {
                    user_stop();
                    let _ = call("disconnect", &json!({}));
                }
                if connect {
                    let _ = call("connect", &json!({}));
                }
                if stop || connect {
                    let _ = app.emit("core-changed", ());
                }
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
                settings_at = None;
                let _ = app.emit("core-changed", ());
            }
            show_notes(&app, watcher(|w| w.step(runtime, &settings)));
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
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![AUTOSTART_ARG])))
        .invoke_handler(tauri::generate_handler![
            rpc,
            platform,
            autostart_get,
            autostart_set,
            tray::set_tray_labels,
            tray::set_app_icon,
            files::pick_file,
            files::read_import_file,
            files::save_file,
            files::save_text_file,
            files::qr_svg,
            files::reveal_path,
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

#[cfg(test)]
mod tests {
    use super::copy_engines;
    use std::fs;

    #[test]
    fn copy_engines_copies_once_per_version_and_keeps_exec_bits() {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("v2o-engines-{}-{nanos}", std::process::id()));
        let src = root.join("mount/binaries");
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join("sing-box"), b"v1").unwrap();
        fs::write(src.join("geoip.dat"), b"geo").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(src.join("sing-box"), fs::Permissions::from_mode(0o755)).unwrap();
        }
        let dest = root.join("data/engines/appimage");
        let out = copy_engines(&src, &dest, "1.0.0").unwrap();
        assert_eq!(out, dest);
        assert_eq!(fs::read(dest.join("sing-box")).unwrap(), b"v1");
        assert_eq!(fs::read(dest.join("geoip.dat")).unwrap(), b"geo");
        assert!(!dest.join("sub").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(dest.join("sing-box")).unwrap().permissions().mode() & 0o777, 0o755);
        }
        // Same version: left alone. New version: replaced.
        fs::write(src.join("sing-box"), b"v2").unwrap();
        copy_engines(&src, &dest, "1.0.0").unwrap();
        assert_eq!(fs::read(dest.join("sing-box")).unwrap(), b"v1");
        copy_engines(&src, &dest, "1.1.0").unwrap();
        assert_eq!(fs::read(dest.join("sing-box")).unwrap(), b"v2");
        let _ = fs::remove_dir_all(&root);
    }
}
