//! Config type badges (`family` / `families`) and exporting the file a profile was imported from.
mod common;

use common::core_harness::{cleanup, local_group_id, open_core, state, SAMPLE_TROJAN, SAMPLE_VLESS};
use serde_json::{json, Value};

const OVPN: &str = "client\ndev tun\nproto udp\nremote vpn.example.com 1194\n<ca>\n-----BEGIN CERTIFICATE-----\nAAA\n-----END CERTIFICATE-----\n</ca>\n";

fn group(st: &Value, kind: &str) -> Value {
    st["groups"].as_array().unwrap().iter().find(|g| g["kind"] == kind).cloned().expect(kind)
}

#[test]
fn state_reports_families_per_profile_and_group() {
    let (mut core, dir) = open_core();
    core.call("import", &json!({"text": format!("{SAMPLE_VLESS}\n{SAMPLE_TROJAN}")})).unwrap();
    core.call("import", &json!({"text": OVPN})).unwrap();
    let st = state(&mut core);
    let local = group(&st, "local");
    assert_eq!(local["families"], json!(["v2ray"]));
    assert_eq!(local["profiles"][0]["family"], "v2ray");
    let ovpn = group(&st, "openvpn");
    assert_eq!(ovpn["families"], json!(["openvpn"]));
    assert_eq!(ovpn["profiles"][0]["family"], "openvpn");
    cleanup(&dir);
}

#[test]
fn file_import_marks_only_new_profiles_and_saves_the_file() {
    let (mut core, dir) = open_core();
    core.call("import", &json!({"text": SAMPLE_VLESS})).unwrap();
    let text = format!("{SAMPLE_VLESS}\n{SAMPLE_TROJAN}\n");
    core.call("import", &json!({"text": text, "file_name": "mine.txt"})).unwrap();
    let st = state(&mut core);
    let profiles = group(&st, "local")["profiles"].as_array().unwrap().clone();
    assert_eq!(profiles.len(), 2);
    assert!(profiles[0].get("source_file").is_none(), "the earlier link was not added by this file");
    assert_eq!(profiles[1]["source_file"], "mine.txt");

    let pid = profiles[1]["id"].as_str().unwrap();
    let out = dir.join("again.txt");
    let res = core.call("save_profile_file", &json!({"id": pid, "path": out.to_str().unwrap()})).unwrap();
    assert_eq!(res["name"], "mine.txt");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), text);

    // An OpenVPN file lands in its own group, and its profile still finds the file.
    core.call("import", &json!({"text": OVPN, "file_name": "office.ovpn"})).unwrap();
    let ovpn = group(&state(&mut core), "openvpn");
    assert_eq!(ovpn["profiles"][0]["source_file"], "office.ovpn");
    let out = dir.join("office.ovpn");
    core.call("save_profile_file", &json!({"id": ovpn["profiles"][0]["id"], "path": out.to_str().unwrap()})).unwrap();
    assert_eq!(std::fs::read_to_string(&out).unwrap(), OVPN);
    cleanup(&dir);
}

#[test]
fn save_profile_file_errors() {
    let (mut core, dir) = open_core();
    core.call("import", &json!({"text": SAMPLE_VLESS})).unwrap();
    let st = state(&mut core);
    let pid = group(&st, "local")["profiles"][0]["id"].as_str().unwrap().to_string();
    let out = dir.join("x.txt");
    let path = out.to_str().unwrap();
    assert!(core.call("save_profile_file", &json!({"id": pid})).unwrap_err().contains("path is required"));
    assert!(core.call("save_profile_file", &json!({"id": "nope", "path": path})).unwrap_err().contains("profile not found"));
    assert!(core.call("save_profile_file", &json!({"id": pid, "path": path})).unwrap_err().contains("file not found"));

    let gid = local_group_id(&st);
    core.call("lock_group", &json!({"id": gid, "password": "s3cret"})).unwrap();
    assert!(core.call("save_profile_file", &json!({"id": pid, "path": path})).unwrap_err().contains("group is locked"));
    cleanup(&dir);
}

#[test]
fn profile_source_file_survives_a_restart() {
    let (mut core, dir) = open_core();
    core.call("import", &json!({"text": SAMPLE_VLESS, "file_name": "kept.txt"})).unwrap();
    drop(core);
    // Reopen from disk: the "Export original file" item must still know the file after a restart.
    let stub = dir.join("sing-box-stub");
    let _ = std::fs::write(&stub, b"");
    let mut again = v2core::Core::open(dir.clone(), stub, dir.join("rulesets"));
    let st = state(&mut again);
    assert_eq!(group(&st, "local")["profiles"][0]["source_file"], "kept.txt");
    cleanup(&dir);
}
