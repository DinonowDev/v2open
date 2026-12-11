//! Settings → Backup, locked sharing (seal / share_locked / packages) and device locks.
mod common;

use common::core_harness::{all_profiles, cleanup, import_links, open_core, state, SAMPLE_TROJAN, SAMPLE_VLESS};
use serde_json::json;

#[test]
fn backup_rename_export_delete_import() {
    let (mut core, dir) = open_core();
    import_links(&mut core, &[SAMPLE_VLESS]);
    core.call("backup", &json!({})).unwrap();
    let st = state(&mut core);
    let bid = st["backups"][0]["id"].as_str().unwrap().to_string();

    assert!(core.call("rename_backup", &json!({"id": bid, "name": "  "})).unwrap_err().contains("required"));
    core.call("rename_backup", &json!({"id": bid, "name": "Before trip"})).unwrap();
    assert_eq!(state(&mut core)["backups"][0]["name"].as_str(), Some("Before trip"));

    let path = dir.join("backup.json");
    assert!(core.call("export_backup", &json!({"id": bid})).unwrap_err().contains("path is required"));
    assert!(core.call("export_backup", &json!({"id": "nope", "path": path.to_str().unwrap()})).unwrap_err().contains("not found"));
    core.call("export_backup", &json!({"id": bid, "path": path.to_str().unwrap()})).unwrap();
    assert!(path.is_file());

    core.call("delete_backup", &json!({"id": bid})).unwrap();
    assert!(state(&mut core)["backups"].as_array().unwrap().is_empty());

    let (mut other, dir2) = open_core();
    other.call("import_backup", &json!({"path": path.to_str().unwrap()})).unwrap();
    let st = state(&mut other);
    assert_eq!(st["backups"][0]["name"].as_str(), Some("Before trip"));
    let restored_id = st["backups"][0]["id"].as_str().unwrap().to_string();
    other.call("restore", &json!({"id": restored_id})).unwrap();
    assert_eq!(all_profiles(&state(&mut other)).len(), 1, "restoring the imported backup brings the profile");
    cleanup(&dir);
    cleanup(&dir2);
}

#[test]
fn import_backup_raw_payload_restores_immediately() {
    let (mut core, dir) = open_core();
    import_links(&mut core, &[SAMPLE_TROJAN]);
    let st = state(&mut core);
    let raw = json!({"settings": st["settings"], "groups": st["groups"], "routes": st["routes"]});
    let path = dir.join("raw.json");
    std::fs::write(&path, raw.to_string()).unwrap();

    let (mut other, dir2) = open_core();
    other.call("import_backup", &json!({"path": path.to_str().unwrap()})).unwrap();
    let st = state(&mut other);
    assert_eq!(all_profiles(&st).len(), 1);
    assert_eq!(st["backups"].as_array().unwrap().len(), 1);
    assert!(other.call("import_backup", &json!({"path": dir.join("missing.json").to_str().unwrap()})).is_err());
    cleanup(&dir);
    cleanup(&dir2);
}

#[test]
fn seal_and_unseal_with_password() {
    let (mut core, dir) = open_core();
    import_links(&mut core, &[SAMPLE_VLESS, SAMPLE_TROJAN]);
    let path = dir.join("library.v2open");
    let out = core.call("seal", &json!({"password": "pw-123", "path": path.to_str().unwrap()})).unwrap();
    assert!(out["bytes"].as_u64().unwrap() > 0);
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(b"V2OPEN1"));
    assert!(!String::from_utf8_lossy(&bytes).contains("example.com"), "sealed file must not contain plaintext");

    let (mut other, dir2) = open_core();
    assert!(other.call("unseal", &json!({"password": "wrong", "path": path.to_str().unwrap()})).is_err());
    other.call("unseal", &json!({"password": "pw-123", "path": path.to_str().unwrap()})).unwrap();
    assert_eq!(all_profiles(&state(&mut other)).len(), 2);

    let junk = dir.join("junk.bin");
    std::fs::write(&junk, b"hello").unwrap();
    assert!(other.call("unseal", &json!({"password": "x", "path": junk.to_str().unwrap()})).unwrap_err().contains("not a locked"));
    cleanup(&dir);
    cleanup(&dir2);
}

#[test]
fn password_package_round_trip() {
    let (mut core, dir) = open_core();
    import_links(&mut core, &[SAMPLE_VLESS]);
    let pack = dir.join("locked.v2box");
    let out = core.call("export_package", &json!({"path": pack.to_str().unwrap(), "password": "zip-pass"})).unwrap();
    assert_eq!(out["password"].as_bool(), Some(true));
    assert!(core.call("export_package", &json!({})).unwrap_err().contains("path is required"));

    let (mut other, dir2) = open_core();
    other
        .call("import_package", &json!({"path": pack.to_str().unwrap(), "password": "zip-pass", "allow_foreign": true}))
        .expect("import with password");
    assert_eq!(all_profiles(&state(&mut other)).len(), 1);
    cleanup(&dir);
    cleanup(&dir2);
}

#[test]
fn import_package_enforces_device_and_expiry() {
    let (mut core, dir) = open_core();
    let foreign = dir.join("foreign.json");
    std::fs::write(&foreign, json!({"device_id": "some-other-device", "groups": [], "settings": {}}).to_string()).unwrap();
    let err = core.call("import_package", &json!({"path": foreign.to_str().unwrap()})).unwrap_err();
    assert!(err.contains("another device"), "{err}");

    let locked = dir.join("locked.json");
    std::fs::write(&locked, json!({"meta": {"allowed_ids": ["a", "b"]}, "groups": []}).to_string()).unwrap();
    assert!(core.call("import_package", &json!({"path": locked.to_str().unwrap()})).unwrap_err().contains("other device ids"));

    let expired = dir.join("expired.json");
    std::fs::write(&expired, json!({"expires_at": 1, "groups": []}).to_string()).unwrap();
    assert!(core.call("import_package", &json!({"path": expired.to_str().unwrap()})).unwrap_err().contains("expired"));
    cleanup(&dir);
}

#[test]
fn share_locked_filters_to_one_profile() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS, SAMPLE_TROJAN]);
    let out = core.call("share_locked", &json!({"id": ids[1]})).unwrap();
    assert_eq!(out["format"].as_str(), Some("v2box"));
    assert!(!out["text"].as_str().unwrap_or("").is_empty());

    let path = dir.join("one.v2box");
    core.call("share_locked", &json!({"id": ids[1], "path": path.to_str().unwrap(), "password": "pp"})).unwrap();
    let (mut other, dir2) = open_core();
    other.call("import_package", &json!({"path": path.to_str().unwrap(), "password": "pp", "allow_foreign": true})).unwrap();
    let profiles = all_profiles(&state(&mut other));
    assert_eq!(profiles.len(), 1, "only the shared profile travels");
    assert_eq!(profiles[0]["remark"].as_str(), Some("Second"));
    cleanup(&dir);
    cleanup(&dir2);
}

/// The phone's cloud folder: `backup_payload` gives the current backup without keeping one, and
/// `restore_file` brings it back without adding it to the list.
#[test]
fn backup_payload_and_restore_file() {
    let (mut core, dir) = open_core();
    import_links(&mut core, &[SAMPLE_VLESS, SAMPLE_TROJAN]);
    let item = core.call("backup_payload", &json!({})).unwrap();
    assert!(item["name"].as_str().unwrap().parse::<u64>().is_ok(), "{item}");
    assert!(item.get("id").is_none());
    assert_eq!(item["payload"]["groups"].as_array().map(|g| !g.is_empty()), Some(true));
    assert!(state(&mut core)["backups"].as_array().unwrap().is_empty(), "nothing kept");

    let path = dir.join("V2Open-latest.json");
    std::fs::write(&path, item.to_string()).unwrap();
    let (mut other, dir2) = open_core();
    assert!(other.call("restore_file", &json!({})).unwrap_err().contains("path is required"));
    let junk = dir2.join("junk.json");
    std::fs::write(&junk, "{\"hello\": 1}").unwrap();
    assert!(other.call("restore_file", &json!({"path": junk.to_str().unwrap()})).unwrap_err().contains("not a V2Open backup"));
    std::fs::write(&junk, "not json").unwrap();
    assert!(other.call("restore_file", &json!({"path": junk.to_str().unwrap()})).unwrap_err().contains("not a V2Open backup"));
    other.call("restore_file", &json!({"path": path.to_str().unwrap()})).unwrap();
    let st = state(&mut other);
    assert_eq!(all_profiles(&st).len(), 2);
    assert!(st["backups"].as_array().unwrap().is_empty(), "restore_file keeps no copy");
    // A bare payload works too.
    std::fs::write(&path, item["payload"].to_string()).unwrap();
    other.call("restore_file", &json!({"path": path.to_str().unwrap()})).unwrap();
    assert_eq!(all_profiles(&state(&mut other)).len(), 2);
    cleanup(&dir);
    cleanup(&dir2);
}
