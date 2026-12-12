//! Settings → Routing, DNS, Hosts and Xray advanced over RPC.
mod common;

use common::core_harness::{cleanup, open_core, state};
use serde_json::json;

fn route_ids(st: &serde_json::Value) -> Vec<String> {
    st["routes"].as_array().unwrap().iter().filter_map(|r| r["id"].as_str().map(String::from)).collect()
}

#[test]
fn presets_replace_routes_and_settings() {
    let (mut core, dir) = open_core();
    core.call("preset", &json!({"name": "iran"})).unwrap();
    let st = state(&mut core);
    assert_eq!(st["settings"]["routing_preset"].as_str(), Some("iran"));
    assert!(!st["routes"].as_array().unwrap().is_empty(), "iran preset ships rules");

    core.call("preset", &json!({"name": "global"})).unwrap();
    let st = state(&mut core);
    assert_eq!(st["settings"]["routing_preset"].as_str(), Some("global"));
    assert_eq!(st["settings"]["final"].as_str(), Some("proxy"));
    cleanup(&dir);
}

#[test]
fn toggle_and_delete_route() {
    let (mut core, dir) = open_core();
    core.call("save_route", &json!({"route": {"enabled": true, "remark": "r1", "behavior": "direct", "domains": ["a.test"]}})).unwrap();
    let st = state(&mut core);
    let rid = st["routes"].as_array().unwrap().iter().find(|r| r["remark"].as_str() == Some("r1")).unwrap()["id"].as_str().unwrap().to_string();

    core.call("toggle_route", &json!({"id": rid})).unwrap();
    let st = state(&mut core);
    let r = st["routes"].as_array().unwrap().iter().find(|r| r["id"].as_str() == Some(rid.as_str())).unwrap().clone();
    assert_eq!(r["enabled"].as_bool(), Some(false));
    core.call("toggle_route", &json!({"id": rid, "enabled": true})).unwrap();
    let st = state(&mut core);
    let r = st["routes"].as_array().unwrap().iter().find(|r| r["id"].as_str() == Some(rid.as_str())).unwrap().clone();
    assert_eq!(r["enabled"].as_bool(), Some(true));
    assert!(r["match"].as_str().unwrap_or("").contains("a.test"), "public route has a match summary");

    core.call("delete_route", &json!({"id": rid})).unwrap();
    assert!(!route_ids(&state(&mut core)).contains(&rid));
    cleanup(&dir);
}

#[test]
fn import_routes_replace_clears_lan_and_udp_flags() {
    let (mut core, dir) = open_core();
    core.call("save_route", &json!({"route": {"enabled": true, "remark": "old", "behavior": "direct", "domains": ["old.test"]}})).unwrap();
    core.call("import_routes", &json!({"text": "rules:\n  - DOMAIN-SUFFIX,new.test,DIRECT\n  - DOMAIN,ads.test,REJECT"})).unwrap();
    let st = state(&mut core);
    let remarks: Vec<String> = st["routes"].as_array().unwrap().iter().map(|r| r["remark"].as_str().unwrap_or("").to_string()).collect();
    assert!(!remarks.contains(&"old".to_string()), "replace import drops old rules: {remarks:?}");
    assert!(st["routes"].as_array().unwrap().len() >= 2);
    assert_eq!(st["settings"]["block_udp_443"].as_bool(), Some(false));
    assert_eq!(st["settings"]["bypass_lan"].as_bool(), Some(false));

    let err = core.call("import_routes", &json!({"text": "garbage ::"})).unwrap_err();
    assert!(!err.is_empty());
    cleanup(&dir);
}

#[test]
fn export_then_import_routes_round_trips() {
    let (mut core, dir) = open_core();
    core.call("save_route", &json!({"route": {"enabled": true, "remark": "rt", "behavior": "proxy", "domains": ["suffix:rt.test"], "ips": ["10.0.0.0/8"]}})).unwrap();
    let text = core.call("export_routes", &json!({})).unwrap()["text"].as_str().unwrap().to_string();
    assert!(text.contains("rt.test"));

    let (mut other, dir2) = open_core();
    other.call("import_routes", &json!({"text": text})).unwrap();
    let st = state(&mut other);
    let rule = st["routes"].as_array().unwrap().iter().find(|r| r["remark"].as_str() == Some("rt")).cloned().expect("imported rule");
    assert_eq!(rule["behavior"].as_str(), Some("proxy"));
    cleanup(&dir);
    cleanup(&dir2);
}

#[test]
fn delete_route_set_guards_last_and_switches_active() {
    let (mut core, dir) = open_core();
    let st = state(&mut core);
    let first = st["settings"]["active_route_set_id"].as_str().unwrap().to_string();
    let err = core.call("delete_route_set", &json!({"id": first})).unwrap_err();
    assert!(err.contains("last route set"), "{err}");

    let created = core.call("create_route_set", &json!({"name": "Temp"})).unwrap();
    let temp = created["id"].as_str().unwrap().to_string();
    core.call("select_route_set", &json!({"id": temp})).unwrap();
    core.call("delete_route_set", &json!({"id": temp})).unwrap();
    let st = state(&mut core);
    assert_eq!(st["settings"]["active_route_set_id"].as_str(), Some(first.as_str()));
    assert_eq!(st["route_sets"].as_array().unwrap().len(), 1);
    assert!(core.call("rename_route_set", &json!({"id": first, "name": " "})).unwrap_err().contains("name required"));
    cleanup(&dir);
}

#[test]
fn import_hosts_parses_lines_and_comments() {
    let (mut core, dir) = open_core();
    core.call("import_hosts", &json!({"text": "# comment\nexample.test 1.2.3.4\n\nmulti.test 5.6.7.8 9.9.9.9\nnoip.test\n"})).unwrap();
    let hosts = state(&mut core)["settings"]["hosts"].clone();
    assert_eq!(hosts["example.test"].as_str(), Some("1.2.3.4"));
    assert_eq!(hosts["multi.test"].as_str(), Some("5.6.7.8 9.9.9.9"));
    assert!(hosts.get("noip.test").is_none());
    cleanup(&dir);
}

#[test]
fn dns_items_save_activate_delete() {
    let (mut core, dir) = open_core();
    assert!(core.call("save_dns_item", &json!({"type": "udp", "server": "9.9.9.9"})).unwrap_err().contains("id is required"));
    assert!(core.call("save_dns_item", &json!({"id": "x", "type": "doh", "server": "9.9.9.9"})).unwrap_err().contains("dns type"));
    assert!(core.call("save_dns_item", &json!({"id": "x", "type": "udp", "server": " "})).unwrap_err().contains("server is required"));

    core.call(
        "save_dns_item",
        &json!({"id": "quad9", "type": "tls", "server": "dns.quad9.net", "role": "remote", "addresses_text": "9.9.9.9\n149.112.112.112"}),
    )
    .unwrap();
    let st = state(&mut core);
    let item = st["settings"]["dns_items"].as_array().unwrap().iter().find(|i| i["id"].as_str() == Some("quad9")).cloned().unwrap();
    assert_eq!(item["name"].as_str(), Some("quad9"), "name defaults to id");
    assert_eq!(item["addresses"].as_array().unwrap().len(), 2);

    core.call("set_active_dns", &json!({"role": "remote", "id": "quad9"})).unwrap();
    let st = state(&mut core);
    assert_eq!(st["settings"]["remote_dns_id"].as_str(), Some("quad9"));
    assert!(st["settings"]["remote_dns"].as_str().unwrap_or("").contains("quad9"), "legacy remote_dns synced: {}", st["settings"]["remote_dns"]);

    core.call("set_active_dns", &json!({"role": "domestic", "id": "quad9"})).unwrap();
    assert_eq!(state(&mut core)["settings"]["domestic_dns_id"].as_str(), Some("quad9"));
    assert!(core.call("set_active_dns", &json!({"role": "remote", "id": "missing"})).unwrap_err().contains("not found"));

    core.call("delete_dns_item", &json!({"id": "quad9"})).unwrap();
    let st = state(&mut core);
    assert_ne!(st["settings"]["remote_dns_id"].as_str(), Some("quad9"));
    assert_ne!(st["settings"]["domestic_dns_id"].as_str(), Some("quad9"));
    assert!(core.call("delete_dns_item", &json!({"id": "quad9"})).unwrap_err().contains("not found"));
    cleanup(&dir);
}

#[test]
fn xray_advanced_saves_only_known_keys() {
    let (mut core, dir) = open_core();
    core.call(
        "save_xray_advanced",
        &json!({"observatory_enabled": true, "probe_interval": "30s", "smart_tolerance": 80, "not_a_key": 1}),
    )
    .unwrap();
    let s = state(&mut core)["settings"].clone();
    assert_eq!(s["observatory_enabled"].as_bool(), Some(true));
    assert_eq!(s["probe_interval"].as_str(), Some("30s"));
    assert_eq!(s["smart_tolerance"].as_u64(), Some(80));
    assert!(s.get("not_a_key").is_none());
    cleanup(&dir);
}

#[test]
fn xray_balancers_validate_save_and_delete() {
    let (mut core, dir) = open_core();
    let bad = [
        (json!({"tag": "t", "selector": ["a"]}), "id is required"),
        (json!({"id": "b", "selector": ["a"]}), "tag is required"),
        (json!({"id": "b", "tag": "t", "strategy": "fastest", "selector": ["a"]}), "invalid balancer strategy"),
        (json!({"id": "b", "tag": "t", "selector": [" "]}), "selector is required"),
    ];
    for (args, msg) in bad {
        let err = core.call("save_xray_balancer", &args).unwrap_err();
        assert!(err.contains(msg), "{err} vs {msg}");
    }
    core.call("save_xray_balancer", &json!({"id": "b1", "tag": "lb", "strategy": "leastPing", "selector": ["proxy"], "default": true})).unwrap();
    core.call("save_xray_balancer", &json!({"id": "b2", "tag": "lb2", "selector": ["proxy"], "default": true})).unwrap();
    let s = state(&mut core)["settings"].clone();
    let list = s["xray_balancers"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list.iter().filter(|b| b["default"].as_bool() == Some(true)).count(), 1, "only one default balancer");
    assert_eq!(s["xray_balancer_enabled"].as_bool(), Some(true));
    assert!(core.call("save_xray_balancer", &json!({"id": "b3", "tag": "lb", "selector": ["x"]})).unwrap_err().contains("already exists"));

    core.call("delete_xray_balancer", &json!({"id": "b1"})).unwrap();
    core.call("delete_xray_balancer", &json!({"id": "b2"})).unwrap();
    assert_eq!(state(&mut core)["settings"]["xray_balancer_enabled"].as_bool(), Some(false));
    assert!(core.call("delete_xray_balancer", &json!({"id": "b2"})).unwrap_err().contains("not found"));
    cleanup(&dir);
}

#[test]
fn reload_routing_needs_a_connection() {
    let (mut core, dir) = open_core();
    assert_eq!(core.call("reload_routing", &json!({})).unwrap_err(), "not connected");
    cleanup(&dir);
}
