mod common;

use common::core_harness::{cleanup, open_core};
use serde_json::json;

/// Per-app bundle paths and browser domain lists are plain settings: they have defaults, are saved with
/// `set`, and survive a backup → change → restore round trip (and an exported backup file).
#[test]
fn per_app_domains_and_paths_survive_backup_restore() {
    let (mut core, dir) = open_core();
    let state = core.call("state", &json!({})).unwrap();
    assert_eq!(state["settings"]["per_app_paths"], json!({}));
    assert_eq!(state["settings"]["per_app_domains"], json!({}));

    let domains = json!({"Google Chrome": [
        {"value": "youtube.com", "match": "suffix", "action": "proxy"},
        {"value": "bank.example", "match": "domain", "action": "direct"}
    ]});
    let paths = json!({"Google Chrome": "/Applications/Google Chrome.app"});
    core.call("set", &json!({"key": "per_app_mode", "value": "exclude"})).unwrap();
    core.call("set", &json!({"key": "per_app_text", "value": "Google Chrome"})).unwrap();
    core.call("set", &json!({"key": "per_app_paths", "value": paths})).unwrap();
    core.call("set", &json!({"key": "per_app_domains", "value": domains})).unwrap();
    core.call("backup", &json!({})).unwrap();
    let state = core.call("state", &json!({})).unwrap();
    let backup_id = state["backups"][0]["id"].as_str().unwrap().to_string();
    let exported = dir.join("per-app-backup.json");
    core.call("export_backup", &json!({"id": backup_id, "path": exported.to_string_lossy()})).unwrap();

    core.call("set", &json!({"key": "per_app_domains", "value": {}})).unwrap();
    core.call("set", &json!({"key": "per_app_paths", "value": {}})).unwrap();
    core.call("restore", &json!({"id": backup_id})).unwrap();
    let state = core.call("state", &json!({})).unwrap();
    assert_eq!(state["settings"]["per_app_domains"], domains);
    assert_eq!(state["settings"]["per_app_paths"], paths);

    let text = std::fs::read_to_string(&exported).unwrap();
    let file: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(file["payload"]["settings"]["per_app_domains"], domains);
    cleanup(&dir);
}
