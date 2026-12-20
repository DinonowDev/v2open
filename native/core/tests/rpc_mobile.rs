mod common;

use common::core_harness::{cleanup, import_links, open_core, SAMPLE_TROJAN, SAMPLE_VLESS};
use serde_json::{json, Value};
use v2core::Core;

fn config_of(reply: &Value) -> Value {
    serde_json::from_str(reply["config"].as_str().expect("config text")).expect("config json")
}

#[test]
fn mobile_config_builds_a_tun_config_without_local_listeners() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    let reply = core.call("mobile_config", &json!({"id": ids[0]})).unwrap();
    assert_eq!(reply["id"].as_str(), Some(ids[0].as_str()));
    assert_eq!(reply["profile_name"].as_str(), Some("Demo"));
    assert_eq!(reply["smart"].as_bool(), Some(false));
    let config = config_of(&reply);
    let inbounds = config["inbounds"].as_array().unwrap();
    assert_eq!(inbounds.len(), 1, "only the tun inbound: {inbounds:?}");
    assert_eq!(inbounds[0]["type"].as_str(), Some("tun"));
    assert!(config["experimental"]["clash_api"]["external_controller"].as_str().unwrap().starts_with("127.0.0.1:"));
    assert!(config["outbounds"].as_array().unwrap().iter().any(|o| o["type"].as_str() == Some("vless")));
    // sing-box logs to the core.log that `logs` reads, so the Logs page works on mobile.
    let output = config["log"]["output"].as_str().expect("log output");
    assert!(output.ends_with("core.log"), "{output}");
    std::fs::write(output, "ERROR dial tcp example.com:443: connection refused\n").unwrap();
    let logs = core.call("logs", &json!({"kind": "error"})).unwrap();
    assert!(logs["text"].as_str().unwrap().contains("connection refused"), "{logs}");
    assert_eq!(logs["exists"].as_bool(), Some(true));
    let state = core.call("state", &json!({})).unwrap();
    assert_eq!(state["settings"]["selected_id"].as_str(), Some(ids[0].as_str()));
    // The user's own SOCKS/HTTP setting is not touched: only the mobile config drops them.
    assert_ne!(state["settings"]["socks_enabled"].as_bool(), Some(false));
    cleanup(&dir);
}

#[test]
fn mobile_config_smart_uses_every_ready_profile() {
    let (mut core, dir) = open_core();
    import_links(&mut core, &[SAMPLE_VLESS, SAMPLE_TROJAN]);
    let reply = core.call("mobile_config", &json!({"smart": true})).unwrap();
    assert_eq!(reply["smart"].as_bool(), Some(true));
    assert_eq!(reply["profile_name"].as_str(), Some("Smart"));
    let config = config_of(&reply);
    let kinds: Vec<&str> = config["outbounds"].as_array().unwrap().iter().filter_map(|o| o["type"].as_str()).collect();
    assert!(kinds.contains(&"vless") && kinds.contains(&"trojan"), "{kinds:?}");
    // The service marks the session with no id: the notification, widget and Home say "Smart",
    // not the selected config.
    let st = core.call("mark_connected", &json!({})).unwrap();
    assert_eq!(st["runtime"]["profile_name"], "Smart");
    cleanup(&dir);
}

#[test]
fn mobile_config_errors() {
    let (mut core, dir) = open_core();
    let err = core.call("mobile_config", &json!({})).unwrap_err();
    assert_eq!(err, "no profile");
    // NaiveProxy runs in libbox (`with_naive_outbound`) now.
    let ids = import_links(&mut core, &["naive+https://user:pass@example.com:443#Naive", "dnstt://0000000000000000000000000000000000000000000000000000000000000000@t.example.com#DNSTT"]);
    assert_eq!(ids.len(), 2);
    let naive = core.call("mobile_config", &json!({"id": ids[0]})).unwrap();
    let config: serde_json::Value = serde_json::from_str(naive["config"].as_str().unwrap()).unwrap();
    assert!(config["outbounds"].as_array().unwrap().iter().any(|o| o["type"] == "naive"), "{config}");
    // A helper sidecar without its helper (no `tools_dir`) is still unsupported.
    let err = core.call("mobile_config", &json!({"id": ids[1]})).unwrap_err();
    assert_eq!(err, "this config type is not supported on mobile yet");
    cleanup(&dir);
}

#[test]
fn mobile_config_puts_per_app_packages_on_the_tun_inbound() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    let tun = |core: &mut Core| -> Value {
        let config = config_of(&core.call("mobile_config", &json!({"id": ids[0]})).unwrap());
        config["inbounds"].as_array().unwrap().iter().find(|i| i["type"].as_str() == Some("tun")).cloned().unwrap()
    };
    // Off (default): no package options.
    let inbound = tun(&mut core);
    assert!(inbound.get("include_package").is_none() && inbound.get("exclude_package").is_none(), "{inbound}");
    core.call("set", &json!({"key": "per_app_packages", "value": ["org.telegram.messenger", " com.example.app ", ""]})).unwrap();
    core.call("set", &json!({"key": "per_app_text", "value": "Telegram"})).unwrap();
    core.call("set", &json!({"key": "per_app_mode", "value": "include"})).unwrap();
    let config = config_of(&core.call("mobile_config", &json!({"id": ids[0]})).unwrap());
    let inbound = config["inbounds"].as_array().unwrap().iter().find(|i| i["type"].as_str() == Some("tun")).cloned().unwrap();
    assert_eq!(inbound["include_package"], json!(["com.example.app", "org.telegram.messenger"]));
    // Mac process names never reach the Android config, and the final outbound stays the proxy.
    let text = config.to_string();
    assert!(!text.contains("process_name"), "{text}");
    assert_ne!(config["route"]["final"].as_str(), Some("direct"));
    core.call("set", &json!({"key": "per_app_mode", "value": "exclude"})).unwrap();
    let inbound = tun(&mut core);
    assert_eq!(inbound["exclude_package"], json!(["com.example.app", "org.telegram.messenger"]));
    assert!(inbound.get("include_package").is_none());
    // A mode with no packages is the same as off.
    core.call("set", &json!({"key": "per_app_packages", "value": []})).unwrap();
    let inbound = tun(&mut core);
    assert!(inbound.get("exclude_package").is_none(), "{inbound}");
    cleanup(&dir);
}

#[test]
fn start_on_boot_defaults_off() {
    let (mut core, dir) = open_core();
    let state = core.call("state", &json!({})).unwrap();
    assert_eq!(state["settings"]["start_on_boot"].as_bool(), Some(false));
    // Other apps may not connect / disconnect until the user allows it.
    assert_eq!(state["settings"]["allow_automation"].as_bool(), Some(false));
    assert_eq!(state["settings"]["per_app_packages"], json!([]));
    cleanup(&dir);
}

#[test]
fn speed_test_measures_inside_the_mobile_tunnel() {
    // On the phone there is no local SOCKS/HTTP inbound; the app's own traffic is in the VPN.
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    core.call("mark_connected", &json!({"id": ids[0]})).unwrap();
    assert!(!core.speed_plan().in_tunnel, "a Mac system tunnel keeps using the local proxy");
    core.call("disconnect", &json!({})).unwrap();
    core.call("mobile_config", &json!({"id": ids[0]})).unwrap();
    assert!(!core.speed_plan().in_tunnel, "not connected yet");
    core.call("mark_connected", &json!({"id": ids[0]})).unwrap();
    let plan = core.speed_plan();
    assert!(plan.connected && plan.in_tunnel);
    cleanup(&dir);
}

#[test]
fn diagnostics_use_the_device_facts_from_the_phone() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    core.call("mobile_config", &json!({"id": ids[0]})).unwrap();
    core.call("mark_connected", &json!({"id": ids[0]})).unwrap();
    let device = json!({
        "network": "wifi", "interface": "wlan0", "gateway": "10.0.2.2",
        "ifaces": [{"name": "wlan0", "ipv4": "10.0.2.16"}, {"name": "tun0", "ipv4": "172.19.0.1"}],
        "dns_servers": ["10.0.2.3"],
        "routes": ["default via 10.0.2.2 dev wlan0"],
        "proxy": {"host": "", "port": 0, "pac": ""}
    });
    let d = core.call("diagnostics", &json!({"device": device})).unwrap();
    assert_eq!(d["network"], "wifi");
    assert_eq!(d["interface"], "wlan0");
    assert_eq!(d["gateway"], "10.0.2.2");
    assert_eq!(d["tun"]["name"], "tun0");
    assert_eq!(d["ifaces"], json!(["wlan0"]));
    assert_eq!(d["dns_servers"], json!(["10.0.2.3"]));
    assert_eq!(d["route_rows"], json!(["default via 10.0.2.2 dev wlan0"]));
    assert_eq!(d["proxy_info"]["active"], false);
    assert_eq!(d["connected"], true);
    assert_eq!(d["profile"], "Demo");
    // mobile_config leaves the running config in config.json, like the Mac tunnel.
    assert!(d["config"].as_str().unwrap().contains("\"tun\""), "live config");
    let files = d["files"].as_array().unwrap();
    let config = files.iter().find(|f| f["name"] == "config.json").unwrap();
    assert_eq!(config["exists"], true);
    cleanup(&dir);
}

#[test]
fn mobile_config_keeps_amneziawg() {
    // The phone's libbox is sing-box extended (as on the Mac), so the WireGuard `amnezia` block —
    // WARP's junk-packet noise and full AmneziaWG alike — goes into the config unchanged.
    let (mut core, dir) = open_core();
    let base = "wireguard://yAnz5TF%2BlXXJte14tji3zlMNq%2Bhd2rYUIgJBgB3fBmk%3D@example.com:51820?publickey=xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg%3D&address=10.8.1.2%2F32";
    let full = format!("{base}&jc=4&jmin=40&jmax=70&s1=15&h1=1020325451#Full");
    let ids = import_links(&mut core, &[full.as_str()]);
    let out = core.call("mobile_config", &json!({"id": ids[0]})).unwrap();
    let config: Value = serde_json::from_str(out["config"].as_str().unwrap()).unwrap();
    let wg = config["endpoints"].as_array().unwrap().iter().find(|e| e["type"] == "wireguard").expect("wireguard endpoint");
    assert_eq!(wg["amnezia"]["jc"], 4, "{wg}");
    assert_eq!(wg["amnezia"]["s1"], 15, "{wg}");
    cleanup(&dir);
}

#[test]
fn mobile_configs_pass_sing_box_extended_check() {
    // The phone's libbox and the Mac's `binaries/macos/sing-box` are the same sing-box extended
    // revision, so the Mac binary can validate what `mobile_config` hands to the phone.
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let singbox = root.join("binaries/macos/sing-box");
    if !singbox.exists() {
        return;
    }
    let (mut core, dir) = open_core();
    let links = [
        SAMPLE_VLESS,
        SAMPLE_TROJAN,
        "tuic://b1a2c3d4-1111-2222-3333-444455556666:pass@example.com:443?congestion_control=bbr&udp_relay_mode=native&alpn=h3&sni=example.com#TUIC",
        "anytls://secret@example.com:443?sni=example.com&fp=chrome#AnyTLS",
        "hysteria2://pass@example.com:443?sni=example.com#Hy2",
        "wireguard://yAnz5TF%2BlXXJte14tji3zlMNq%2Bhd2rYUIgJBgB3fBmk%3D@example.com:51820?publickey=xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg%3D&address=10.8.1.2%2F32&jc=4&jmin=40&jmax=70&s1=15&s2=68&h1=1020325451&h2=3288052141&h3=1766607858&h4=2120568120#AWG",
    ];
    let ids = import_links(&mut core, &links);
    assert_eq!(ids.len(), links.len());
    for (id, link) in ids.iter().zip(links) {
        let out = core.call("mobile_config", &json!({"id": id})).unwrap_or_else(|e| panic!("{link}: {e}"));
        let file = dir.join(format!("mobile-check-{id}.json"));
        std::fs::write(&file, out["config"].as_str().unwrap()).unwrap();
        let check = std::process::Command::new(&singbox).args(["check", "-c"]).arg(&file).output().unwrap();
        assert!(check.status.success(), "{link}\n{}", String::from_utf8_lossy(&check.stderr));
    }
    cleanup(&dir);
}

#[test]
fn mobile_config_fronts_xray_and_keeps_its_server_out_of_the_tun() {
    // Android ships xray as libxray.so and passes its path; the core runs it like the Mac's
    // `front_xray`: xray dials the server, sing-box keeps the tun and reaches xray on local SOCKS.
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let xray = root.join("binaries/macos/xray");
    if !xray.exists() {
        return;
    }
    let _serial = common::e2e::serial();
    let (mut core, dir) = open_core();
    // A TEST-NET address: nothing to resolve, nothing is dialed (no traffic is sent).
    let link = SAMPLE_VLESS.replace("@example.com:", "@192.0.2.10:");
    import_links(&mut core, &[link.as_str()]);
    let reply = core.call("mobile_config", &json!({"xray_bin": xray.to_string_lossy()})).unwrap();
    assert_eq!(reply["engine"], "xray", "{reply}");
    let config = config_of(&reply);
    let outbounds = config["outbounds"].as_array().unwrap();
    assert!(outbounds.iter().any(|o| o["type"] == "socks" && o["server"] == "127.0.0.1"), "{config}");
    assert!(!outbounds.iter().any(|o| o["type"] == "vless"), "xray dials vless, not sing-box: {config}");
    let tun = config["inbounds"].as_array().unwrap().iter().find(|i| i["type"] == "tun").unwrap().clone();
    let excluded = tun["route_exclude_address"].to_string();
    assert!(excluded.contains("192.0.2.10"), "xray's server stays outside the VPN: {tun}");
    let pids = std::fs::read_to_string(dir.join("xray.pids")).unwrap();
    let pid: i32 = pids.lines().next().unwrap().trim().parse().unwrap();
    assert!(unsafe { libc::kill(pid, 0) } == 0, "xray is running");

    core.call("disconnect", &json!({})).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    let alive = std::process::Command::new("ps").args(["-p", &pid.to_string(), "-o", "stat="]).output().unwrap();
    let stat = String::from_utf8_lossy(&alive.stdout);
    assert!(stat.trim().is_empty() || stat.contains('Z'), "disconnect stops xray: {stat}");

    // Without a binary (or on iOS) sing-box dials the profile itself.
    let reply = core.call("mobile_config", &json!({})).unwrap();
    assert_eq!(reply["engine"], "sing-box", "{reply}");
    assert!(config_of(&reply)["outbounds"].as_array().unwrap().iter().any(|o| o["type"] == "vless"));
    cleanup(&dir);
}

#[test]
fn switching_while_connected_keeps_the_old_xray_until_the_new_tunnel_is_up() {
    // A switch used to kill the running tunnel's xray before planning the new config: the old
    // tunnel was dead for the whole plan, whose probes then waited out timeouts (~18 s on a phone)
    // while the notification showed frozen speeds.
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let xray = root.join("binaries/macos/xray");
    if !xray.exists() {
        return;
    }
    let _serial = common::e2e::serial();
    let (mut core, dir) = open_core();
    let first = SAMPLE_VLESS.replace("@example.com:", "@192.0.2.10:");
    let second = SAMPLE_VLESS.replace("@example.com:", "@192.0.2.20:").replace("#", "#Second-");
    let ids = import_links(&mut core, &[first.as_str(), second.as_str()]);
    let bin = xray.to_string_lossy().to_string();
    let socks_port = |reply: &Value| config_of(reply)["outbounds"].as_array().unwrap().iter()
        .find(|o| o["type"] == "socks").map(|o| o["server_port"].as_u64().unwrap()).unwrap();
    let alive = |pid: i32| {
        let out = std::process::Command::new("ps").args(["-p", &pid.to_string(), "-o", "stat="]).output().unwrap();
        let stat = String::from_utf8_lossy(&out.stdout).trim().to_string();
        !stat.is_empty() && !stat.contains('Z')
    };
    let pids = |dir: &std::path::Path| -> Vec<i32> {
        std::fs::read_to_string(dir.join("xray.pids")).unwrap_or_default().lines().filter_map(|l| l.trim().parse().ok()).collect()
    };

    let reply = core.call("mobile_config", &json!({"id": ids[0], "xray_bin": bin})).unwrap();
    assert_eq!(socks_port(&reply), 18080);
    core.call("mark_connected", &json!({"id": ids[0]})).unwrap();
    let old = pids(&dir)[0];
    assert!(alive(old));

    // Switch: the old xray keeps serving while the new one starts on the other port range.
    let reply = core.call("mobile_config", &json!({"id": ids[1], "xray_bin": bin})).unwrap();
    assert_eq!(socks_port(&reply), 18180, "the new xray must not collide with the running one");
    assert!(alive(old), "the running tunnel keeps its xray while the switch is planned");
    let both = pids(&dir);
    assert!(both.contains(&old) && both.len() == 2, "a crash now leaves both to clean up: {both:?}");
    let new = *both.iter().find(|p| **p != old).unwrap();

    // The new tunnel is up: the old xray goes, the new one stays.
    core.call("mark_connected", &json!({"id": ids[1]})).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(!alive(old), "mark_connected stops the replaced tunnel's xray");
    assert!(alive(new));

    // The next switch goes back to the first range; a disconnect stops everything.
    let reply = core.call("mobile_config", &json!({"id": ids[0], "xray_bin": bin})).unwrap();
    assert_eq!(socks_port(&reply), 18080);
    let newest = *pids(&dir).iter().find(|p| **p != new).unwrap();
    core.call("disconnect", &json!({})).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(!alive(new) && !alive(newest), "disconnect stops the old and the new xray");

    // Not connected: a plain connect starts from the first range again.
    let reply = core.call("mobile_config", &json!({"id": ids[1], "xray_bin": bin})).unwrap();
    assert_eq!(socks_port(&reply), 18080);
    core.call("disconnect", &json!({})).unwrap();
    cleanup(&dir);
}

#[test]
fn mobile_config_turns_browser_site_rules_into_package_rules() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    let build = |core: &mut Core| config_of(&core.call("mobile_config", &json!({"id": ids[0]})).unwrap());
    let tun = |config: &Value| config["inbounds"].as_array().unwrap().iter().find(|i| i["type"] == "tun").cloned().unwrap();
    core.call("set", &json!({"key": "per_app_packages", "value": ["com.android.chrome", "org.telegram.messenger"]})).unwrap();
    core.call("set", &json!({"key": "per_app_domains", "value": {"com.android.chrome": [
        {"value": "https://www.youtube.com/watch?v=1", "action": "proxy"},
        {"value": "bank.example.com", "match": "domain", "action": "direct"},
        {"value": "ads", "match": "keyword", "action": "block"},
        {"value": "off.example.com", "action": "proxy", "enabled": false}
    ]}})).unwrap();

    // Exclude: Chrome must enter the VPN for its VPN sites, then everything else of it goes direct.
    core.call("set", &json!({"key": "per_app_mode", "value": "exclude"})).unwrap();
    let config = build(&mut core);
    assert_eq!(tun(&config)["exclude_package"], json!(["org.telegram.messenger"]));
    let rules = config["route"]["rules"].as_array().unwrap();
    assert_eq!(rules[0]["action"], "sniff");
    assert_eq!(rules[1], json!({"action": "route", "outbound": "proxy", "package_name": ["com.android.chrome"], "domain_suffix": ["www.youtube.com"]}));
    assert_eq!(rules[2], json!({"action": "route", "outbound": "direct", "package_name": ["com.android.chrome"], "domain": ["bank.example.com"]}));
    assert_eq!(rules[3], json!({"action": "reject", "package_name": ["com.android.chrome"], "domain_keyword": ["ads"]}));
    assert_eq!(rules[4], json!({"action": "route", "outbound": "direct", "package_name": ["com.android.chrome"]}));
    assert!(!config.to_string().contains("off.example.com"));

    // Include: Chrome is already in the VPN; its direct / block sites override it.
    core.call("set", &json!({"key": "per_app_mode", "value": "include"})).unwrap();
    let config = build(&mut core);
    assert_eq!(tun(&config)["include_package"], json!(["com.android.chrome", "org.telegram.messenger"]));
    let rules = config["route"]["rules"].as_array().unwrap();
    assert_eq!(rules[2]["domain"], json!(["bank.example.com"]));
    assert!(!rules.iter().any(|r| r.get("domain_suffix").is_none() && r.get("domain").is_none() && r.get("domain_keyword").is_none() && r["package_name"].is_array()));

    // Direct-only sites on an excluded app change nothing: it stays out of the VPN.
    core.call("set", &json!({"key": "per_app_mode", "value": "exclude"})).unwrap();
    core.call("set", &json!({"key": "per_app_domains", "value": {"com.android.chrome": [{"value": "example.com", "action": "direct"}]}})).unwrap();
    let config = build(&mut core);
    assert_eq!(tun(&config)["exclude_package"], json!(["com.android.chrome", "org.telegram.messenger"]));
    assert!(!config.to_string().contains("package_name"));

    // Off: site rules are ignored.
    core.call("set", &json!({"key": "per_app_mode", "value": "off"})).unwrap();
    assert!(!build(&mut core).to_string().contains("package_name"));

    // sing-box extended (the phone's libbox revision) accepts the package rules.
    let singbox = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../binaries/macos/sing-box");
    if singbox.exists() {
        core.call("set", &json!({"key": "per_app_domains", "value": {"com.android.chrome": [{"value": "youtube.com", "action": "proxy"}]}})).unwrap();
        core.call("set", &json!({"key": "per_app_mode", "value": "exclude"})).unwrap();
        let file = dir.join("site-rules.json");
        std::fs::write(&file, serde_json::to_string(&build(&mut core)).unwrap()).unwrap();
        let check = std::process::Command::new(&singbox).args(["check", "-c"]).arg(&file).output().unwrap();
        assert!(check.status.success(), "{}", String::from_utf8_lossy(&check.stderr));
    }
    cleanup(&dir);
}

#[test]
fn traffic_reports_zero_speeds_while_disconnected() {
    let (mut core, dir) = open_core();
    let data = core.call("traffic", &json!({})).expect("traffic");
    assert_eq!(data["connected"], false);
    assert_eq!(data["upload_speed"], 0);
    assert_eq!(data["download_speed"], 0);
    assert!(data["upload_total"].is_u64() && data["download_total"].is_u64());
    cleanup(&dir);
}

#[test]
fn runtime_matches_the_state_runtime_without_the_library() {
    let (mut core, dir) = open_core();
    let state = core.call("state", &json!({})).expect("state");
    let runtime = core.call("runtime", &json!({})).expect("runtime");
    // Only the runtime object: the light poll the Android app runs every second while connected.
    assert!(runtime.get("groups").is_none() && runtime.get("settings").is_none());
    assert_eq!(runtime, state["runtime"]);
    assert_eq!(runtime["connected"], false);

    core.call("mark_connected", &json!({})).expect("mark_connected");
    let runtime = core.call("runtime", &json!({})).expect("runtime");
    assert_eq!(runtime["connected"], true);
    assert_eq!(runtime["phase"], "connected");
    assert!(runtime["connected_at"].as_u64().unwrap_or(0) > 0);

    core.call("disconnect", &json!({})).expect("disconnect");
    assert_eq!(core.call("runtime", &json!({})).expect("runtime")["connected"], false);
    cleanup(&dir);
}

#[test]
fn demand_action_follows_the_on_demand_rules() {
    let (mut core, dir) = open_core();
    let ask = |core: &mut Core, kind: &str, ssid: &str| core.call("demand_action", &json!({"kind": kind, "ssid": ssid})).expect("demand_action");

    // Off: never acts.
    let off = ask(&mut core, "wifi", "home");
    assert_eq!(off["enabled"], false);
    assert!(off["action"].is_null());

    // On without rules: connects on any network, but not when there is no network.
    core.call("set", &json!({"key": "on_demand", "value": true})).expect("set");
    assert_eq!(ask(&mut core, "cellular", "")["action"], "connect");
    assert!(ask(&mut core, "", "")["action"].is_null());

    // First match wins; SSIDs compare without case; unmatched networks get null.
    let rules = "wifi,Home|office,disconnect\nwifi,*,connect\ncellular,,ignore";
    core.call("set", &json!({"key": "on_demand_text", "value": rules})).expect("set");
    assert_eq!(ask(&mut core, "wifi", "home")["action"], "disconnect");
    assert_eq!(ask(&mut core, "wifi", "cafe")["action"], "connect");
    assert_eq!(ask(&mut core, "cellular", "")["action"], "ignore");
    assert!(ask(&mut core, "ethernet", "")["action"].is_null());
    cleanup(&dir);
}

/// The Android Advanced page sets `fake_dns` and `mux_enabled`; the mobile tunnel config follows them.
#[test]
fn mobile_config_follows_fake_dns_and_mux() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_TROJAN]);
    let plain = config_of(&core.call("mobile_config", &json!({"id": ids[0]})).unwrap());
    assert!(!plain.to_string().contains("fakeip"), "fake DNS is off by default");
    assert!(plain["outbounds"].as_array().unwrap().iter().all(|o| o.get("multiplex").is_none()));

    core.call("set", &json!({"key": "fake_dns", "value": true})).unwrap();
    core.call("set", &json!({"key": "mux_enabled", "value": true})).unwrap();
    core.call("set", &json!({"key": "mux_concurrency", "value": 4})).unwrap();
    let config = config_of(&core.call("mobile_config", &json!({"id": ids[0]})).unwrap());
    let servers = config["dns"]["servers"].as_array().unwrap();
    assert!(servers.iter().any(|s| s["type"].as_str() == Some("fakeip")), "{servers:?}");
    assert_eq!(config["experimental"]["cache_file"]["store_fakeip"].as_bool(), Some(true));
    let trojan = config["outbounds"].as_array().unwrap().iter().find(|o| o["type"].as_str() == Some("trojan")).unwrap();
    assert_eq!(trojan["multiplex"]["enabled"].as_bool(), Some(true), "{trojan}");
    assert_eq!(trojan["multiplex"]["max_connections"].as_u64(), Some(4));
    cleanup(&dir);
}

/// Every app on the phone shares loopback: the Clash API must not answer without the local secret.
#[test]
fn mobile_config_protects_the_clash_api_with_a_secret() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_TROJAN]);
    let reply = core.call("mobile_config", &json!({"id": ids[0]})).unwrap();
    let config: Value = serde_json::from_str(reply["config"].as_str().unwrap()).unwrap();
    let api = &config["experimental"]["clash_api"];
    assert_eq!(api["external_controller"].as_str().unwrap().split(':').next(), Some("127.0.0.1"));
    let secret = api["secret"].as_str().unwrap_or("");
    assert!(secret.len() >= 32, "clash_api secret is missing: {secret:?}");
    // Kept in the data folder, so the app and a running tunnel agree after a restart.
    let stored = std::fs::read_to_string(dir.join("local.secret")).unwrap_or_default();
    assert!(stored.is_empty() || stored.trim() == secret, "secret differs from local.secret");
    cleanup(&dir);
}
