//! `find_fragment` handshakes outside the core lock: while it waits on a slow local TLS
//! server, `state` through the same C ABI answers at once.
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
fn slow_find_fragment_does_not_block_state() {
    let root = workspace_root();
    let dir = std::env::temp_dir().join(format!("v2open-lock-frag-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("rulesets")).unwrap();
    let c = |p: &std::path::Path| CString::new(p.display().to_string()).unwrap();
    let singbox = root.join("binaries/macos/sing-box");
    assert_eq!(v2_init(c(&dir).as_ptr(), c(&singbox).as_ptr(), c(&dir.join("rulesets")).as_ptr()), 0);

    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    thread::spawn(move || {
        for stream in server.incoming().flatten() {
            thread::spawn(move || {
                let mut stream = stream;
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                thread::sleep(Duration::from_millis(1500));
                let _ = stream.write_all(&[0x16, 0x03, 0x03, 0x00, 0x00]);
            });
        }
    });

    let started = Instant::now();
    let finder = thread::spawn(move || rpc("find_fragment", json!({"host": "127.0.0.1", "port": port, "sni": "example.com", "attempts": 1, "timeout_ms": 4000})));
    thread::sleep(Duration::from_millis(300));
    let probe = Instant::now();
    assert_eq!(rpc("state", json!({}))["ok"].as_bool(), Some(true));
    assert!(probe.elapsed() < Duration::from_millis(1000), "state waited {:?} behind find_fragment", probe.elapsed());

    let reply = finder.join().unwrap();
    assert_eq!(reply["ok"].as_bool(), Some(true), "{reply}");
    assert_eq!(reply["data"]["baseline"]["ok"], json!(1), "{reply}");
    assert!(started.elapsed() >= Duration::from_millis(1400), "the finder really waited on the slow server");
    let _ = std::fs::remove_dir_all(&dir);
}
