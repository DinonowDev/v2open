//! Mobile OpenVPN and sidecars: `mobile_config` turns an OpenVPN profile into sing-box's userspace
//! `openvpn-client` endpoint (libbox built `with_openvpn`), and the sidecar protocols into local
//! SOCKS profiles whose servers stay out of the tun.
//!
//! The E2E test runs the endpoint the phone gets against a real `openvpn-server` endpoint of the
//! same sing-box extended on loopback (certificates in `tests/fixtures/openvpn`), with the tun
//! inbound swapped for a SOCKS one: no root, no internet. Skips when `binaries/macos/sing-box` is missing.
mod common;

use common::core_harness::{cleanup, import_links, open_core, state, workspace_root, SAMPLE_VLESS};
use common::e2e::{free_port, retry, serial, singbox_bin, socks5_get, start_http_target, wait_port, TARGET_BODY};
use serde_json::{json, Value};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use v2core::Core;

const ERR_UNSUPPORTED: &str = "this config type is not supported on mobile yet";

fn fixture(name: &str) -> String {
    std::fs::read_to_string(workspace_root().join("native/core/tests/fixtures/openvpn").join(name)).unwrap()
}

/// A client `.ovpn` with inline CA, client certificate and key, and tls-auth (key-direction 1).
fn client_ovpn(port: u16, extra: &str) -> String {
    format!(
        "client\ndev tun\nproto udp\nremote 127.0.0.1 {port}\nremote-cert-tls server\nkey-direction 1\ncipher AES-256-GCM\nauth SHA256\nkeepalive 10 60\n{extra}<ca>\n{}</ca>\n<cert>\n{}</cert>\n<key>\n{}</key>\n<tls-auth>\n{}</tls-auth>\n",
        fixture("ca.crt"),
        fixture("client.crt"),
        fixture("client.key"),
        fixture("ta.key"),
    )
}

fn import(core: &mut Core, text: &str) -> String {
    core.call("import", &json!({"text": text})).unwrap();
    let st = state(core);
    let group = st["groups"].as_array().unwrap().iter().find(|g| g["kind"] == "openvpn").expect("openvpn group").clone();
    group["profiles"].as_array().unwrap().last().unwrap()["id"].as_str().unwrap().to_string()
}

fn config_of(reply: &Value) -> Value {
    serde_json::from_str(reply["config"].as_str().unwrap()).unwrap()
}

fn endpoint(config: &Value) -> Value {
    config["endpoints"].as_array().and_then(|e| e.iter().find(|e| e["type"] == "openvpn-client")).cloned().unwrap_or_else(|| panic!("no openvpn-client endpoint: {config}"))
}

fn sing_box_check(dir: &Path, name: &str, config: &Value) {
    let file = dir.join(format!("{name}.json"));
    std::fs::write(&file, config.to_string()).unwrap();
    let check = Command::new(singbox_bin()).args(["check", "-c"]).arg(&file).output().unwrap();
    assert!(check.status.success(), "{name}: {}\n{config}", String::from_utf8_lossy(&check.stderr));
}

struct Proc(Child);
impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn run(dir: &Path, name: &str, config: &Value) -> Proc {
    let file = dir.join(format!("{name}.json"));
    std::fs::write(&file, config.to_string()).unwrap();
    let child = Command::new(singbox_bin()).args(["run", "-c"]).arg(&file).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    Proc(child)
}

fn free_udp_port() -> u16 {
    std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

#[test]
fn openvpn_profile_becomes_a_libbox_endpoint() {
    if !singbox_bin().exists() {
        return;
    }
    let (mut core, dir) = open_core();
    // OpenVPN's own spelling of a suite, as `.ovpn` files from OpenVPN Access Server carry it:
    // sing-box's client accepts only the OpenSSL name and refused to start with it.
    let id = import(&mut core, &client_ovpn(1194, "tls-cipher TLS-ECDHE-ECDSA-WITH-AES-128-GCM-SHA256:DEFAULT\n"));
    let reply = core.call("mobile_config", &json!({"id": id})).unwrap();
    let config = config_of(&reply);
    let ep = endpoint(&config);
    assert_eq!(ep["mode"], "tls");
    assert_eq!(ep["server"], "127.0.0.1");
    assert_eq!(ep["server_port"], 1194);
    assert_eq!(ep["network"], "udp");
    assert_eq!(ep["route_no_pull"], true, "V2Open does the routing");
    assert!(ep.get("cipher").is_none(), "TLS mode: cipher is only the fallback");
    assert_eq!(ep["data_ciphers_fallback"], "AES-256-GCM");
    assert_eq!(ep["auth"], "SHA256");
    assert_eq!(ep["ping_interval"], "10s");
    assert_eq!(ep["ping_restart"], "60s");
    assert_eq!(ep["tls"]["remote_certificate_tls"], "server");
    assert_eq!(ep["tls"]["cipher"], "ECDHE-ECDSA-AES128-GCM-SHA256");
    assert_eq!(ep["tls"]["control_wrap"]["type"], "tls_auth");
    assert_eq!(ep["tls"]["control_wrap"]["direction"], "client");
    assert!(ep["tls"]["certificate"][0].as_str().unwrap().contains("BEGIN CERTIFICATE"));
    assert!(ep["tls"]["client_key"][0].as_str().unwrap().contains("PRIVATE KEY"));
    assert!(!config["outbounds"].as_array().unwrap().iter().any(|o| o["type"] == "openvpn"));
    sing_box_check(&dir, "ovpn-tls", &config);
    cleanup(&dir);
}

#[test]
fn openvpn_static_key_user_pass_and_remotes() {
    if !singbox_bin().exists() {
        return;
    }
    let (mut core, dir) = open_core();
    let text = format!(
        "client\ndev tun\nremote a.example.com 1194 udp\nremote b.example.com 443 tcp\nremote-random\nauth-user-pass\n<auth-user-pass>\nalice\ns3cret\n</auth-user-pass>\n<ca>\n{}</ca>\n",
        fixture("ca.crt")
    );
    let id = import(&mut core, &text);
    let ep = endpoint(&config_of(&core.call("mobile_config", &json!({"id": id})).unwrap()));
    assert_eq!(ep["username"], "alice");
    assert_eq!(ep["password"], "s3cret");
    assert_eq!(ep["remote_random"], true);
    let servers = ep["servers"].as_array().unwrap();
    assert_eq!(servers.len(), 2, "{ep}");
    assert_eq!(servers[1]["server"], "b.example.com");
    assert_eq!(servers[1]["network"], "tcp");

    let static_text = format!("dev tun\nremote 127.0.0.1 1194\nifconfig 10.9.0.2 10.9.0.1\ncipher AES-256-CBC\n<secret>\n{}</secret>\nkey-direction 1\n", fixture("ta.key"));
    let id = import(&mut core, &static_text);
    let config = config_of(&core.call("mobile_config", &json!({"id": id})).unwrap());
    let ep = endpoint(&config);
    assert_eq!(ep["mode"], "static_key");
    assert_eq!(ep["key_direction"], "client");
    assert_eq!(ep["address"], json!(["10.9.0.2/32"]));
    assert_eq!(ep["peer_address"], "10.9.0.1");
    assert_eq!(ep["cipher"], "AES-256-CBC", "static-key mode keeps cipher");
    assert!(ep.get("tls").is_none());
    sing_box_check(&dir, "ovpn-static", &config);
    cleanup(&dir);
}

#[test]
fn openvpn_mobile_errors() {
    let (mut core, dir) = open_core();
    let cases = [
        ("client\ndev tap\nremote 127.0.0.1 1194\n<ca>\nX\n</ca>\n", "TAP"),
        ("client\ndev tun\nremote 127.0.0.1 1194\nca ca.crt\n", "points to the file \"ca.crt\""),
        ("client\ndev tun\nremote 127.0.0.1 1194\nremote-cert-tls server\n", "no CA certificate"),
        ("client\ndev tun\nremote 127.0.0.1 1194\nauth-user-pass\n<ca>\nX\n</ca>\n", "needs a username and password"),
        ("dev tun\nremote 127.0.0.1 1194\n<secret>\nX\n</secret>\n", "no ifconfig line"),
    ];
    for (text, error) in cases {
        let id = import(&mut core, text);
        let err = core.call("mobile_config", &json!({"id": id})).unwrap_err();
        assert!(err.contains(error), "{text:?}: {err}");
    }
    cleanup(&dir);
}

#[test]
fn e2e_openvpn_endpoint_carries_traffic() {
    if !singbox_bin().exists() {
        return;
    }
    let _serial = serial();
    let (mut core, dir) = open_core();
    let target = start_http_target();
    let vpn_port = free_udp_port();
    let server = json!({
        "log": {"level": "info", "output": dir.join("ovpn-server.log").display().to_string()},
        "endpoints": [{
            "type": "openvpn-server", "tag": "ovpn-in", "listen": "127.0.0.1", "listen_port": vpn_port,
            "network": "udp", "mode": "tls", "address": ["10.88.0.1/24"], "topology": "subnet",
            "data_ciphers": ["AES-256-GCM"], "auth": "SHA256",
            "tls": {
                "certificate": [fixture("server.crt")], "key": [fixture("server.key")],
                "client_certificate": [fixture("ca.crt")], "verify_client_certificate": "require",
                "control_wrap": {"type": "tls_auth", "key": [fixture("ta.key")], "direction": "server"}
            }
        }],
        "outbounds": [{"type": "direct", "tag": "direct"}],
        // The client dials the server's tunnel address; the server hands that to the loopback target.
        "route": {"rules": [{"ip_cidr": ["10.88.0.1/32"], "action": "route-options", "override_address": "127.0.0.1"}], "final": "direct"}
    });
    let _server = run(&dir, "ovpn-server", &server);
    std::thread::sleep(Duration::from_millis(800));

    let id = import(&mut core, &client_ovpn(vpn_port, "tls-cipher TLS-ECDHE-ECDSA-WITH-AES-128-GCM-SHA256\n"));
    let mut config = config_of(&core.call("mobile_config", &json!({"id": id})).unwrap());
    let tag = endpoint(&config)["tag"].as_str().unwrap().to_string();
    // The phone's config with its tun swapped for a SOCKS inbound, and everything sent to the endpoint.
    let socks = free_port();
    config["inbounds"] = json!([{"type": "socks", "tag": "socks-in", "listen": "127.0.0.1", "listen_port": socks}]);
    config["route"]["rules"] = json!([]);
    config["route"]["final"] = json!(tag);
    for key in ["rule_set", "default_domain_resolver", "auto_detect_interface"] {
        config["route"].as_object_mut().unwrap().remove(key);
    }
    config["log"] = json!({"level": "info", "output": dir.join("ovpn-client.log").display().to_string()});
    config.as_object_mut().unwrap().remove("dns");
    config.as_object_mut().unwrap().remove("experimental");
    let _client = run(&dir, "ovpn-client", &config);
    if !wait_port(socks, Duration::from_secs(10)) {
        let file = dir.join("ovpn-client.json");
        let check = Command::new(singbox_bin()).args(["check", "-c"]).arg(&file).output().unwrap();
        panic!("client SOCKS port: {}\n{}", String::from_utf8_lossy(&check.stderr), std::fs::read_to_string(dir.join("ovpn-client.log")).unwrap_or_default());
    }

    let body = retry(|| socks5_get(socks, "10.88.0.1", target)).unwrap_or_else(|e| {
        panic!(
            "{e}\nserver log:\n{}\nclient log:\n{}",
            std::fs::read_to_string(dir.join("ovpn-server.log")).unwrap_or_default(),
            std::fs::read_to_string(dir.join("ovpn-client.log")).unwrap_or_default()
        )
    });
    assert!(body.contains(TARGET_BODY), "{body}");
    let server_log = std::fs::read_to_string(dir.join("ovpn-server.log")).unwrap_or_default();
    assert!(server_log.contains("inbound connection"), "the request came out of the server:\n{server_log}");
    cleanup(&dir);
}

#[test]
fn ssr_runs_as_a_local_socks_bridge_outside_the_tun() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &["ssr://192.0.2.10:8388:origin:aes-256-cfb:plain:cGFzcw/?remarks=U1NS"]);
    let config = config_of(&core.call("mobile_config", &json!({"id": ids[0]})).unwrap());
    let outbounds = config["outbounds"].as_array().unwrap();
    let socks = outbounds.iter().find(|o| o["type"] == "socks").unwrap_or_else(|| panic!("socks bridge: {config}"));
    assert_eq!(socks["server"], "127.0.0.1");
    let tun = config["inbounds"].as_array().unwrap().iter().find(|i| i["type"] == "tun").unwrap();
    let excluded = tun["route_exclude_address"].to_string();
    assert!(excluded.contains("192.0.2.10"), "the SSR server leaves the VPN: {excluded}");
    core.call("disconnect", &json!({})).ok();
    cleanup(&dir);
}

#[test]
fn helper_sidecars_need_the_app_helpers() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &["dnstt://0000000000000000000000000000000000000000000000000000000000000000@t.example.com#DNSTT", SAMPLE_VLESS]);
    assert_eq!(ids.len(), 2);
    let err = core.call("mobile_config", &json!({"id": ids[0]})).unwrap_err();
    assert_eq!(err, ERR_UNSUPPORTED);
    // An empty helper folder is the same as none.
    let tools = dir.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    let err = core.call("mobile_config", &json!({"id": ids[0], "tools_dir": tools.to_str().unwrap()})).unwrap_err();
    assert_eq!(err, ERR_UNSUPPORTED);
    // Smart leaves the helper profile out instead of failing.
    let smart = core.call("mobile_config", &json!({"smart": true})).unwrap();
    assert!(config_of(&smart)["outbounds"].as_array().unwrap().iter().any(|o| o["type"] == "vless"));
    cleanup(&dir);
}

#[test]
fn e2e_openvpn_static_key_over_tcp() {
    if !singbox_bin().exists() {
        return;
    }
    let _serial = serial();
    let (mut core, dir) = open_core();
    let target = start_http_target();
    let vpn_port = free_port();
    let server = json!({
        "log": {"level": "info", "output": dir.join("ovpn-static-server.log").display().to_string()},
        "endpoints": [{
            "type": "openvpn-server", "tag": "ovpn-in", "listen": "127.0.0.1", "listen_port": vpn_port,
            "network": "tcp", "mode": "static_key", "address": ["10.89.0.1/32"], "peer_address": "10.89.0.2",
            "static_key": [fixture("ta.key")], "key_direction": "server", "cipher": "AES-256-CBC", "auth": "SHA256"
        }],
        "outbounds": [{"type": "direct", "tag": "direct"}],
        "route": {"rules": [{"ip_cidr": ["10.89.0.1/32"], "action": "route-options", "override_address": "127.0.0.1"}], "final": "direct"}
    });
    let _server = run(&dir, "ovpn-static-server", &server);
    assert!(wait_port(vpn_port, Duration::from_secs(10)), "server port");

    let text = format!(
        "dev tun\nproto tcp-client\nremote 127.0.0.1 {vpn_port}\nifconfig 10.89.0.2 10.89.0.1\ncipher AES-256-CBC\nauth SHA256\nkey-direction 1\n<secret>\n{}</secret>\n",
        fixture("ta.key")
    );
    let id = import(&mut core, &text);
    let mut config = config_of(&core.call("mobile_config", &json!({"id": id})).unwrap());
    let ep = endpoint(&config);
    assert_eq!(ep["network"], "tcp");
    let tag = ep["tag"].as_str().unwrap().to_string();
    let socks = free_port();
    config["inbounds"] = json!([{"type": "socks", "tag": "socks-in", "listen": "127.0.0.1", "listen_port": socks}]);
    config["route"] = json!({"final": tag});
    config["log"] = json!({"level": "info", "output": dir.join("ovpn-static-client.log").display().to_string()});
    config.as_object_mut().unwrap().remove("dns");
    config.as_object_mut().unwrap().remove("experimental");
    let _client = run(&dir, "ovpn-static-client", &config);
    assert!(wait_port(socks, Duration::from_secs(10)), "client SOCKS port");
    let body = retry(|| socks5_get(socks, "10.89.0.1", target)).unwrap_or_else(|e| {
        panic!(
            "{e}\nserver log:\n{}\nclient log:\n{}",
            std::fs::read_to_string(dir.join("ovpn-static-server.log")).unwrap_or_default(),
            std::fs::read_to_string(dir.join("ovpn-static-client.log")).unwrap_or_default()
        )
    });
    assert!(body.contains(TARGET_BODY), "{body}");
    cleanup(&dir);
}

/// A stand-in for `libdnstt.so`: listens on the local address dnstt is told to serve (its last argument).
fn fake_dnstt(tools: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let script = "#!/bin/sh\nfor last; do :; done\nexec python3 -c 'import socket,sys,time\ns=socket.socket()\ns.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1)\ns.bind((\"127.0.0.1\",int(sys.argv[1].rsplit(\":\",1)[1])))\ns.listen()\ntime.sleep(120)' \"$last\"\n";
    let path = tools.join("libdnstt.so");
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn alive(pid: u32) -> bool {
    Command::new("kill").args(["-0", &pid.to_string()]).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

#[test]
fn dnstt_helper_runs_from_the_app_folder_and_stops_on_reconnect() {
    if Command::new("python3").arg("--version").output().is_err() {
        return;
    }
    let (mut core, dir) = open_core();
    let tools = dir.join("native-libs");
    std::fs::create_dir_all(&tools).unwrap();
    fake_dnstt(&tools);
    let ids = import_links(&mut core, &["dnstt://0000000000000000000000000000000000000000000000000000000000000000@t.example.com?dns=9.9.9.9#DNSTT", SAMPLE_VLESS]);
    let args = json!({"id": ids[0], "tools_dir": tools.to_str().unwrap()});
    let config = config_of(&core.call("mobile_config", &args).unwrap());
    let socks = config["outbounds"].as_array().unwrap().iter().find(|o| o["type"] == "socks").cloned().unwrap_or_else(|| panic!("socks bridge: {config}"));
    assert_eq!(socks["server"], "127.0.0.1");
    let port = socks["server_port"].as_u64().unwrap() as u16;
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok(), "the helper listens on the bridge port");
    let tun = config["inbounds"].as_array().unwrap().iter().find(|i| i["type"] == "tun").unwrap();
    assert!(tun["route_exclude_address"].to_string().contains("9.9.9.9"), "the resolver dnstt dials leaves the VPN: {tun}");

    // The helper's pid is remembered (so a crashed app can reap it) and a reconnect stops it.
    let pids = std::fs::read_to_string(dir.join("xray.pids")).unwrap_or_default();
    let pid: u32 = pids.lines().filter_map(|l| l.trim().parse().ok()).last().unwrap_or_else(|| panic!("pids: {pids:?}"));
    assert!(alive(pid));
    core.call("mobile_config", &json!({"id": ids[1]})).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(!alive(pid), "reconnect stops the old helper");
    cleanup(&dir);
}
