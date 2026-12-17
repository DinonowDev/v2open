//! `scan_clean_ips` probes outside the core lock: while a scan waits on a slow local
//! `/cdn-cgi/trace`, `state` through the same C ABI answers at once.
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

#[test]
fn slow_scan_does_not_block_state() {
    let root = workspace_root();
    let dir = std::env::temp_dir().join(format!("v2open-lock-scan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("rulesets")).unwrap();
    let c = |p: &std::path::Path| CString::new(p.display().to_string()).unwrap();
    let singbox = root.join("binaries/macos/sing-box");
    assert_eq!(v2_init(c(&dir).as_ptr(), c(&singbox).as_ptr(), c(&dir.join("rulesets")).as_ptr()), 0);

    let edge = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = edge.local_addr().unwrap().port();
    let trace = TcpListener::bind("127.0.0.1:0").unwrap();
    let trace_port = trace.local_addr().unwrap().port();
    thread::spawn(move || {
        for stream in trace.incoming().flatten() {
            let mut stream = stream;
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            thread::sleep(Duration::from_millis(2000));
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\ncolo=TST\n");
        }
    });

    let started = Instant::now();
    let scanner = thread::spawn(move || rpc("scan_clean_ips", json!({"ranges": "127.0.0.1", "port": port, "trace_port": trace_port, "timeout_ms": 4000})));
    thread::sleep(Duration::from_millis(300));
    let probe = Instant::now();
    assert_eq!(rpc("state", json!({}))["ok"].as_bool(), Some(true));
    assert!(probe.elapsed() < Duration::from_millis(1000), "state waited {:?} behind the scan", probe.elapsed());

    let reply = scanner.join().unwrap();
    assert_eq!(reply["ok"].as_bool(), Some(true), "{reply}");
    assert_eq!(reply["data"]["results"][0]["colo"], json!("TST"), "{reply}");
    assert!(started.elapsed() >= Duration::from_millis(1900), "the scan really waited on the slow trace");
    drop(edge);
    let _ = std::fs::remove_dir_all(&dir);
}
