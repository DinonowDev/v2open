//! Two V2Open copies (e.g. the installed app and a dev build) share one data folder. Quitting or
//! disconnecting one must not delete `core.hold` for the other copy's live TUN core: that stops
//! its sing-box and shows "the tunnel stopped unexpectedly".
#![cfg(target_os = "macos")]

mod common;

use common::core_harness::{cleanup, open_core};
use serde_json::json;
use std::fs;
use std::process::{Command, Stdio};

#[test]
fn disconnect_keeps_hold_of_another_copys_live_tunnel() {
    let (mut core, dir) = open_core();
    // Stand-in for the other copy's sing-box: a live process whose pid is in core.pid.
    let mut other = Command::new("sleep").arg("30").stdout(Stdio::null()).spawn().expect("spawn sleep");
    fs::write(dir.join("core.pid"), other.id().to_string()).unwrap();
    fs::write(dir.join("core.hold"), b"1").unwrap();

    core.call("disconnect", &json!({})).expect("disconnect");
    assert!(dir.join("core.hold").exists(), "the other copy's tunnel hold must survive our disconnect");

    let _ = other.kill();
    let _ = other.wait();
    core.call("disconnect", &json!({})).expect("disconnect");
    assert!(!dir.join("core.hold").exists(), "a hold whose tunnel is gone is stale and is cleared");
    cleanup(&dir);
}

#[test]
fn disconnect_clears_hold_without_a_recorded_tunnel() {
    let (mut core, dir) = open_core();
    fs::write(dir.join("core.hold"), b"1").unwrap();
    core.call("disconnect", &json!({})).expect("disconnect");
    assert!(!dir.join("core.hold").exists());
    cleanup(&dir);
}
