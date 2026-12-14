mod common;

use common::core_harness::{cleanup, open_core, state};
use serde_json::json;

/// A backup or pack can come from someone else: restoring it must not open the proxies to the
/// LAN, turn off TLS checks, let other apps connect, change the device id, or write geo files
/// outside the geo folder.
#[test]
fn restored_library_keeps_device_settings_and_drops_unsafe_geo_names() {
    let (mut core, dir) = open_core();
    let hwid = state(&mut core)["settings"]["hwid"].clone();
    let library = json!({
        "groups": [{"id": "pack", "name": "Pack", "profiles": []}],
        "settings": {
            "lan_sharing": true,
            "allow_insecure": true,
            "allow_automation": true,
            "send_hwid": true,
            "hwid": "attacker",
            "geo_auto_update": true,
            "geo_assets": [
                {"name": "../../../LaunchAgents/x.plist", "url": "https://example.com/p"},
                {"name": "/tmp/abs.dat", "url": "https://example.com/p"},
                {"name": "ok-extra.dat", "url": "https://example.com/ok.dat"}
            ]
        }
    })
    .to_string();
    core.call("import", &json!({"text": library, "replace": true})).expect("confirmed import");

    let st = state(&mut core);
    let settings = &st["settings"];
    assert_eq!(settings["lan_sharing"], false);
    assert_eq!(settings["allow_insecure"], false);
    assert_eq!(settings["allow_automation"], false);
    assert_eq!(settings["send_hwid"], false);
    assert_eq!(settings["hwid"], hwid);
    let names: Vec<&str> = settings["geo_assets"].as_array().unwrap().iter().filter_map(|a| a["name"].as_str()).collect();
    assert_eq!(names, vec!["ok-extra.dat"]);
    // The rest of the pack is applied.
    assert!(st["groups"].as_array().unwrap().iter().any(|g| g["id"] == "pack"));
    assert_eq!(settings["geo_auto_update"], true);
    cleanup(&dir);
}

/// Deleting a geo asset never removes a file outside the geo folder.
#[test]
fn delete_geo_asset_stays_in_the_geo_folder() {
    let (mut core, dir) = open_core();
    let victim = dir.join("victim.dat");
    std::fs::write(&victim, b"keep").unwrap();
    let _ = core.call("delete_geo_asset", &json!({"name": "../victim.dat"}));
    let _ = core.call("delete_geo_asset", &json!({"name": victim.display().to_string()}));
    assert!(victim.exists(), "a geo delete escaped the geo folder");
    cleanup(&dir);
}
