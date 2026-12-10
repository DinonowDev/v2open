//! A slow network RPC must not block other calls (the UI calls the core synchronously on
//! the main thread). `update_group` waits on a deliberately slow local server while `state`
//! is called through the same C ABI; `state` has to answer at once.
//! One test per file: `v2_init` sets a process-wide core.
mod common;

use common::core_harness::{workspace_root, SAMPLE_VLESS};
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

/// Answers the first request at once and every later one after `delay`.
fn slow_subscription_server(delay: Duration) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}/sub", listener.local_addr().unwrap().port());
    thread::spawn(move || {
        for (n, stream) in listener.incoming().enumerate() {
            let Ok(mut stream) = stream else { continue };
            thread::spawn(move || {
                let mut buf = [0u8; 8192];
                let _ = stream.read(&mut buf);
                if n > 0 {
                    thread::sleep(delay);
                }
                let body = format!("{SAMPLE_VLESS}\n");
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            });
        }
    });
    url
}

#[test]
fn slow_update_group_does_not_block_state() {
    let root = workspace_root();
    let dir = std::env::temp_dir().join(format!("v2open-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("rulesets")).unwrap();
    let c = |p: &std::path::Path| CString::new(p.display().to_string()).unwrap();
    let singbox = root.join("binaries/macos/sing-box");
    assert_eq!(v2_init(c(&dir).as_ptr(), c(&singbox).as_ptr(), c(&dir.join("rulesets")).as_ptr()), 0);

    let url = slow_subscription_server(Duration::from_millis(2500));
    let sub = rpc("subscribe", json!({"name": "Slow", "url": url}));
    assert_eq!(sub["ok"].as_bool(), Some(true), "{sub}");

    let started = Instant::now();
    let updater = thread::spawn(|| rpc("update_group", json!({})));
    thread::sleep(Duration::from_millis(300));

    let probe = Instant::now();
    let state = rpc("state", json!({}));
    let waited = probe.elapsed();
    assert_eq!(state["ok"].as_bool(), Some(true));
    assert!(waited < Duration::from_millis(1000), "state waited {waited:?} behind update_group");
    let write = Instant::now();
    assert_eq!(rpc("set", json!({"key": "ping_timeout", "value": 3}))["ok"].as_bool(), Some(true));
    assert!(write.elapsed() < Duration::from_millis(1000), "a write call was blocked too");

    let updated = updater.join().unwrap();
    assert_eq!(updated["ok"].as_bool(), Some(true), "{updated}");
    assert!(started.elapsed() >= Duration::from_millis(2400), "the update really waited on the slow server");
    let groups = updated["data"]["groups"].as_array().unwrap();
    assert!(groups.iter().any(|g| g["url"].as_str() == Some(url.as_str())));
    let _ = std::fs::remove_dir_all(&dir);
}
