//! Refreshing a subscription (which the apps do at every launch) keeps what the user set: the
//! group's custom name, the selected config and the configs' ids and results.

mod common;

use common::core_harness::{cleanup, open_core};
use common::http_mock::{serve_seq, wait, MockHeaders};
use serde_json::{json, Value};

const UUID_A: &str = "11111111-2222-3333-4444-555555555555";
const UUID_B: &str = "66666666-7777-8888-9999-000000000000";

fn vless(uuid: &str, host: &str, name: &str) -> String {
    format!("vless://{uuid}@{host}:443?encryption=none&security=tls&sni={host}&type=tcp#{name}")
}

fn remote(state: &Value) -> Value {
    state["groups"].as_array().unwrap().iter().find(|g| g["kind"] == "remote").cloned().expect("remote group")
}

fn ids(group: &Value) -> Vec<(String, String)> {
    group["profiles"].as_array().unwrap().iter().map(|p| (p["remark"].as_str().unwrap().to_string(), p["id"].as_str().unwrap().to_string())).collect()
}

fn titled() -> MockHeaders {
    MockHeaders::default().push("Profile-Title", "Panel title")
}

#[test]
fn refresh_keeps_custom_name_selection_and_ids() {
    let first = format!("{}\n{}\n", vless(UUID_A, "a.example.com", "Alpha"), vless(UUID_A, "b.example.com", "Beta"));
    // Beta's UUID rotated; Gamma is new.
    let second = format!(
        "{}\n{}\n{}\n",
        vless(UUID_A, "a.example.com", "Alpha"),
        vless(UUID_B, "b.example.com", "Beta"),
        vless(UUID_A, "c.example.com", "Gamma")
    );
    let (url, handle) = serve_seq(vec![(first, titled()), (second, titled())]);
    let (mut core, dir) = open_core();
    let state = core.call("subscribe", &json!({"name": "Fallback", "url": url})).expect("subscribe");
    let group = remote(&state);
    assert_eq!(group["name"], "Panel title");
    let before = ids(&group);
    let beta = before.iter().find(|(r, _)| r == "Beta").unwrap().1.clone();
    core.call("select", &json!({"id": beta})).expect("select");
    let gid = group["id"].as_str().unwrap().to_string();
    core.call("rename_group", &json!({"id": gid, "name": "My servers"})).expect("rename");

    let state = core.call("update_group", &json!({"id": gid})).expect("refresh");
    wait(handle);
    let group = remote(&state);
    assert_eq!(group["name"], "My servers", "the server's title must not replace a name the user chose");
    let after = ids(&group);
    assert_eq!(after.len(), 3);
    assert_eq!(after[0], before[0], "unchanged config keeps its id");
    assert_eq!(after[1].1, beta, "a config whose UUID rotated keeps its id (same server and name)");
    assert_eq!(state["settings"]["selected_id"], json!(beta), "the selection survives the refresh");
    cleanup(&dir);
}

#[test]
fn refresh_selects_another_config_of_the_group_when_the_selected_one_is_gone() {
    let first = format!("{}\n{}\n", vless(UUID_A, "a.example.com", "Alpha"), vless(UUID_A, "b.example.com", "Beta"));
    let second = format!("{}\n", vless(UUID_A, "a.example.com", "Alpha"));
    let (url, handle) = serve_seq(vec![(first, MockHeaders::default()), (second, MockHeaders::default())]);
    let (mut core, dir) = open_core();
    let state = core.call("subscribe", &json!({"name": "Sub", "url": url})).expect("subscribe");
    let group = remote(&state);
    let (alpha, beta) = (ids(&group)[0].1.clone(), ids(&group)[1].1.clone());
    core.call("select", &json!({"id": beta})).expect("select");
    let state = core.call("update_group", &json!({"id": group["id"]})).expect("refresh");
    wait(handle);
    assert_eq!(state["settings"]["selected_id"], json!(alpha), "not left with nothing selected");
    cleanup(&dir);
}

#[test]
fn a_refresh_without_rename_still_takes_the_panel_title() {
    let body = format!("{}\n", vless(UUID_A, "a.example.com", "Alpha"));
    let (url, handle) = serve_seq(vec![
        (body.clone(), MockHeaders::default().push("Profile-Title", "Old")),
        (body, MockHeaders::default().push("Profile-Title", "New")),
    ]);
    let (mut core, dir) = open_core();
    let state = core.call("subscribe", &json!({"name": "Sub", "url": url})).expect("subscribe");
    let gid = remote(&state)["id"].clone();
    let state = core.call("update_group", &json!({"id": gid})).expect("refresh");
    wait(handle);
    assert_eq!(remote(&state)["name"], "New");
    cleanup(&dir);
}
