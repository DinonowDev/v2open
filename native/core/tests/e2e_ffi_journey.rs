//! End-to-end user journey through the exact C ABI the Swift app calls
//! (`v2_init` / `v2_call` / `v2_free`), including the `{ok, data|error}` envelope.
//! One test per file: `v2_init` sets a process-wide core.
mod common;

use common::core_harness::{workspace_root, SAMPLE_TROJAN, SAMPLE_VLESS};
use common::e2e::{free_port, retry, socks5_get, start_http_target, wait_port, SsServer, TARGET_BODY};
use serde_json::{json, Value};
use std::ffi::{CStr, CString};
use std::time::Duration;
use v2core::{v2_call, v2_free, v2_init};

fn rpc(method: &str, args: Value) -> Value {
    let m = CString::new(method).unwrap();
    let a = CString::new(args.to_string()).unwrap();
    let ptr = v2_call(m.as_ptr(), a.as_ptr());
    let text = unsafe { CStr::from_ptr(ptr) }.to_string_lossy().to_string();
    v2_free(ptr);
    serde_json::from_str(&text).expect("envelope is JSON")
}

fn ok(method: &str, args: Value) -> Value {
    let out = rpc(method, args);
    assert_eq!(out["ok"].as_bool(), Some(true), "{method}: {out}");
    out["data"].clone()
}

#[test]
fn e2e_user_journey_over_ffi() {
    let root = workspace_root();
    let dir = std::env::temp_dir().join(format!("v2open-ffi-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("rulesets")).unwrap();
    let singbox = root.join("binaries/macos/sing-box");

    // Before init every call answers "not ready" instead of crashing.
    let early = rpc("state", json!({}));
    assert_eq!(early["ok"].as_bool(), Some(false));
    assert_eq!(early["error"].as_str(), Some("not ready"));

    let c = |p: &std::path::Path| CString::new(p.display().to_string()).unwrap();
    assert_eq!(v2_init(c(&dir).as_ptr(), c(&singbox).as_ptr(), c(&dir.join("rulesets")).as_ptr()), 0);

    // First launch: empty library with a Local group and defaults.
    let st = ok("state", json!({}));
    assert_eq!(st["groups"].as_array().unwrap().len(), 1);
    assert_eq!(st["runtime"]["connected"].as_bool(), Some(false));

    // Errors come back in the envelope, never as a crash.
    let bad = rpc("no_such_method", json!({}));
    assert_eq!(bad["ok"].as_bool(), Some(false));
    assert!(bad["error"].as_str().unwrap().starts_with("unknown"));
    let bad_args = {
        let m = CString::new("state").unwrap();
        let a = CString::new("{not json").unwrap();
        let ptr = v2_call(m.as_ptr(), a.as_ptr());
        let t = unsafe { CStr::from_ptr(ptr) }.to_string_lossy().to_string();
        v2_free(ptr);
        t
    };
    assert!(bad_args.contains("\"ok\":true"), "malformed args fall back to {{}}");

    // Import from clipboard text, rename the group, select, edit settings, back up.
    let st = ok("import", json!({"text": format!("{SAMPLE_VLESS}\n{SAMPLE_TROJAN}")}));
    let gid = st["groups"][0]["id"].as_str().unwrap().to_string();
    let first = st["groups"][0]["profiles"][0]["id"].as_str().unwrap().to_string();
    ok("rename_group", json!({"id": gid, "name": "Journey"}));
    ok("select", json!({"id": first}));
    ok("set", json!({"key": "language", "value": "en"}));
    ok("preset", json!({"name": "iran"}));
    let st = ok("backup", json!({}));
    let backup_id = st["backups"][0]["id"].as_str().unwrap().to_string();

    // Break things, then restore the backup.
    ok("erase", json!({}));
    let st = ok("restore", json!({"id": backup_id}));
    assert_eq!(st["groups"][0]["name"].as_str(), Some("Journey"));
    assert_eq!(st["groups"][0]["profiles"].as_array().unwrap().len(), 2);
    assert_eq!(st["settings"]["selected_id"].as_str(), Some(first.as_str()));

    // Speed endpoints are served outside the core lock.
    let progress = rpc("speed_progress", json!({}));
    assert_eq!(progress["ok"].as_bool(), Some(true));

    // Connect for real over loopback when the engine is bundled.
    if singbox.is_file() {
        let server = SsServer::start(&dir);
        let target = start_http_target();
        let socks = free_port();
        for (k, v) in [
            ("mode", json!("proxy")),
            ("apply_system_proxy", json!(false)),
            ("socks_port", json!(socks)),
            ("http_port", json!(free_port())),
            ("clash_port", json!(free_port())),
            ("bypass_lan", json!(false)),
        ] {
            ok("set", json!({"key": k, "value": v}));
        }
        let st = ok("import", json!({"text": server.link("FFI-Local")}));
        let local = st["groups"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|g| g["profiles"].as_array().cloned().unwrap_or_default())
            .find(|p| p["remark"].as_str() == Some("FFI-Local"))
            .unwrap();
        let st = ok("connect", json!({"id": local["id"]}));
        assert_eq!(st["runtime"]["phase"].as_str(), Some("connected"));
        assert!(wait_port(socks, Duration::from_secs(10)));
        let body = retry(|| socks5_get(socks, "127.0.0.1", target)).expect("traffic over ffi-connected core");
        assert!(body.contains(TARGET_BODY));
        let st = ok("disconnect", json!({}));
        assert_eq!(st["runtime"]["phase"].as_str(), Some("idle"));
    }

    let _ = std::fs::remove_dir_all(&dir);
}
