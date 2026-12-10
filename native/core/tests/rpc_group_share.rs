//! Group share menu: subscription URL, current links, original imported files.
mod common;

use common::core_harness::{cleanup, local_group_id, open_core, state, SAMPLE_TROJAN, SAMPLE_VLESS};
use serde_json::json;

#[test]
fn share_returns_links_and_remembers_imported_file() {
    let (mut core, dir) = open_core();
    let text = format!("{SAMPLE_VLESS}\n{SAMPLE_TROJAN}\n");
    core.call("import", &json!({"text": text, "file_name": "mine.txt"})).unwrap();
    let st = state(&mut core);
    let gid = local_group_id(&st);
    let group = st["groups"].as_array().unwrap().iter().find(|g| g["id"] == gid).unwrap().clone();
    assert!(group.get("source_files").is_none(), "file bodies must not ride in state");
    assert_eq!(group["source_file_count"], 1);

    let share = core.call("group_share", &json!({"id": gid})).unwrap();
    assert_eq!(share["count"], 2);
    assert_eq!(share["url"], "");
    assert!(share["links"].as_str().unwrap().starts_with("vless://"));
    assert_eq!(share["files"][0]["name"], "mine.txt");

    let out = dir.join("out.txt");
    core.call("save_group_file", &json!({"id": gid, "index": 0, "path": out.to_str().unwrap()})).unwrap();
    assert_eq!(std::fs::read_to_string(&out).unwrap(), text);

    // Same name again replaces, does not duplicate; a duplicate-only import adds nothing.
    core.call("import", &json!({"text": SAMPLE_VLESS, "file_name": "again.txt"})).unwrap();
    let share = core.call("group_share", &json!({"id": gid})).unwrap();
    assert_eq!(share["files"].as_array().unwrap().len(), 1);

    assert!(core.call("save_group_file", &json!({"id": gid, "index": 5, "path": out.to_str().unwrap()})).unwrap_err().contains("file not found"));
    assert!(core.call("save_group_file", &json!({"id": gid, "index": 0})).unwrap_err().contains("path is required"));
    assert!(core.call("group_share", &json!({"id": "nope"})).unwrap_err().contains("group not found"));
    cleanup(&dir);
}

#[test]
fn import_without_file_name_stores_no_file() {
    let (mut core, dir) = open_core();
    core.call("import", &json!({"text": SAMPLE_VLESS})).unwrap();
    let gid = local_group_id(&state(&mut core));
    let share = core.call("group_share", &json!({"id": gid})).unwrap();
    assert!(share["files"].as_array().unwrap().is_empty());
    cleanup(&dir);
}

#[test]
fn locked_group_refuses_share() {
    let (mut core, dir) = open_core();
    core.call("import", &json!({"text": SAMPLE_VLESS, "file_name": "a.txt"})).unwrap();
    let gid = local_group_id(&state(&mut core));
    core.call("lock_group", &json!({"id": gid, "password": "s3cret"})).unwrap();
    assert!(core.call("group_share", &json!({"id": gid})).unwrap_err().contains("group is locked"));
    core.call("unlock_group", &json!({"id": gid, "password": "s3cret"})).unwrap();
    assert_eq!(core.call("group_share", &json!({"id": gid})).unwrap()["count"], 1);
    cleanup(&dir);
}
