//! End-to-end: import a share link → select → connect (proxy mode) → real traffic through
//! SOCKS and HTTP inbounds → a local Shadowsocks server → a local HTTP target → disconnect.
//!
//! Loopback only: no internet, no root, no system proxy (`apply_system_proxy = false`).
//! Skips when `binaries/macos/sing-box` is missing.
mod common;

use common::core_harness::{cleanup, import_links, open_core, singbox_available, state};
use common::e2e::{serial, free_port, http_proxy_get, retry, socks5_get, start_http_target, wait_port, SsServer, TARGET_BODY};
use serde_json::json;
use std::time::Duration;
use v2core::Core;

/// Proxy-mode settings on free ports so the test never collides with a running V2Open.
fn configure(core: &mut Core) -> (u16, u16, u16) {
    let (socks, http, clash) = (free_port(), free_port(), free_port());
    for (key, value) in [
        ("mode", json!("proxy")),
        ("apply_system_proxy", json!(false)),
        ("socks_port", json!(socks)),
        ("http_port", json!(http)),
        ("clash_port", json!(clash)),
        ("bypass_lan", json!(false)),
        ("block_udp_443", json!(false)),
        ("remote_dns", json!("223.5.5.5")),
        ("loglevel", json!("info")),
    ] {
        core.call("set", &json!({"key": key, "value": value})).unwrap();
    }
    (socks, http, clash)
}

#[test]
fn e2e_connect_proxy_traffic_and_disconnect() {
    if !singbox_available() {
        eprintln!("skip: no bundled sing-box");
        return;
    }
    let _serial = serial();
    let (mut core, dir) = open_core();
    let server = SsServer::start(&dir);
    let target = start_http_target();
    let (socks, http, clash) = configure(&mut core);

    let ids = import_links(&mut core, &[&server.link("E2E Local")]);
    assert_eq!(ids.len(), 1, "share link imported");

    let st = core.call("connect", &json!({"id": ids[0]})).expect("connect");
    assert_eq!(st["runtime"]["connected"].as_bool(), Some(true));
    assert_eq!(st["runtime"]["tunnel"].as_str(), Some("proxy"));
    assert_eq!(st["settings"]["selected_id"].as_str(), Some(ids[0].as_str()), "connect selects the profile");
    assert!(wait_port(socks, Duration::from_secs(10)), "socks inbound is listening");

    let before = server.accepted();
    let body = retry(|| socks5_get(socks, "127.0.0.1", target)).expect("socks request");
    assert!(body.contains(TARGET_BODY), "{body}");
    let via_http = retry(|| http_proxy_get(http, "127.0.0.1", target)).expect("http proxy request");
    assert!(via_http.contains(TARGET_BODY), "{via_http}");
    std::thread::sleep(Duration::from_millis(300));
    assert!(server.accepted() > before, "traffic really went through the Shadowsocks server");

    let status = core.call("clash_status", &json!({})).unwrap();
    assert_eq!(status["port"].as_u64(), Some(clash as u64));
    assert!(status["proxies"].is_object());

    core.call("tick", &json!({})).unwrap();
    assert_eq!(state(&mut core)["runtime"]["connected"].as_bool(), Some(true), "tick keeps a healthy tunnel up");

    let st = core.call("disconnect", &json!({})).unwrap();
    assert_eq!(st["runtime"]["connected"].as_bool(), Some(false));
    std::thread::sleep(Duration::from_millis(300));
    assert!(socks5_get(socks, "127.0.0.1", target).is_err(), "inbound is closed after disconnect");
    cleanup(&dir);
}

#[test]
fn e2e_block_route_rejects_matching_domain() {
    if !singbox_available() {
        return;
    }
    let _serial = serial();
    let (mut core, dir) = open_core();
    let server = SsServer::start(&dir);
    let target = start_http_target();
    let (socks, _http, _clash) = configure(&mut core);
    core.call(
        "save_route",
        &json!({"route": {"enabled": true, "remark": "block-e2e", "behavior": "block", "domains": ["blocked.e2e.test"]}}),
    )
    .unwrap();
    let ids = import_links(&mut core, &[&server.link("E2E Block")]);
    core.call("connect", &json!({"id": ids[0]})).expect("connect");
    assert!(wait_port(socks, Duration::from_secs(10)));

    let ok = retry(|| socks5_get(socks, "127.0.0.1", target)).expect("allowed request");
    assert!(ok.contains(TARGET_BODY));
    let blocked = socks5_get(socks, "blocked.e2e.test", target);
    assert!(blocked.map(|b| !b.contains(TARGET_BODY)).unwrap_or(true), "blocked domain must not reach the target");

    core.call("disconnect", &json!({})).unwrap();
    cleanup(&dir);
}

#[test]
fn e2e_wrong_password_server_fails_traffic_not_connect() {
    if !singbox_available() {
        return;
    }
    let _serial = serial();
    let (mut core, dir) = open_core();
    let server = SsServer::start(&dir);
    let target = start_http_target();
    let (socks, _http, _clash) = configure(&mut core);
    let bad = format!(
        "ss://{}@127.0.0.1:{}#Bad",
        common::e2e::b64(&format!("{}:wrong-password", common::e2e::SS_METHOD)),
        server.port
    );
    let ids = import_links(&mut core, &[&bad]);
    core.call("connect", &json!({"id": ids[0]})).expect("local core still starts");
    assert!(wait_port(socks, Duration::from_secs(10)));
    let res = socks5_get(socks, "127.0.0.1", target);
    assert!(res.map(|b| !b.contains(TARGET_BODY)).unwrap_or(true), "wrong key must not deliver traffic");
    core.call("disconnect", &json!({})).unwrap();
    cleanup(&dir);
}

/// Settings edited while connected apply without a reconnect (`reload_routing`): App tunnel site
/// rules land in the running config, and turning on LAN bypass sends the loopback target direct
/// in the same sing-box process. (sing-box cannot resolve the owner of a loopback SOCKS client, so
/// the live traffic check uses LAN bypass; the per-app rule itself is covered by the builder tests.)
#[test]
fn e2e_reload_routing_applies_changes_live() {
    if !singbox_available() {
        return;
    }
    let _serial = serial();
    let (mut core, dir) = open_core();
    let server = SsServer::start(&dir);
    let target = start_http_target();
    let (socks, _http, _clash) = configure(&mut core);
    assert_eq!(core.call("reload_routing", &json!({})).unwrap_err(), "not connected");

    let ids = import_links(&mut core, &[&server.link("E2E Reload")]);
    core.call("connect", &json!({"id": ids[0]})).expect("connect");
    assert!(wait_port(socks, Duration::from_secs(10)));
    let pid = state(&mut core)["runtime"]["pid"].as_u64();
    let before = server.accepted();
    let ok = retry(|| socks5_get(socks, "127.0.0.1", target)).expect("request before the change");
    assert!(ok.contains(TARGET_BODY));
    std::thread::sleep(Duration::from_millis(300));
    assert!(server.accepted() > before, "loopback target goes through the server at first");

    for (key, value) in [
        ("bypass_lan", json!(true)),
        ("per_app_mode", json!("exclude")),
        ("per_app_text", json!("Google Chrome")),
        ("per_app_domains", json!({"Google Chrome": [{"value": "example.com", "match": "suffix", "action": "proxy"}]})),
    ] {
        core.call("set", &json!({"key": key, "value": value})).unwrap();
    }
    let st = core.call("reload_routing", &json!({})).expect("reload");
    assert_eq!(st["runtime"]["connected"].as_bool(), Some(true));
    assert_eq!(st["runtime"]["pid"].as_u64(), pid, "reload keeps the same sing-box process");
    let config = std::fs::read_to_string(dir.join("config.json")).unwrap();
    assert!(config.contains("Google Chrome") && config.contains("example.com"), "site rule in the running config: {config}");

    std::thread::sleep(Duration::from_millis(800));
    assert!(wait_port(socks, Duration::from_secs(10)), "inbound is back after the reload");
    let after = server.accepted();
    let direct = retry(|| socks5_get(socks, "127.0.0.1", target)).expect("request after the reload");
    assert!(direct.contains(TARGET_BODY));
    std::thread::sleep(Duration::from_millis(300));
    let log = std::fs::read_to_string(dir.join("core.log")).unwrap_or_default();
    assert_eq!(server.accepted(), after, "LAN bypass applied live: loopback now goes direct\n{log}");
    assert!(log.contains("SIGHUP"), "sing-box reloaded in place");

    core.call("disconnect", &json!({})).unwrap();
    cleanup(&dir);
}

/// Another program on the SOCKS port: connect fails with the stable "port already in use" error
/// naming the port (instead of sing-box's coloured bind error), and nothing is left running.
#[test]
fn e2e_connect_reports_a_port_held_by_another_program() {
    if !singbox_available() {
        eprintln!("skip: no bundled sing-box");
        return;
    }
    let _serial = serial();
    let (mut core, dir) = open_core();
    let server = SsServer::start(&dir);
    configure(&mut core);
    let squatter = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = squatter.local_addr().unwrap().port();
    core.call("set", &json!({"key": "socks_port", "value": port})).unwrap();
    let ids = import_links(&mut core, &[&server.link("E2E Busy")]);

    let err = core.call("connect", &json!({"id": ids[0]})).expect_err("port is taken");
    assert!(err.starts_with(&format!("port already in use: {port}")), "{err}");
    assert!(!err.contains('\u{1b}'), "no colour codes: {err:?}");
    let st = state(&mut core);
    assert_eq!(st["runtime"]["connected"].as_bool(), Some(false));
    assert_eq!(st["runtime"]["phase"].as_str(), Some("error"));

    // The other program quits: the same connect now works.
    drop(squatter);
    let st = core.call("connect", &json!({"id": ids[0]})).expect("connect once the port is free");
    assert_eq!(st["runtime"]["connected"].as_bool(), Some(true));
    core.call("disconnect", &json!({})).unwrap();
    cleanup(&dir);
}

/// Connecting again while connected (switching configs, or a mode change applied by reconnect)
/// stops the old engine first and the new one gets the same ports.
#[test]
fn e2e_connect_while_connected_reuses_the_ports() {
    if !singbox_available() {
        eprintln!("skip: no bundled sing-box");
        return;
    }
    let _serial = serial();
    let (mut core, dir) = open_core();
    let server = SsServer::start(&dir);
    let target = start_http_target();
    let (socks, _, _) = configure(&mut core);
    let ids = import_links(&mut core, &[&server.link("E2E A"), &server.link("E2E B")]);

    core.call("connect", &json!({"id": ids[0]})).expect("first connect");
    assert!(wait_port(socks, Duration::from_secs(10)));
    let st = core.call("connect", &json!({"id": ids[1]})).expect("switch while connected");
    assert_eq!(st["runtime"]["connected"].as_bool(), Some(true));
    assert!(wait_port(socks, Duration::from_secs(10)));
    let body = retry(|| socks5_get(socks, "127.0.0.1", target)).expect("traffic after the switch");
    assert!(body.contains(TARGET_BODY), "{body}");
    core.call("disconnect", &json!({})).unwrap();
    cleanup(&dir);
}
