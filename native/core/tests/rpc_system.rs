//! Geo assets, logs, About, diagnostics, prepare and status RPCs (no real tunnel).
mod common;

use common::core_harness::{cleanup, import_links, open_core, singbox_available, state, SAMPLE_VLESS};
use common::http_mock::{serve_once, wait, MockHeaders};
use serde_json::json;

fn geo(st: &serde_json::Value, name: &str) -> Option<serde_json::Value> {
    st["geo_assets"].as_array().unwrap().iter().find(|a| a["name"].as_str() == Some(name)).cloned()
}

#[test]
fn add_geo_asset_downloads_from_url_and_delete_removes_it() {
    let (mut core, dir) = open_core();
    assert!(core.call("add_geo_asset", &json!({"name": "x.txt", "url": "http://a"})).unwrap_err().contains(".dat or .srs"));
    assert!(core.call("add_geo_asset", &json!({"name": "x.dat", "url": "ftp://a"})).unwrap_err().contains("http or https"));

    let body = "G".repeat(256);
    let (url, _req, handle) = serve_once(&body, MockHeaders::default());
    core.call("add_geo_asset", &json!({"name": "custom.dat", "url": url})).expect("download");
    wait(handle);
    let st = state(&mut core);
    let item = geo(&st, "custom.dat").expect("listed");
    assert_eq!(item["exists"].as_bool(), Some(true));
    assert_eq!(item["size"].as_u64(), Some(256));

    core.call("delete_geo_asset", &json!({"name": "custom.dat"})).unwrap();
    assert!(geo(&state(&mut core), "custom.dat").is_none());
    assert!(core.call("delete_geo_asset", &json!({"name": "geoip.dat"})).unwrap_err().contains("built-in"));
    cleanup(&dir);
}

#[test]
fn add_geo_asset_rejects_tiny_download() {
    let (mut core, dir) = open_core();
    let (url, _req, handle) = serve_once("tiny", MockHeaders::default());
    let err = core.call("add_geo_asset", &json!({"name": "tiny.dat", "url": url})).unwrap_err();
    wait(handle);
    assert!(err.contains("empty"), "{err}");
    cleanup(&dir);
}

#[test]
fn import_geo_asset_file_copies_into_place() {
    let (mut core, dir) = open_core();
    let src = dir.join("mine.srs");
    std::fs::write(&src, vec![7u8; 64]).unwrap();
    core.call("import_geo_asset_file", &json!({"path": src.to_str().unwrap(), "name": ""})).unwrap();
    assert!(dir.join("rulesets/mine.srs").is_file());
    assert!(core.call("import_geo_asset_file", &json!({"path": dir.join("nope.dat").to_str().unwrap()})).unwrap_err().contains("not found"));
    assert!(core.call("import_geo_asset_file", &json!({"path": src.to_str().unwrap(), "name": "bad.txt"})).unwrap_err().contains(".dat or .srs"));
    cleanup(&dir);
}

#[test]
fn logs_read_and_clear() {
    let (mut core, dir) = open_core();
    std::fs::write(dir.join("error.log"), "line one\nline two\n").unwrap();
    let out = core.call("logs", &json!({"kind": "error"})).unwrap();
    assert_eq!(out["kind"].as_str(), Some("error"));
    assert_eq!(out["exists"].as_bool(), Some(true));
    assert!(out["text"].as_str().unwrap().contains("line two"));

    core.call("clear_logs", &json!({})).unwrap();
    let out = core.call("logs", &json!({"kind": "error"})).unwrap();
    assert_eq!(out["lines"].as_u64(), Some(0));

    let side = core.call("sidecar_logs", &json!({})).unwrap();
    assert!(side["text"].is_string());
    cleanup(&dir);
}

#[test]
fn logs_fall_back_to_core_log_and_describe_it() {
    let (mut core, dir) = open_core();
    // sing-box (and libbox on mobile) writes only core.log; error.log stays missing.
    std::fs::write(dir.join("core.log"), "ERROR dial failed\n").unwrap();
    let out = core.call("logs", &json!({"kind": "error"})).unwrap();
    assert!(out["text"].as_str().unwrap().contains("dial failed"));
    assert_eq!(out["exists"].as_bool(), Some(true));
    assert!(out["path"].as_str().unwrap().ends_with("core.log"), "{out}");
    assert_eq!(out["size"].as_u64(), Some(18));
    cleanup(&dir);
}

#[test]
fn about_reports_versions_and_schemes() {
    let (mut core, dir) = open_core();
    let about = core.call("about", &json!({})).unwrap();
    let version = std::fs::read_to_string(common::core_harness::workspace_root().join("VERSION")).unwrap();
    let line = version.lines().next().unwrap_or("").trim();
    assert_eq!(about["app_version"].as_str(), Some(line), "About must match the first line of VERSION");
    let plist = std::fs::read_to_string(common::core_harness::workspace_root().join("macos-app/Info.plist")).unwrap();
    assert!(
        plist.contains(&format!("<key>CFBundleShortVersionString</key>\n\t<string>{line}</string>")),
        "macos-app/Info.plist CFBundleShortVersionString must match VERSION"
    );
    let schemes: Vec<&str> = about["url_schemes"].as_array().unwrap().iter().filter_map(|s| s.as_str()).collect();
    for s in ["vless", "vmess", "trojan", "ss", "hiddify", "sub"] {
        assert!(schemes.contains(&s), "missing scheme {s}");
    }
    cleanup(&dir);
}

#[test]
fn processes_and_diagnostics_return_shapes() {
    let (mut core, dir) = open_core();
    let p = core.call("processes", &json!({})).unwrap();
    assert!(p["names"].is_array());
    let d = core.call("diagnostics", &json!({})).unwrap();
    assert!(d.is_object());
    cleanup(&dir);
}

#[test]
fn prepare_requires_profile_and_writes_config() {
    let (mut core, dir) = open_core();
    assert!(core.call("prepare", &json!({})).unwrap_err().contains("no profile"));
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    core.call("select", &json!({"id": ids[0]})).unwrap();
    let out = core.call("prepare", &json!({})).unwrap();
    let path = out["sing_path"].as_str().unwrap();
    assert!(std::path::Path::new(path).is_file());
    assert_eq!(out["engine"].as_str(), Some("sing-box"));
    // Core-launched: the configured SOCKS port. Sidecar-routed (Xray bridge): the bridge port.
    let socks = out["socks_port"].as_u64().unwrap();
    if out["launch_core"].as_bool() == Some(true) {
        assert_eq!(socks, 10808);
    } else {
        assert!(socks > 0);
    }
    if singbox_available() {
        let check = std::process::Command::new(common::core_harness::workspace_root().join("binaries/macos/sing-box"))
            .args(["check", "-c", path])
            .output()
            .unwrap();
        assert!(check.status.success(), "{}", String::from_utf8_lossy(&check.stderr));
    }
    cleanup(&dir);
}

#[test]
fn warp_chain_without_profile_blocks_prepare() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    core.call("select", &json!({"id": ids[0]})).unwrap();
    core.call("set", &json!({"key": "warp_chain", "value": true})).unwrap();
    let err = core.call("prepare", &json!({})).unwrap_err();
    assert!(err.contains("WARP chain"), "{err}");
    cleanup(&dir);
}

#[test]
fn mark_connected_and_disconnect_update_runtime() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    core.call("select", &json!({"id": ids[0]})).unwrap();
    let st = core.call("mark_connected", &json!({})).unwrap();
    assert_eq!(st["runtime"]["connected"].as_bool(), Some(true));
    assert_eq!(st["runtime"]["phase"].as_str(), Some("connected"));
    assert_eq!(st["runtime"]["profile_name"].as_str(), Some("Demo"));
    let st = core.call("disconnect", &json!({})).unwrap();
    assert_eq!(st["runtime"]["connected"].as_bool(), Some(false));
    assert_eq!(st["runtime"]["phase"].as_str(), Some("idle"));
    cleanup(&dir);
}

#[test]
fn connect_without_profile_sets_error_phase() {
    let (mut core, dir) = open_core();
    core.call("set", &json!({"key": "mode", "value": "proxy"})).unwrap();
    let err = core.call("connect", &json!({})).unwrap_err();
    assert!(err.contains("no profile"), "{err}");
    let st = state(&mut core);
    assert_eq!(st["runtime"]["phase"].as_str(), Some("error"));
    assert_eq!(st["runtime"]["connected"].as_bool(), Some(false));
    cleanup(&dir);
}

#[test]
fn clash_rpcs_fail_cleanly_when_core_is_down() {
    let (mut core, dir) = open_core();
    core.call("set", &json!({"key": "clash_port", "value": 1})).unwrap();
    assert!(core.call("clash_select", &json!({})).unwrap_err().contains("missing proxy name"));
    assert!(core.call("clash_delay", &json!({})).unwrap_err().contains("missing proxy name"));
    assert!(core.call("clash_close", &json!({})).is_err());
    cleanup(&dir);
}

/// Android runs xray next to the library (`xray-0-0.log`), with no `bridges` folder: the
/// sidecar tab shows it.
#[test]
fn sidecar_logs_include_the_xray_that_fronts_the_tunnel() {
    let (mut core, dir) = open_core();
    let empty = core.call("logs", &json!({"kind": "sidecar"})).unwrap();
    assert_eq!(empty["lines"].as_u64(), Some(0));
    assert_eq!(empty["text"].as_str(), Some(""));
    // The harness opens the core on `dir`, where library.json lives.
    std::fs::write(dir.join("xray-0-0.log"), "2026/12/11 [Warning] proxy/vless: dial example.com:443 failed\n").unwrap();
    let out = core.call("logs", &json!({"kind": "sidecar"})).unwrap();
    let text = out["text"].as_str().unwrap();
    assert!(text.contains("----- xray-0-0.log -----"), "{text}");
    assert!(text.contains("dial example.com:443 failed"), "{text}");
    assert_eq!(out["lines"].as_u64(), Some(1));
    assert_eq!(out["exists"].as_bool(), Some(true));
    cleanup(&dir);
}

/// Xray panels hand out `fp=unsafe`; sing-box refused the whole config ("unknown uTLS
/// fingerprint: unsafe"), so Smart Connect failed when one such config was in the group.
#[test]
fn unsafe_fingerprint_never_reaches_sing_box() {
    let (mut core, dir) = open_core();
    let tls = "vless://b1a2c3d4-1111-2222-3333-444455556666@example.com:443?encryption=none&security=tls&sni=example.com&fp=unsafe&type=tcp#Plain";
    let reality = "vless://b1a2c3d4-1111-2222-3333-444455556666@example.com:443?encryption=none&security=reality&sni=example.com&fp=unsafe&pbk=Z84J2IelR9ch3k8VtlVhhs5ycBUlXA7wHBWcBrjqnAw&sid=6ba85179e30d4fc2&type=tcp#Reality";
    let ids = import_links(&mut core, &[tls, reality]);
    for (smart, id) in [(true, ""), (false, ids[0].as_str()), (false, ids[1].as_str())] {
        let out = core.call("mobile_config", &json!({"smart": smart, "id": id})).expect("mobile_config");
        let config: serde_json::Value = serde_json::from_str(out["config"].as_str().unwrap()).unwrap();
        let text = config.to_string();
        assert!(!text.contains("\"fingerprint\":\"unsafe\""), "{text}");
    }
    core.call("select", &json!({"id": ids[1]})).unwrap();
    let out = core.call("prepare", &json!({})).unwrap();
    let path = out["sing_path"].as_str().unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    assert!(!text.contains("unsafe"), "{text}");
    if singbox_available() {
        let check = std::process::Command::new(common::core_harness::workspace_root().join("binaries/macos/sing-box"))
            .args(["check", "-c", path])
            .output()
            .unwrap();
        assert!(check.status.success(), "{}", String::from_utf8_lossy(&check.stderr));
    }
    cleanup(&dir);
}
