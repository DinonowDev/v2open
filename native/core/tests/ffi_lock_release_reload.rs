//! `reload_routing` runs `sing-box check` and then waits for the running core to reload (up to
//! 3 s in TUN mode); none of that may hold the core lock. A wrapper around the bundled sing-box
//! makes `check` slow once connected, while `state` is called through the same C ABI.
//! One test per file: `v2_init` sets a process-wide core.
mod common;

use common::core_harness::{singbox_available, workspace_root};
use common::e2e::{b64, free_port, wait_port};
use serde_json::{json, Value};
use std::ffi::{CStr, CString};
use std::thread;
use std::time::{Duration, Instant};
use v2core::{v2_call, v2_free, v2_init};

fn rpc(method: &str, args: Value) -> Value {
    let m = CString::new(method).unwrap();
    let a = CString::new(args.to_string()).unwrap();
    let ptr = v2_call(m.as_ptr(), a.as_ptr());
    let text = unsafe { CStr::from_ptr(ptr) }.to_string_lossy().to_string();
    v2_free(ptr);
    serde_json::from_str(&text).expect("envelope is JSON")
}

#[test]
fn slow_reload_routing_does_not_block_state() {
    if !singbox_available() {
        eprintln!("skip: no bundled sing-box");
        return;
    }
    let root = workspace_root();
    let dir = std::env::temp_dir().join(format!("v2open-lock-reload-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("rulesets")).unwrap();
    let real = root.join("binaries/macos/sing-box").canonicalize().unwrap();
    let slow = dir.join("slow-check");
    let wrapper = dir.join("sing-box");
    std::fs::write(
        &wrapper,
        format!("#!/bin/bash\nif [ \"$1\" = check ] && [ -f {slow:?} ]; then sleep 2.5; fi\nexec {real:?} \"$@\"\n"),
    )
    .unwrap();
    std::process::Command::new("chmod").arg("+x").arg(&wrapper).status().unwrap();
    // Xray-fronted protocols look for xray next to sing-box.
    let xray = root.join("binaries/macos/xray");
    if xray.exists() {
        std::os::unix::fs::symlink(xray.canonicalize().unwrap(), dir.join("xray")).unwrap();
    }
    let c = |p: &std::path::Path| CString::new(p.display().to_string()).unwrap();
    assert_eq!(v2_init(c(&dir).as_ptr(), c(&wrapper).as_ptr(), c(&dir.join("rulesets")).as_ptr()), 0);

    let socks = free_port();
    for (key, value) in [
        ("mode", json!("proxy")),
        ("apply_system_proxy", json!(false)),
        ("socks_port", json!(socks)),
        ("http_port", json!(free_port())),
        ("clash_port", json!(free_port())),
    ] {
        assert_eq!(rpc("set", json!({"key": key, "value": value}))["ok"].as_bool(), Some(true));
    }
    let link = format!("ss://{}@127.0.0.1:{}#Lock", b64("aes-128-gcm:e2e-password"), free_port());
    let imported = rpc("import", json!({"text": link}));
    assert_eq!(imported["ok"].as_bool(), Some(true), "{imported}");
    let id = imported["data"]["groups"].as_array().unwrap().iter()
        .flat_map(|g| g["profiles"].as_array().cloned().unwrap_or_default())
        .find_map(|p| p["id"].as_str().map(str::to_string))
        .expect("imported profile");
    let connected = rpc("connect", json!({"id": id}));
    assert_eq!(connected["ok"].as_bool(), Some(true), "{connected}");
    assert!(wait_port(socks, Duration::from_secs(10)));

    std::fs::write(&slow, b"1").unwrap();
    rpc("set", json!({"key": "per_app_mode", "value": "exclude"}));
    rpc("set", json!({"key": "per_app_text", "value": "Google Chrome"}));
    let started = Instant::now();
    let reloader = thread::spawn(|| rpc("reload_routing", json!({})));
    thread::sleep(Duration::from_millis(300));

    let probe = Instant::now();
    let state = rpc("state", json!({}));
    assert_eq!(state["ok"].as_bool(), Some(true));
    assert!(probe.elapsed() < Duration::from_millis(1000), "state waited {:?} behind reload_routing", probe.elapsed());

    let reloaded = reloader.join().unwrap();
    assert_eq!(reloaded["ok"].as_bool(), Some(true), "{reloaded}");
    assert!(started.elapsed() >= Duration::from_millis(2400), "the reload really ran the slow check");
    rpc("disconnect", json!({}));
    let _ = std::fs::remove_dir_all(&dir);
}
