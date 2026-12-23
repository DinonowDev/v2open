mod common;

use common::core_harness::{cleanup, open_core};
use serde_json::json;
use std::net::TcpListener;

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

/// After a crash in proxy mode the system proxy points at a dead local port: `recover` restores
/// it from the backup (an empty backup here, so no real `networksetup` change).
#[test]
fn recover_restores_a_proxy_left_pointing_at_a_dead_port() {
    let (mut core, dir) = open_core();
    core.call("set_many", &json!({"values": {"socks_port": free_port(), "http_port": free_port()}})).unwrap();
    let backup = dir.join("proxy-backup.json");
    std::fs::write(&backup, "{}").unwrap();
    let reply = core.call("recover", &json!({})).unwrap();
    if cfg!(target_os = "macos") {
        assert_eq!(reply["proxy"], true);
        assert!(!backup.exists());
    }
    cleanup(&dir);
}

/// While something (the background agent's session) still serves the proxy port, or the
/// kill switch's owner is alive, nothing is touched.
#[test]
fn recover_leaves_a_live_session_alone() {
    let (mut core, dir) = open_core();
    let live = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = live.local_addr().unwrap().port();
    core.call("set_many", &json!({"values": {"socks_port": port, "http_port": free_port()}})).unwrap();
    let backup = dir.join("proxy-backup.json");
    std::fs::write(&backup, "{}").unwrap();
    let marker = dir.join("kill-switch.on");
    std::fs::write(&marker, std::process::id().to_string()).unwrap();
    let reply = core.call("recover", &json!({})).unwrap();
    assert_eq!(reply, json!({"proxy": false, "kill_switch": false}));
    assert!(backup.exists() && marker.exists());
    drop(live);
    cleanup(&dir);
}

/// The crashed connection had moved off its configured ports because another program holds them:
/// that program's listener must not pass for V2Open's, or the dead proxy would stay set.
#[test]
fn recover_checks_the_ports_the_proxy_really_used() {
    let (mut core, dir) = open_core();
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = other.local_addr().unwrap().port();
    core.call("set_many", &json!({"values": {"socks_port": port, "http_port": port}})).unwrap();
    std::fs::write(dir.join("proxy-backup.json"), "{}").unwrap();
    let used = dir.join("proxy-ports.json");
    std::fs::write(&used, json!([free_port(), free_port()]).to_string()).unwrap();
    let reply = core.call("recover", &json!({})).unwrap();
    assert_eq!(reply["proxy"], true);
    assert!(!used.exists());
    drop(other);
    cleanup(&dir);
}
