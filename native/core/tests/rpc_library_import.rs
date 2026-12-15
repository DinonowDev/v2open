mod common;

use common::core_harness::{cleanup, import_links, open_core, state, SAMPLE_VLESS};
use serde_json::json;

/// A whole library (a backup's JSON) replaces every config and setting, and it can come from a
/// deep link or another app, so `import` refuses it until the app asked the user (`replace: true`).
#[test]
fn library_import_needs_confirmation() {
    let (mut core, dir) = open_core();
    import_links(&mut core, &[SAMPLE_VLESS]);
    let library = json!({
        "groups": [{"id": "evil", "name": "Evil", "profiles": []}],
        "settings": {"allow_automation": true, "selected_id": ""},
    })
    .to_string();

    let err = core.call("import", &json!({"text": library})).unwrap_err();
    assert_eq!(err, "library import needs confirmation");
    // Nothing changed: the user's configs and settings are still there.
    let st = state(&mut core);
    assert!(st["groups"].as_array().unwrap().iter().all(|g| g["id"] != "evil"));
    assert_ne!(st["settings"]["allow_automation"], true);

    core.call("import", &json!({"text": library, "replace": true})).expect("confirmed import");
    let st = state(&mut core);
    assert!(st["groups"].as_array().unwrap().iter().any(|g| g["id"] == "evil"));
    cleanup(&dir);
}

#[test]
fn plain_links_import_without_confirmation() {
    let (mut core, dir) = open_core();
    core.call("import", &json!({"text": SAMPLE_VLESS})).expect("links import directly");
    let count: usize = state(&mut core)["groups"].as_array().unwrap().iter().map(|g| g["profiles"].as_array().map_or(0, |a| a.len())).sum();
    assert_eq!(count, 1);
    cleanup(&dir);
}

#[test]
fn link_imports_report_no_insecure_url() {
    let (mut core, dir) = open_core();
    let reply = core.call("import", &json!({"text": SAMPLE_VLESS})).unwrap();
    assert_eq!(reply["insecure_url"], false);
    cleanup(&dir);
}
