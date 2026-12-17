//! End-to-end: the tunnel's sing-box dies by itself → `tick` reconnects it (macOS asks for no
//! password: the root helper or, here in proxy mode, nothing at all). With `auto_reconnect` off the
//! drop is reported as "the tunnel stopped unexpectedly". Loopback only; skips without sing-box.
mod common;

use common::core_harness::{cleanup, import_links, open_core, singbox_available, state};
use common::e2e::{free_port, retry, serial, socks5_get, start_http_target, wait_port, SsServer, TARGET_BODY};
use serde_json::json;
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use v2core::Core;

fn configure(core: &mut Core) -> u16 {
    let socks = free_port();
    for (key, value) in [
        ("mode", json!("proxy")),
        ("apply_system_proxy", json!(false)),
        ("socks_port", json!(socks)),
        ("http_port", json!(free_port())),
        ("clash_port", json!(free_port())),
        ("bypass_lan", json!(false)),
        ("remote_dns", json!("223.5.5.5")),
    ] {
        core.call("set", &json!({"key": key, "value": value})).unwrap();
    }
    socks
}

/// The pid of the sing-box running this test core's config (its own temp folder).
fn singbox_pid(dir: &Path) -> Option<u64> {
    let out = Command::new("pgrep").args(["-f", &format!("{}/config.json", dir.display())]).output().ok()?;
    String::from_utf8_lossy(&out.stdout).lines().next()?.trim().parse().ok()
}

/// Connects, waits past the 3 s start grace and kills sing-box as a crash would.
fn connect_then_crash(core: &mut Core, dir: &Path, id: &str) -> u64 {
    core.call("connect", &json!({"id": id})).expect("connect");
    std::thread::sleep(Duration::from_millis(4200));
    let pid = singbox_pid(dir).expect("sing-box runs");
    assert!(Command::new("kill").args(["-9", &pid.to_string()]).status().unwrap().success());
    std::thread::sleep(Duration::from_millis(300));
    pid
}

#[test]
fn e2e_a_crashed_tunnel_reconnects_by_itself() {
    if !singbox_available() {
        eprintln!("skip: no bundled sing-box");
        return;
    }
    let _serial = serial();
    let (mut core, dir) = open_core();
    let server = SsServer::start(&dir);
    let target = start_http_target();
    let socks = configure(&mut core);
    let ids = import_links(&mut core, &[&server.link("Crashy")]);
    let old = connect_then_crash(&mut core, &dir, &ids[0]);

    core.call("tick", &json!({})).unwrap();
    let st = state(&mut core);
    assert_eq!(st["runtime"]["connected"].as_bool(), Some(true), "reconnected: {}", st["runtime"]);
    let new = singbox_pid(&dir).expect("a sing-box runs again");
    assert_ne!(new, old, "a new sing-box");
    assert_eq!(st["runtime"]["error"].as_str(), Some(""));
    assert!(wait_port(socks, Duration::from_secs(10)));
    let body = retry(|| socks5_get(socks, "127.0.0.1", target)).expect("traffic after the reconnect");
    assert!(body.contains(TARGET_BODY));

    core.call("disconnect", &json!({})).unwrap();
    cleanup(&dir);
}

#[test]
fn e2e_without_auto_reconnect_a_crash_is_reported() {
    if !singbox_available() {
        eprintln!("skip: no bundled sing-box");
        return;
    }
    let _serial = serial();
    let (mut core, dir) = open_core();
    let server = SsServer::start(&dir);
    configure(&mut core);
    core.call("set", &json!({"key": "auto_reconnect", "value": false})).unwrap();
    let ids = import_links(&mut core, &[&server.link("Crashy")]);
    connect_then_crash(&mut core, &dir, &ids[0]);

    core.call("tick", &json!({})).unwrap();
    let runtime = state(&mut core)["runtime"].clone();
    assert_eq!(runtime["connected"].as_bool(), Some(false));
    assert_eq!(runtime["phase"].as_str(), Some("error"));
    assert!(runtime["error"].as_str().unwrap().starts_with("the tunnel stopped unexpectedly"), "{runtime}");
    cleanup(&dir);
}
