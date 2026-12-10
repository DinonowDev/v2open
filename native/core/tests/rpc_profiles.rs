//! Configs tab: import, select, edit, delete, share and inspect profiles over RPC.
mod common;

use common::core_harness::{all_profiles, cleanup, import_links, local_group_id, open_core, state, SAMPLE_TROJAN, SAMPLE_VLESS};
use serde_json::json;

#[test]
fn import_adds_profiles_and_skips_duplicates() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS, SAMPLE_TROJAN]);
    assert_eq!(ids.len(), 2);
    let again = import_links(&mut core, &[SAMPLE_VLESS]);
    assert!(again.is_empty(), "same link must not be added twice");
    let st = state(&mut core);
    let remarks: Vec<String> = all_profiles(&st).iter().map(|p| p["remark"].as_str().unwrap_or("").to_string()).collect();
    assert!(remarks.iter().any(|r| r == "Demo"), "{remarks:?}");
    assert!(remarks.iter().any(|r| r == "Second"), "{remarks:?}");
    cleanup(&dir);
}

#[test]
fn import_garbage_is_an_error_or_noop() {
    let (mut core, dir) = open_core();
    let before = all_profiles(&state(&mut core)).len();
    let _ = core.call("import", &json!({"text": "not a link at all"}));
    assert_eq!(all_profiles(&state(&mut core)).len(), before);
    cleanup(&dir);
}

#[test]
fn select_and_delete_profile_clears_selection() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS, SAMPLE_TROJAN]);
    core.call("select", &json!({"id": ids[0]})).unwrap();
    assert_eq!(state(&mut core)["settings"]["selected_id"].as_str(), Some(ids[0].as_str()));

    core.call("delete", &json!({"id": ids[1]})).unwrap();
    let st = state(&mut core);
    assert_eq!(st["settings"]["selected_id"].as_str(), Some(ids[0].as_str()), "deleting another profile keeps selection");
    assert!(!all_profiles(&st).iter().any(|p| p["id"].as_str() == Some(ids[1].as_str())));

    core.call("delete", &json!({"id": ids[0]})).unwrap();
    assert_eq!(state(&mut core)["settings"]["selected_id"].as_str(), Some(""));
    cleanup(&dir);
}

#[test]
fn save_profile_creates_edits_and_rejects_duplicate_remark() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    let st = state(&mut core);
    let original = all_profiles(&st).into_iter().find(|p| p["id"].as_str() == Some(ids[0].as_str())).unwrap();

    let mut data = original["data"].clone();
    data["id"] = json!(ids[0]);
    data["remark"] = json!("Renamed");
    data["port"] = json!(8443);
    core.call("save_profile", &json!({"profile": data})).expect("edit");
    let edited = all_profiles(&state(&mut core)).into_iter().find(|p| p["id"].as_str() == Some(ids[0].as_str())).unwrap();
    assert_eq!(edited["remark"].as_str(), Some("Renamed"));
    assert_eq!(edited["port"].as_u64(), Some(8443));
    assert!(edited["link"].as_str().unwrap().contains(":8443"), "link is rebuilt from edited fields");

    let mut fresh = original["data"].clone();
    fresh.as_object_mut().unwrap().remove("id");
    fresh["remark"] = json!("Renamed");
    let err = core.call("save_profile", &json!({"profile": fresh.clone()})).unwrap_err();
    assert!(err.contains("remark already exists"), "{err}");

    fresh["remark"] = json!("Brand new");
    fresh["address"] = json!("new.example.com");
    core.call("save_profile", &json!({"profile": fresh})).expect("create");
    let st = state(&mut core);
    assert!(all_profiles(&st).iter().any(|p| p["remark"].as_str() == Some("Brand new")));
    cleanup(&dir);
}

#[test]
fn profile_json_and_xray_json_render_selected_profile() {
    let (mut core, dir) = open_core();
    assert!(core.call("profile_json", &json!({})).is_err(), "no profile yet");
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    core.call("select", &json!({"id": ids[0]})).unwrap();

    let out = core.call("profile_json", &json!({})).unwrap();
    let sing: serde_json::Value = serde_json::from_str(out["singbox"].as_str().unwrap()).unwrap();
    let xray: serde_json::Value = serde_json::from_str(out["xray"].as_str().unwrap()).unwrap();
    assert!(sing["outbounds"].as_array().map(|a| !a.is_empty()).unwrap_or(false));
    assert!(xray["outbounds"].as_array().map(|a| !a.is_empty()).unwrap_or(false));
    assert!(out["link"].as_str().unwrap().starts_with("vless://"));

    let x = core.call("xray_json", &json!({"id": ids[0]})).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(x["text"].as_str().unwrap()).unwrap();
    assert_eq!(parsed["outbounds"][0]["protocol"].as_str(), Some("vless"));
    cleanup(&dir);
}

#[test]
fn export_group_writes_links_file() {
    let (mut core, dir) = open_core();
    import_links(&mut core, &[SAMPLE_VLESS, SAMPLE_TROJAN]);
    let gid = local_group_id(&state(&mut core));
    let path = dir.join("links.txt");
    let out = core.call("export_group", &json!({"id": gid, "path": path.to_str().unwrap()})).unwrap();
    assert_eq!(out["count"].as_u64(), Some(2));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("vless://") && text.contains("trojan://"));
    assert!(core.call("export_group", &json!({"id": "missing"})).is_err());
    cleanup(&dir);
}

#[test]
fn pin_group_and_set_group_url_to_local() {
    let (mut core, dir) = open_core();
    let gid = local_group_id(&state(&mut core));
    core.call("pin_group", &json!({"id": gid, "pinned": true})).unwrap();
    let st = state(&mut core);
    let g = st["groups"].as_array().unwrap().iter().find(|g| g["id"].as_str() == Some(gid.as_str())).unwrap().clone();
    assert_eq!(g["pinned"].as_bool(), Some(true));

    core.call("set_group_url", &json!({"id": gid, "url": ""})).unwrap();
    let st = state(&mut core);
    let g = st["groups"].as_array().unwrap().iter().find(|g| g["id"].as_str() == Some(gid.as_str())).unwrap().clone();
    assert_eq!(g["kind"].as_str(), Some("local"));
    assert!(core.call("set_group_url", &json!({"id": "nope", "url": ""})).is_err());
    cleanup(&dir);
}

#[test]
fn update_group_without_url_errors() {
    let (mut core, dir) = open_core();
    let gid = local_group_id(&state(&mut core));
    let err = core.call("update_group", &json!({"id": gid})).unwrap_err();
    assert!(err.contains("no update url"), "{err}");
    let err = core.call("update_group", &json!({})).unwrap_err();
    assert!(err.contains("no groups with an update url"), "{err}");
    cleanup(&dir);
}

#[test]
fn lock_and_unlock_group_hides_links() {
    let (mut core, dir) = open_core();
    import_links(&mut core, &[SAMPLE_VLESS]);
    let gid = local_group_id(&state(&mut core));
    assert!(core.call("lock_group", &json!({"id": gid, "password": "abc"})).unwrap_err().contains("too short"));
    core.call("lock_group", &json!({"id": gid, "password": "s3cret"})).unwrap();
    let st = state(&mut core);
    let p = &all_profiles(&st)[0];
    assert_eq!(p["link"].as_str(), Some(""), "locked group must not leak links");
    assert_eq!(p["locked"].as_bool(), Some(true));

    assert!(core.call("unlock_group", &json!({"id": gid, "password": "wrong"})).unwrap_err().contains("wrong password"));
    core.call("unlock_group", &json!({"id": gid, "password": "s3cret"})).unwrap();
    let st = state(&mut core);
    assert!(all_profiles(&st)[0]["link"].as_str().unwrap().starts_with("vless://"));
    cleanup(&dir);
}

#[test]
fn erase_drops_all_groups_but_keeps_local() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    core.call("select", &json!({"id": ids[0]})).unwrap();
    core.call("erase", &json!({})).unwrap();
    let st = state(&mut core);
    assert_eq!(st["groups"].as_array().unwrap().len(), 1);
    assert_eq!(st["groups"][0]["kind"].as_str(), Some("local"));
    assert!(all_profiles(&st).is_empty());
    assert_eq!(st["settings"]["selected_id"].as_str(), Some(""));
    cleanup(&dir);
}

#[test]
fn settings_set_reset_keeps_hwid() {
    let (mut core, dir) = open_core();
    let hwid = state(&mut core)["settings"]["hwid"].as_str().unwrap().to_string();
    core.call("set", &json!({"key": "mtu", "value": 1400})).unwrap();
    assert_eq!(state(&mut core)["settings"]["mtu"].as_u64(), Some(1400));
    assert!(core.call("set", &json!({"value": 1})).unwrap_err().contains("missing key"));
    core.call("reset", &json!({})).unwrap();
    let st = state(&mut core);
    assert_eq!(st["settings"]["mtu"].as_u64(), Some(1500));
    assert_eq!(st["settings"]["hwid"].as_str(), Some(hwid.as_str()));
    cleanup(&dir);
}

#[test]
fn settings_persist_across_reopen() {
    let (mut core, dir) = open_core();
    import_links(&mut core, &[SAMPLE_VLESS]);
    core.call("set", &json!({"key": "socks_port", "value": 12345})).unwrap();
    drop(core);
    let root = common::core_harness::workspace_root();
    let mut again = v2core::Core::open(dir.clone(), root.join("binaries/macos/sing-box"), dir.join("rulesets"));
    let st = state(&mut again);
    assert_eq!(st["settings"]["socks_port"].as_u64(), Some(12345));
    assert_eq!(all_profiles(&st).len(), 1);
    cleanup(&dir);
}

#[test]
fn unknown_method_is_rejected() {
    let (mut core, dir) = open_core();
    let err = core.call("definitely_not_a_method", &json!({})).unwrap_err();
    assert!(err.starts_with("unknown"), "{err}");
    cleanup(&dir);
}

#[test]
fn warp_rejects_invalid_license_without_network() {
    let (mut core, dir) = open_core();
    let err = core.call("warp_create", &json!({"license": "bad"})).unwrap_err();
    assert!(err.contains("invalid WARP license"), "{err}");
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    assert!(core.call("warp_register", &json!({"id": ids[0]})).unwrap_err().contains("not a WARP profile"));
    assert!(core.call("warp_license", &json!({"id": ids[0], "license": "x"})).unwrap_err().contains("invalid WARP license"));
    assert!(core.call("warp_register", &json!({"id": "missing"})).unwrap_err().contains("not found"));
    cleanup(&dir);
}
