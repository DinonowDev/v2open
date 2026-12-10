//! OpenVPN profiles: their own group on import, and `.ovpn` export.
mod common;

use common::core_harness::{cleanup, local_group_id, open_core, state, SAMPLE_VLESS};
use serde_json::{json, Value};
use v2core::Core;

const OVPN: &str = "client\ndev tun\nproto udp\nremote vpn.example.com 1194\nremote-cert-tls server\nauth-user-pass\n<ca>\n-----BEGIN CERTIFICATE-----\nAAA\n-----END CERTIFICATE-----\n</ca>\n<auth-user-pass>\nalice\ns3cret\n</auth-user-pass>\n";

fn group_of_kind(st: &Value, kind: &str) -> Option<Value> {
    st["groups"].as_array().unwrap().iter().find(|g| g["kind"] == kind).cloned()
}

fn first_profile_id(group: &Value) -> String {
    group["profiles"][0]["id"].as_str().unwrap().to_string()
}

#[test]
fn ovpn_import_goes_to_openvpn_group() {
    let (mut core, dir) = open_core();
    core.call("import", &json!({"text": SAMPLE_VLESS})).unwrap();
    core.call("import", &json!({"text": OVPN, "file_name": "office.ovpn"})).unwrap();
    let st = state(&mut core);
    let local = group_of_kind(&st, "local").unwrap();
    assert_eq!(local["profiles"].as_array().unwrap().len(), 1, "only the vless link stays in Local");
    let ovpn = group_of_kind(&st, "openvpn").expect("OpenVPN group");
    assert_eq!(ovpn["name"], "OpenVPN");
    assert_eq!(ovpn["profiles"][0]["protocol"], "openvpn");
    let share = core.call("group_share", &json!({"id": ovpn["id"]})).unwrap();
    assert_eq!(share["files"][0]["name"], "office.ovpn");

    // A second OpenVPN import reuses the same group.
    core.call("import", &json!({"text": OVPN.replace("vpn.example.com", "vpn2.example.com")})).unwrap();
    let st = state(&mut core);
    assert_eq!(st["groups"].as_array().unwrap().iter().filter(|g| g["kind"] == "openvpn").count(), 1);
    assert_eq!(group_of_kind(&st, "openvpn").unwrap()["profiles"].as_array().unwrap().len(), 2);
    cleanup(&dir);
}

#[test]
fn explicit_group_keeps_openvpn_and_reopen_moves_it_out_of_local() {
    let (mut core, dir) = open_core();
    let local = local_group_id(&state(&mut core));
    core.call("import", &json!({"text": OVPN, "group_id": local})).unwrap();
    let st = state(&mut core);
    assert!(group_of_kind(&st, "openvpn").is_none(), "an explicit group wins");
    drop(core);

    let root = common::core_harness::workspace_root();
    let rules = dir.join("rulesets");
    let mut core = Core::open(dir.clone(), root.join("binaries/macos/sing-box"), rules);
    let st = state(&mut core);
    assert!(group_of_kind(&st, "local").unwrap()["profiles"].as_array().unwrap().is_empty());
    assert_eq!(group_of_kind(&st, "openvpn").unwrap()["profiles"].as_array().unwrap().len(), 1);
    cleanup(&dir);
}

#[test]
fn export_ovpn_writes_a_reusable_file() {
    let (mut core, dir) = open_core();
    core.call("import", &json!({"text": format!("# V2Open-Name: Office\n{OVPN}")})).unwrap();
    let pid = first_profile_id(&group_of_kind(&state(&mut core), "openvpn").unwrap());

    let out = core.call("export_ovpn", &json!({"id": pid})).unwrap();
    assert_eq!(out["file_name"], "Office.ovpn");
    let text = out["text"].as_str().unwrap();
    assert!(text.contains("remote vpn.example.com 1194"));
    assert!(text.contains("<auth-user-pass>\nalice\ns3cret\n</auth-user-pass>"));

    let path = dir.join("Office.ovpn");
    core.call("export_ovpn", &json!({"id": pid, "path": path.to_str().unwrap()})).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    assert_eq!(written, text);

    // The file imports back as the same profile (deduplicated by link).
    core.call("import", &json!({"text": written})).unwrap();
    assert_eq!(group_of_kind(&state(&mut core), "openvpn").unwrap()["profiles"].as_array().unwrap().len(), 1);
    cleanup(&dir);
}

#[test]
fn export_ovpn_errors() {
    let (mut core, dir) = open_core();
    core.call("import", &json!({"text": SAMPLE_VLESS})).unwrap();
    let vless = first_profile_id(&group_of_kind(&state(&mut core), "local").unwrap());
    assert!(core.call("export_ovpn", &json!({"id": vless})).unwrap_err().contains("not an OpenVPN profile"));
    assert!(core.call("export_ovpn", &json!({"id": "nope"})).unwrap_err().contains("profile not found"));

    core.call("import", &json!({"text": OVPN})).unwrap();
    let group = group_of_kind(&state(&mut core), "openvpn").unwrap();
    let gid = group["id"].as_str().unwrap().to_string();
    core.call("lock_group", &json!({"id": gid, "password": "s3cret"})).unwrap();
    assert!(core.call("export_ovpn", &json!({"id": first_profile_id(&group)})).unwrap_err().contains("group is locked"));
    cleanup(&dir);
}
