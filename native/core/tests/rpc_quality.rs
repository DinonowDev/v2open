//! `quality` / `quality_reset` and `profile.reliability`: the per-server history that pings,
//! connects and drops build up (app/quality.rs). Loopback only: pings go to a local listener
//! (answers) and to a closed local port (fails).
mod common;

use common::core_harness::{cleanup, import_links, open_core, state, SAMPLE_VLESS};
use serde_json::{json, Value};
use std::net::TcpListener;
use v2core::Core;

fn link(port: u16, name: &str) -> String {
    format!("vless://b1a2c3d4-1111-2222-3333-444455556666@127.0.0.1:{port}?encryption=none&security=none&type=tcp#{name}")
}

fn closed_port() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.local_addr().unwrap().port()
}

fn profile(core: &mut Core, id: &str) -> Value {
    let st = state(core);
    st["groups"].as_array().unwrap().iter().flat_map(|g| g["profiles"].as_array().cloned().unwrap_or_default()).find(|p| p["id"].as_str() == Some(id)).unwrap()
}

#[test]
fn pings_build_a_reliability_that_state_and_quality_report() {
    let (mut core, dir) = open_core();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let up = listener.local_addr().unwrap().port();
    let down = closed_port();
    let ids = import_links(&mut core, &[&link(up, "Up"), &link(down, "Down")]);

    // Too few samples: no reliability yet.
    core.call("ping", &json!({"id": ids[0]})).unwrap();
    assert_eq!(profile(&mut core, &ids[0])["reliability"], Value::Null);

    for _ in 0..3 {
        core.call("ping", &json!({"id": ids[0]})).unwrap();
        core.call("ping", &json!({"id": ids[1]})).unwrap();
    }
    assert_eq!(profile(&mut core, &ids[0])["reliability"], json!(100));
    assert_eq!(profile(&mut core, &ids[1])["reliability"], json!(0));

    let info = core.call("quality", &json!({"id": ids[0]})).unwrap();
    assert_eq!(info["ok"], json!(4), "{info}");
    assert_eq!(info["fail"], json!(0));
    assert_eq!(info["server"], json!(format!("vless|127.0.0.1|{up}")));
    assert!(info["last_ok"].as_u64().unwrap() > 0);
    let bad = core.call("quality", &json!({"id": ids[1]})).unwrap();
    assert_eq!(bad["fail"], json!(3), "{bad}");

    // Kept in quality.json across a restart (written with the library).
    core.call("select", &json!({"id": ids[0]})).unwrap();
    assert!(dir.join("quality.json").is_file());
    let text = std::fs::read_to_string(dir.join("quality.json")).unwrap();
    assert!(text.contains(&format!("vless|127.0.0.1|{up}")), "{text}");

    core.call("quality_reset", &json!({})).unwrap();
    assert_eq!(profile(&mut core, &ids[0])["reliability"], Value::Null);
    drop(listener);
    cleanup(&dir);
}

#[test]
fn connects_and_drops_count_for_the_running_config() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    core.call("select", &json!({"id": ids[0]})).unwrap();
    core.call("mark_connected", &json!({"id": ids[0]})).unwrap();
    core.call("tunnel_dropped", &json!({})).unwrap();
    core.call("mark_connected", &json!({"id": ids[0]})).unwrap();
    let info = core.call("quality", &json!({"id": ids[0]})).unwrap();
    assert_eq!(info["connects"], json!(2), "{info}");
    assert_eq!(info["drops"], json!(1));
    assert_eq!(info["server"], json!("vless|example.com|443"));
    cleanup(&dir);
}

#[test]
fn quality_of_an_unknown_config_errors() {
    let (mut core, dir) = open_core();
    assert_eq!(core.call("quality", &json!({"id": "nope"})).unwrap_err(), "profile not found");
    assert_eq!(state(&mut core)["settings"]["smart_use_history"], json!(true));
    cleanup(&dir);
}
