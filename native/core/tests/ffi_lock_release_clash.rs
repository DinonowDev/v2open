//! The Clash page polls `clash_status` and runs `clash_delay` (up to 4 s); both talk to the
//! running core's Clash API and must not hold the core lock meanwhile. A slow local server
//! stands in for the Clash API while `state` is called through the same C ABI.
//! One test per file: `v2_init` sets a process-wide core.
mod common;

use common::core_harness::workspace_root;
use serde_json::{json, Value};
use std::ffi::{CStr, CString};
use std::io::{Read, Write};
use std::net::TcpListener;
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

/// A fake Clash API that answers every request after `delay` with `{"delay": 42}`.
fn slow_clash_api(delay: Duration) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            thread::spawn(move || {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                thread::sleep(delay);
                let body = "{\"delay\":42}";
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            });
        }
    });
    port
}

#[test]
fn slow_clash_delay_does_not_block_state() {
    let root = workspace_root();
    let dir = std::env::temp_dir().join(format!("v2open-lock-clash-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("rulesets")).unwrap();
    let c = |p: &std::path::Path| CString::new(p.display().to_string()).unwrap();
    let singbox = root.join("binaries/macos/sing-box");
    assert_eq!(v2_init(c(&dir).as_ptr(), c(&singbox).as_ptr(), c(&dir.join("rulesets")).as_ptr()), 0);

    let port = slow_clash_api(Duration::from_millis(2000));
    assert_eq!(rpc("set", json!({"key": "clash_port", "value": port}))["ok"].as_bool(), Some(true));

    let started = Instant::now();
    let delay = thread::spawn(|| rpc("clash_delay", json!({"name": "proxy"})));
    thread::sleep(Duration::from_millis(300));
    let probe = Instant::now();
    assert_eq!(rpc("state", json!({}))["ok"].as_bool(), Some(true));
    let waited = probe.elapsed();
    assert!(waited < Duration::from_millis(1000), "state waited {waited:?} behind clash_delay");

    let reply = delay.join().unwrap();
    assert_eq!(reply["ok"].as_bool(), Some(true), "{reply}");
    assert_eq!(reply["data"]["delay"], 42);
    assert!(started.elapsed() >= Duration::from_millis(1900), "clash_delay really waited on the slow API");
    // Not connected: the status answers at once without calling the API.
    let status = rpc("clash_status", json!({}));
    assert_eq!(status["data"]["connected"], false);
    assert_eq!(status["data"]["port"], port);
    assert_eq!(rpc("clash_delay", json!({}))["error"], "missing proxy name");
    let _ = std::fs::remove_dir_all(&dir);
}
