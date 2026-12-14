mod common;

use common::core_harness::{cleanup, import_links, open_core, state};
use serde_json::json;
use std::net::TcpListener;

fn vless(name: &str, port: u16) -> String {
    format!("vless://11111111-2222-3333-4444-555555555555@127.0.0.1:{port}?type=tcp&security=none#{name}")
}

/// `pick_best` measures off the core lock now (Android runs it on every connect with
/// "Auto connect to best server"); it must still pick the reachable config and select it.
#[test]
fn pick_best_selects_the_reachable_config() {
    let (mut core, dir) = open_core();
    let open = TcpListener::bind("127.0.0.1:0").unwrap();
    let open_port = open.local_addr().unwrap().port();
    let closed_port = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let ids = import_links(&mut core, &[&vless("Down", closed_port), &vless("Up", open_port)]);
    let reply = core.call("pick_best", &json!({})).expect("pick_best");
    let up = ids.iter().find(|id| {
        state(&mut core)["groups"].as_array().unwrap().iter().flat_map(|g| g["profiles"].as_array().unwrap().clone()).any(|p| p["id"] == json!(id) && p["remark"] == "Up")
    }).unwrap().clone();
    assert_eq!(reply["id"].as_str(), Some(up.as_str()));
    assert_eq!(state(&mut core)["settings"]["selected_id"].as_str(), Some(up.as_str()));
    drop(open);
    cleanup(&dir);
}

#[test]
fn pick_best_without_configs_keeps_its_error() {
    let (mut core, dir) = open_core();
    assert_eq!(core.call("pick_best", &json!({})).unwrap_err(), "no profile");
    cleanup(&dir);
}

#[test]
fn set_many_writes_every_value_once() {
    let (mut core, dir) = open_core();
    let st = core.call("set_many", &json!({"values": {"theme": "light", "glassy": true, "fab_fixed": true}})).expect("set_many");
    assert_eq!(st["settings"]["theme"], "light");
    assert_eq!(st["settings"]["glassy"], true);
    assert_eq!(st["settings"]["fab_fixed"], true);
    // Saved: a fresh core over the same folder reads them back.
    let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("library.json")).unwrap()).unwrap();
    assert_eq!(saved["settings"]["theme"], "light");
    assert_eq!(core.call("set_many", &json!({})).unwrap_err(), "missing values");
    cleanup(&dir);
}
