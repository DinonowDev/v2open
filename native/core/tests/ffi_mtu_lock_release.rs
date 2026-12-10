//! The MTU search (several requests, each up to `speed_timeout`) runs without the core lock:
//! `state` answers at once while `optimize_mtu` waits on a slow local target.
//! One test per file: `v2_init` sets a process-wide core.
mod common;

use common::core_harness::workspace_root;
use common::mtu_server::mtu_server;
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
fn slow_optimize_mtu_does_not_block_state() {
    let root = workspace_root();
    let dir = std::env::temp_dir().join(format!("v2open-mtu-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("rulesets")).unwrap();
    let c = |p: &std::path::Path| CString::new(p.display().to_string()).unwrap();
    let singbox = root.join("binaries/macos/sing-box");
    assert_eq!(v2_init(c(&dir).as_ptr(), c(&singbox).as_ptr(), c(&dir.join("rulesets")).as_ptr()), 0);

    let url = mtu_server(800, Duration::from_millis(300));
    assert_eq!(rpc("set", json!({"key": "speed_endpoint", "value": url}))["ok"].as_bool(), Some(true));
    assert_eq!(rpc("set", json!({"key": "speed_timeout", "value": 3}))["ok"].as_bool(), Some(true));

    let started = Instant::now();
    let search = thread::spawn(|| rpc("optimize_mtu", json!({})));
    thread::sleep(Duration::from_millis(400));
    let probe = Instant::now();
    let state = rpc("state", json!({}));
    assert_eq!(state["ok"].as_bool(), Some(true));
    assert!(probe.elapsed() < Duration::from_millis(1000), "state waited {:?} behind optimize_mtu", probe.elapsed());

    let done = search.join().unwrap();
    assert_eq!(done["ok"].as_bool(), Some(true), "{done}");
    assert_eq!(done["data"]["result"]["mtu"].as_u64(), Some(920));
    assert!(started.elapsed() >= Duration::from_millis(1500), "the search really waited on the slow target");
    let _ = std::fs::remove_dir_all(&dir);
}
