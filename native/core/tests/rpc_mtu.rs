//! `optimize_mtu`: binary search for the largest POST body a local target still answers,
//! stored as the tunnel MTU (payload + 120, 576..=1500). The MasterDNS bounds
//! (`min_upload_mtu` / `max_download_mtu`) do not limit it.
mod common;

use common::core_harness::{cleanup, import_links, open_core, SAMPLE_VLESS};
use common::mtu_server::mtu_server;
use serde_json::json;
use std::time::Duration;

#[test]
fn optimize_mtu_finds_the_largest_answered_payload() {
    let (mut core, dir) = open_core();
    let url = mtu_server(800, Duration::ZERO);
    core.call("set", &json!({"key": "speed_endpoint", "value": url})).unwrap();
    core.call("set", &json!({"key": "speed_timeout", "value": 2})).unwrap();
    let reply = core.call("optimize_mtu", &json!({})).unwrap();
    assert_eq!(reply["result"]["payload"].as_u64(), Some(800), "{reply}");
    assert_eq!(reply["result"]["mtu"].as_u64(), Some(920));
    assert_eq!(reply["state"]["settings"]["mtu"].as_u64(), Some(920));
    assert_eq!(reply["state"]["settings"]["mtu_last_result"].as_u64(), Some(920));
    cleanup(&dir);
}

#[test]
fn optimize_mtu_reaches_1500_with_the_default_masterdns_bounds() {
    let (mut core, dir) = open_core();
    let url = mtu_server(100_000, Duration::ZERO);
    core.call("set", &json!({"key": "speed_endpoint", "value": url})).unwrap();
    core.call("set", &json!({"key": "speed_timeout", "value": 2})).unwrap();
    let reply = core.call("optimize_mtu", &json!({})).unwrap();
    assert_eq!(reply["result"]["mtu"].as_u64(), Some(1500), "{reply}");
    cleanup(&dir);
}

/// On the phone the tunnel has no local HTTP inbound: the search after `mark_connected` must
/// probe directly (the app's own sockets already use the VPN), not through `http_port`.
#[test]
fn mobile_mark_connected_optimizes_mtu_without_the_local_proxy() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    let url = mtu_server(800, Duration::ZERO);
    for (key, value) in [
        ("speed_endpoint", json!(url)),
        ("speed_timeout", json!(2)),
        ("mtu_optimize_on_connect", json!(true)),
        ("http_port", json!(1)),
    ] {
        core.call("set", &json!({"key": key, "value": value})).unwrap();
    }
    core.call("mobile_config", &json!({"id": ids[0]})).unwrap();
    let state = core.call("mark_connected", &json!({"id": ids[0]})).unwrap();
    assert_eq!(state["runtime"]["connected"].as_bool(), Some(true), "{state}");
    assert_eq!(state["settings"]["mtu"].as_u64(), Some(920));
    core.call("disconnect", &json!({})).ok();
    cleanup(&dir);
}

#[test]
fn mark_connected_leaves_mtu_alone_when_on_connect_is_off() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    core.call("set", &json!({"key": "speed_endpoint", "value": "http://127.0.0.1:1/never"})).unwrap();
    core.call("mobile_config", &json!({"id": ids[0]})).unwrap();
    let state = core.call("mark_connected", &json!({"id": ids[0]})).unwrap();
    assert_eq!(state["settings"]["mtu"].as_u64(), Some(1500), "{state}");
    core.call("disconnect", &json!({})).ok();
    cleanup(&dir);
}

#[test]
fn optimize_mtu_ignores_the_masterdns_bounds() {
    let (mut core, dir) = open_core();
    let url = mtu_server(1300, Duration::ZERO);
    for (key, value) in [("speed_endpoint", json!(url)), ("speed_timeout", json!(2)), ("max_download_mtu", json!(200)), ("min_upload_mtu", json!(1400))] {
        core.call("set", &json!({"key": key, "value": value})).unwrap();
    }
    let reply = core.call("optimize_mtu", &json!({})).unwrap();
    assert_eq!(reply["result"]["payload"].as_u64(), Some(1300), "{reply}");
    assert_eq!(reply["result"]["mtu"].as_u64(), Some(1420));
    cleanup(&dir);
}

/// No answer at all (offline, endpoint down): a stable error, and the MTU stays as it was.
#[test]
fn optimize_mtu_without_any_answer_keeps_the_mtu() {
    let (mut core, dir) = open_core();
    let url = mtu_server(0, Duration::ZERO);
    core.call("set", &json!({"key": "speed_endpoint", "value": url})).unwrap();
    core.call("set", &json!({"key": "speed_timeout", "value": 2})).unwrap();
    core.call("set", &json!({"key": "mtu", "value": 1400})).unwrap();
    let err = core.call("optimize_mtu", &json!({})).unwrap_err();
    assert_eq!(err, "the MTU test endpoint did not answer");
    let state = core.call("state", &json!({})).unwrap();
    assert_eq!(state["settings"]["mtu"].as_u64(), Some(1400));
    assert_eq!(state["settings"]["mtu_last_result"].as_u64(), Some(0));
    cleanup(&dir);
}

#[test]
fn mark_connected_keeps_the_mtu_when_the_search_gets_no_answer() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    let url = mtu_server(0, Duration::ZERO);
    for (key, value) in [("speed_endpoint", json!(url)), ("speed_timeout", json!(2)), ("mtu_optimize_on_connect", json!(true))] {
        core.call("set", &json!({"key": key, "value": value})).unwrap();
    }
    core.call("mobile_config", &json!({"id": ids[0]})).unwrap();
    let state = core.call("mark_connected", &json!({"id": ids[0]})).unwrap();
    assert_eq!(state["runtime"]["connected"].as_bool(), Some(true), "{state}");
    assert_eq!(state["settings"]["mtu"].as_u64(), Some(1500));
    core.call("disconnect", &json!({})).ok();
    cleanup(&dir);
}
