#![recursion_limit = "512"]

#[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "android", target_os = "windows", target_os = "linux")))]
compile_error!("v2core supports macOS, iOS, Android, Windows and Linux only");

mod app;
#[cfg(target_os = "android")]
mod android;
mod builder;
mod engines;
pub(crate) mod geosite;
mod diagnostics;
#[cfg(target_os = "macos")]
mod elevate;
#[cfg(any(target_os = "windows", target_os = "linux", test))]
pub(crate) mod desktop_os;
mod dns_items;
mod migrate;
mod npv;
mod openvpn;
mod parser;
mod platform;
mod routing;
mod local_auth;
mod sidecar;
mod ssr;
mod vault;
mod warp;
mod wifi;
mod zipper;
mod xray;
mod xray_balancers;

pub use app::{locate_core, support_dir, Core};
pub use builder::{build_config, preset};
pub use migrate::migrate_settings;
pub use engines::{engines_dir, migrate_legacy_layout, resolve_singbox, resolve_xray, SINGBOX_UPSTREAM};
pub use parser::{
    decode_profile_title, parse_clash_deeplink, parse_clash_yaml, parse_hiddify_deeplink, parse_link,
    parse_sub_scheme, parse_text, profile_title_from_headers,
};
pub use routing::{export_routes, parse_clash_rules, parse_routes};
pub use xray::document as xray_document;

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::PathBuf;
use std::sync::Mutex;

static CORE: Mutex<Option<Core>> = Mutex::new(None);

fn c_string(value: &str) -> *mut c_char {
    CString::new(value.replace('\0', "")).unwrap_or_else(|_| CString::new("").unwrap()).into_raw()
}

/// Open the local library. Safe to call once at startup.
#[no_mangle]
pub extern "C" fn v2_init(data_dir: *const c_char, singbox: *const c_char, rules: *const c_char) -> i32 {
    if data_dir.is_null() || singbox.is_null() || rules.is_null() {
        return -1;
    }
    let data = unsafe { CStr::from_ptr(data_dir) }.to_string_lossy();
    let bin = unsafe { CStr::from_ptr(singbox) }.to_string_lossy();
    let rule_dir = unsafe { CStr::from_ptr(rules) }.to_string_lossy();
    // A panic while opening (a broken library) returns -1 instead of aborting the app.
    let opened = std::panic::catch_unwind(|| Core::open(PathBuf::from(data.as_ref()), PathBuf::from(bin.as_ref()), PathBuf::from(rule_dir.as_ref())));
    match opened {
        Ok(core) => {
            *core_lock() = Some(core);
            0
        }
        Err(_) => -1,
    }
}

/// The core, even after a panic poisoned the lock: a parser bug must not stop every later call.
fn core_lock() -> std::sync::MutexGuard<'static, Option<Core>> {
    CORE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Stable error for a panic inside the core (a bug); the app keeps running instead of aborting.
pub const INTERNAL_ERROR: &str = "internal error";

/// `method` is a short name and `args` is a JSON object. The returned string must be freed with `v2_free`.
/// A panic never unwinds into Swift / Kotlin (that aborts the app and drops the VPN): it is
/// caught here and returned as `{"ok":false,"error":"internal error"}`.
#[no_mangle]
pub extern "C" fn v2_call(method: *const c_char, args: *const c_char) -> *mut c_char {
    if method.is_null() || args.is_null() {
        return c_string(r#"{"ok":false,"error":"bad call"}"#);
    }
    let method = unsafe { CStr::from_ptr(method) }.to_string_lossy().into_owned();
    let args_raw = unsafe { CStr::from_ptr(args) }.to_string_lossy().into_owned();
    match std::panic::catch_unwind(|| call_inner(&method, &args_raw)) {
        Ok(ptr) => ptr,
        Err(_) => c_string(&serde_json::json!({"ok": false, "error": INTERNAL_ERROR}).to_string()),
    }
}

fn call_inner(method: &str, args_raw: &str) -> *mut c_char {
    let method = std::borrow::Cow::Borrowed(method);
    let args = serde_json::from_str::<serde_json::Value>(args_raw).unwrap_or(serde_json::json!({}));
    if method == "speed" || method == "speed_start" || method == "speed_progress" {
        let plan = {
            let guard = core_lock();
            let Some(core) = guard.as_ref() else {
                return c_string(r#"{"ok":false,"error":"not ready"}"#);
            };
            core.speed_plan()
        };
        if method == "speed_progress" {
            let value = app::speed_progress_value();
            return c_string(&serde_json::json!({"ok": true, "data": value}).to_string());
        }
        if method == "speed_start" {
            return match app::speed_start_probe(plan) {
                Ok(value) => c_string(&serde_json::json!({"ok": true, "data": value}).to_string()),
                Err(err) => c_string(&serde_json::json!({"ok": false, "error": err}).to_string()),
            };
        }
        return match app::run_speed_probe(&plan) {
            Ok(value) => c_string(&serde_json::json!({"ok": true, "data": value}).to_string()),
            Err(err) => c_string(&serde_json::json!({"ok": false, "error": err}).to_string()),
        };
    }
    // Network-bound methods (ping, subscription refresh, geo downloads, tick's auto updates)
    // release the lock while they wait, so other calls — and the UI — are not blocked.
    let plan = {
        let mut guard = core_lock();
        let Some(core) = guard.as_mut() else {
            return c_string(r#"{"ok":false,"error":"not ready"}"#);
        };
        core.plan(&method, &args)
    };
    let result = match plan {
        Err(err) => Err(err),
        Ok(app::Plan::Done(value)) => Ok(value),
        Ok(app::Plan::Job(job)) => {
            let done = job.run();
            let mut guard = core_lock();
            match guard.as_mut() {
                Some(core) => core.finish(done),
                None => Err("not ready".into()),
            }
        }
        Ok(app::Plan::Normal) => {
            let mut guard = core_lock();
            match guard.as_mut() {
                Some(core) => core.dispatch(&method, &args),
                None => Err("not ready".into()),
            }
        }
    };
    match result {
        Ok(value) => c_string(&serde_json::json!({"ok": true, "data": value}).to_string()),
        Err(err) => {
            #[cfg(debug_assertions)]
            eprintln!("[v2core] {}: {}", method, err);
            c_string(&serde_json::json!({"ok": false, "error": err}).to_string())
        }
    }
}

#[no_mangle]
pub extern "C" fn v2_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe { drop(CString::from_raw(ptr)) }
    }
}
