#![allow(dead_code)]
use std::fs;
use std::path::{Path, PathBuf};
use v2core::Core;

pub fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn open_core() -> (Core, PathBuf) {
    let root = workspace_root();
    let tag = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // pid + time + counter: parallel tests in one process never share (and wipe) a folder.
    let dir = std::env::temp_dir().join(format!("v2open-it-{}-{}-{}", std::process::id(), tag, seq));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("tmpdir");
    let rules = dir.join("rulesets");
    fs::create_dir_all(&rules).expect("rulesets");
    let singbox = root.join("binaries/macos/sing-box");
    if !singbox.is_file() {
        let stub = dir.join("sing-box-stub");
        fs::write(&stub, b"").expect("stub sing-box");
        return (Core::open(dir.clone(), stub, rules), dir);
    }
    (Core::open(dir.clone(), singbox, rules), dir)
}

pub fn cleanup(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

pub const SAMPLE_VLESS: &str =
    "vless://b1a2c3d4-1111-2222-3333-444455556666@example.com:443?encryption=none&security=tls&sni=example.com&type=tcp#Demo";

/// Second sample used by multi-profile tests.

pub const SAMPLE_TROJAN: &str = "trojan://secret@example.org:443?security=tls&sni=example.org&type=tcp#Second";


pub fn state(core: &mut Core) -> serde_json::Value {
    core.call("state", &serde_json::json!({})).expect("state")
}

/// Every profile across all groups, in group order.

pub fn all_profiles(state: &serde_json::Value) -> Vec<serde_json::Value> {
    state["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|g| g["profiles"].as_array().cloned().unwrap_or_default())
        .collect()
}


pub fn local_group_id(state: &serde_json::Value) -> String {
    state["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["kind"].as_str() == Some("local"))
        .and_then(|g| g["id"].as_str())
        .expect("local group")
        .to_string()
}

/// Imports links into the local group and returns their profile ids in import order.

pub fn import_links(core: &mut Core, links: &[&str]) -> Vec<String> {
    let before: Vec<String> = all_profiles(&state(core)).iter().filter_map(|p| p["id"].as_str().map(String::from)).collect();
    core.call("import", &serde_json::json!({"text": links.join("\n")})).expect("import");
    all_profiles(&state(core))
        .iter()
        .filter_map(|p| p["id"].as_str().map(String::from))
        .filter(|id| !before.contains(id))
        .collect()
}


pub fn singbox_available() -> bool {
    workspace_root().join("binaries/macos/sing-box").is_file()
}
