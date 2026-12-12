use serde_json::json;
use std::process::Command;
use v2core::{build_config, parse_link, preset};

#[test]
fn links_pass_sing_box_check() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rules_dir = root.join("assets/rulesets");
    let core = root.join("binaries/macos/sing-box");
    if !core.exists() || !rules_dir.exists() {
        return;
    }
    let vmess = format!(
        "vmess://{}",
        b64(&json!({
            "v":"2","ps":"VMess","add":"example.com","port":"443",
            "id":"b1a2c3d4-1111-2222-3333-444455556666","aid":"0","scy":"auto",
            "net":"ws","type":"none","host":"example.com","path":"/vm","tls":"tls","sni":"example.com"
        })
        .to_string())
    );
    let samples = [
        vmess,
        "vless://b1a2c3d4-1111-2222-3333-444455556666@example.com:443?encryption=none&security=reality&sni=www.microsoft.com&fp=chrome&pbk=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa&sid=ab&type=tcp&flow=xtls-rprx-vision#Demo".into(),
        "trojan://secret@example.com:443?security=tls&sni=example.com&type=ws&path=%2Ftrojan&host=example.com#Trojan".into(),
        format!("ss://{}@example.com:8388#SS", b64("chacha20-ietf-poly1305:password")),
        "hysteria2://pass@example.com:443?sni=example.com&insecure=1#HY".into(),
        "vless://b1a2c3d4-1111-2222-3333-444455556666@example.com:443?encryption=none&security=tls&sni=example.com&type=xhttp&path=%2Fxh&host=example.com&mode=stream-one#XHTTP".into(),
    ];
    let settings = json!({
        "socks_enabled": true, "socks_port": 10808, "http_enabled": true, "http_port": 10807,
        "lan_sharing": false, "clash_port": 9097, "mux_enabled": false, "sniffing": true,
        "fragment_enabled": true, "fragment_packets": "tlshello", "fragment_interval": "10-20",
        "domain_strategy": "AsIs", "apple_direct": true, "routing_enabled": true,
        "remote_dns": "https://1.1.1.1/dns-query", "domestic_dns": "223.5.5.5",
        "query_strategy": "prefer_ipv4", "dns_cache": true, "dns_split": "ir",
        "prefer_ipv6": false, "loglevel": "info", "logging_enabled": true,
        "final": "proxy", "block_udp_443": true, "bypass_lan": true, "hosts": {"example.org":"1.2.3.4"},
        "speed_endpoint": "https://www.gstatic.com/generate_204", "allow_insecure": false
    });
    let rules = preset("iran")["rules"].as_array().cloned().unwrap_or_default();
    for link in samples {
        let node = parse_link(&link).unwrap_or_else(|e| panic!("{link} {e}"));
        let config = build_config(&settings, &[node.clone()], &rules, &rules_dir, "proxy").unwrap_or_else(|e| panic!("{} {e}", node["protocol"]));
        let file = std::env::temp_dir().join("v2open-rust-check.json");
        std::fs::write(&file, serde_json::to_string(&config).unwrap()).unwrap();
        let check = Command::new(&core).args(["check", "-c"]).arg(&file).output().unwrap();
        assert!(check.status.success(), "{} {}", node["protocol"], String::from_utf8_lossy(&check.stderr));
    }
}

#[test]
fn per_app_modes_pass_sing_box_check() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rules_dir = root.join("assets/rulesets");
    let core = root.join("binaries/macos/sing-box");
    if !core.exists() || !rules_dir.exists() {
        return;
    }
    let node = parse_link("vless://b1a2c3d4-1111-2222-3333-444455556666@example.com:443?encryption=none&security=tls&sni=example.com&type=tcp#Demo").unwrap();
    let rules = preset("iran")["rules"].as_array().cloned().unwrap_or_default();
    for mode in ["off", "exclude", "include"] {
        let settings = json!({
            "socks_enabled": true, "socks_port": 10808, "http_enabled": false,
            "clash_port": 9097, "sniffing": true, "routing_enabled": true,
            "remote_dns": "https://1.1.1.1/dns-query", "domestic_dns": "223.5.5.5",
            "final": "proxy", "block_udp_443": true, "bypass_lan": true,
            "per_app_mode": mode,
            "per_app_text": "Safari\nFinder\nNotes\nGoogle Chrome\nApp (Beta) 1.0+",
            "per_app_paths": {"Google Chrome": "/Applications/Google Chrome.app", "App (Beta) 1.0+": "/Applications/App [Beta].app"},
            "per_app_domains": {
                "Google Chrome": [
                    {"value": "https://www.youtube.com/watch?v=1", "action": "proxy"},
                    {"value": "bank.example", "match": "domain", "action": "direct"},
                    {"value": "ads", "match": "keyword", "action": "block"}
                ],
                "Safari": [{"value": "*.example.com", "action": "direct"}]
            },
            // Read from `scutil --dns` on connect: an excluded browser with VPN sites keeps it for its other lookups.
            "_system_dns": ["178.22.122.101", "185.51.200.1"]
        });
        let config = build_config(&settings, &[node.clone()], &rules, &rules_dir, "tun").unwrap();
        let file = std::env::temp_dir().join(format!("v2open-per-app-{mode}.json"));
        std::fs::write(&file, serde_json::to_string(&config).unwrap()).unwrap();
        let check = Command::new(&core).args(["check", "-c"]).arg(&file).output().unwrap();
        assert!(check.status.success(), "{mode} {}", String::from_utf8_lossy(&check.stderr));
        let servers = config["dns"]["servers"].as_array().unwrap();
        let hijacks_app_dns = config["route"]["rules"].as_array().unwrap().iter().any(|r| r["action"] == "hijack-dns" && r.get("process_path_regex").is_some());
        match mode {
            "off" => assert!(!hijacks_app_dns && !servers.iter().any(|s| s["tag"] == "dns-system"), "per-app off leaves DNS alone"),
            "exclude" => {
                assert!(hijacks_app_dns, "an excluded browser with VPN sites hands its DNS to sing-box");
                assert!(servers.iter().any(|s| s["tag"] == "dns-system" && s["server"] == "178.22.122.101"));
            }
            _ => assert!(!hijacks_app_dns, "included apps already use sing-box DNS"),
        }
    }
}

fn check_settings() -> serde_json::Value {
    json!({
        "socks_enabled": true, "socks_port": 10808, "http_enabled": true, "http_port": 10807,
        "clash_port": 9097, "sniffing": true, "routing_enabled": true,
        "remote_dns": "https://1.1.1.1/dns-query", "domestic_dns": "223.5.5.5",
        "final": "proxy", "block_udp_443": true, "bypass_lan": true, "dns_split": "ir"
    })
}

fn sing_box_accepts(settings: &serde_json::Value, nodes: &[serde_json::Value], label: &str) {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rules_dir = root.join("assets/rulesets");
    let core = root.join("binaries/macos/sing-box");
    if !core.exists() || !rules_dir.exists() {
        return;
    }
    let rules = preset("iran")["rules"].as_array().cloned().unwrap_or_default();
    let config = build_config(settings, nodes, &rules, &rules_dir, "tun").unwrap_or_else(|e| panic!("{label}: {e}"));
    let file = std::env::temp_dir().join(format!("v2open-check-{}.json", label.replace(' ', "-")));
    std::fs::write(&file, serde_json::to_string_pretty(&config).unwrap()).unwrap();
    let check = Command::new(&core).args(["check", "-c"]).arg(&file).output().unwrap();
    assert!(check.status.success(), "{label}: {}\n{}", String::from_utf8_lossy(&check.stderr), serde_json::to_string_pretty(&config).unwrap());
}

fn warp_profile(wow: bool) -> serde_json::Value {
    json!({
        "protocol": "warp", "remark": "WARP", "address": "", "port": 0,
        "private_key": "yAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=",
        "local_address": "172.16.0.2/32,2606:4700:110:8691::2/128",
        "awg_jc": "4", "awg_jmin": "40", "awg_jmax": "70",
        "warp_wow": wow,
        "warp_outer": {
            "private_key": "iN9ohPHzrEPoF6DHzwJboQVMyBEYcUjUmd9SIcAro1w=",
            "local_address": "172.16.0.2/32,2606:4700:110:84c5::2/128"
        }
    })
}

#[test]
fn new_protocols_pass_sing_box_check() {
    let ech = "AEX+DQBBpQAgACB/RUc0Ho5lB2jd8oyDjsXr3kK8qhjVPiHfKY4vxnD5LQAEAAEAAQASY2xvdWRmbGFyZS1lY2guY29tAAA=";
    let links = [
        "tuic://b1a2c3d4-1111-2222-3333-444455556666:pass@example.com:443?congestion_control=bbr&udp_relay_mode=native&alpn=h3&sni=example.com&allow_insecure=1#TUIC".to_string(),
        "anytls://secret@example.com:443?sni=example.com&fp=chrome&insecure=1#AnyTLS".into(),
        format!("ss://{}@example.com:443/?plugin={}#STLS", b64("2022-blake3-aes-128-gcm:8JCsPssfgS8tiRwiMlhARg=="), "shadow-tls%3Bhost%3Dwww.microsoft.com%3Bpassword%3Dhunter2%3Bversion%3D3"),
        format!("ss://{}@example.com:8388/?plugin={}#OBFS", b64("aes-256-gcm:pw"), "obfs-local%3Bobfs%3Dhttp%3Bobfs-host%3Dbing.com"),
        format!("trojan://secret@example.com:443?security=tls&sni=example.com&ech={}#ECH", ech.replace('+', "%2B")),
        "vless://b1a2c3d4-1111-2222-3333-444455556666@example.com:443?encryption=none&security=tls&sni=example.com&type=ws&path=%2F&ech=cloudflare-ech.com%2Bhttps%3A%2F%2F1.1.1.1%2Fdns-query#ECHQ".into(),
        "hysteria2://pass@example.com:443?sni=example.com&ech=1#HYECH".into(),
        "wireguard://yAnz5TF%2BlXXJte14tji3zlMNq%2Bhd2rYUIgJBgB3fBmk%3D@1.2.3.4:51820?publickey=xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg%3D&address=10.8.1.2%2F32&reserved=1,2,3&jc=4&jmin=40&jmax=70&s1=15&s2=68&h1=1020325451&h2=3288052141&h3=1766607858&h4=2120568120&i1=%3Cb%200xc0ffee%3E%3Cr%2016%3E#AWG".into(),
    ];
    let settings = check_settings();
    for link in &links {
        let node = parse_link(link).unwrap_or_else(|e| panic!("{link} {e}"));
        sing_box_accepts(&settings, &[node.clone()], node["remark"].as_str().unwrap_or("node"));
    }
    let conf = "[Interface]\nPrivateKey = yAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=\nAddress = 10.8.1.2/32\nDNS = 1.1.1.1\nJc = 3\nJmin = 10\nJmax = 50\nS1 = 0\nS2 = 0\nH1 = 1\nH2 = 2\nH3 = 3\nH4 = 4\n\n[Peer]\nPublicKey = xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg=\nAllowedIPs = 0.0.0.0/0, ::/0\nEndpoint = 1.2.3.4:51820\nPersistentKeepalive = 25\n";
    let nodes = v2core::parse_text(conf);
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0]["awg_jc"], "3");
    sing_box_accepts(&settings, &nodes, "awg-conf");
    sing_box_accepts(&settings, &[warp_profile(false)], "warp");
    sing_box_accepts(&settings, &[warp_profile(true)], "warp-wow");
    let vless = parse_link("vless://b1a2c3d4-1111-2222-3333-444455556666@example.com:443?encryption=none&security=tls&sni=example.com&type=tcp#V").unwrap();
    let mut chained = settings.clone();
    chained["_warp_chain"] = warp_profile(true);
    sing_box_accepts(&chained, &[vless.clone()], "warp-chain");
    sing_box_accepts(&settings, &[vless, warp_profile(false), parse_link(&links[0]).unwrap()], "smart-mixed");
}

fn b64(text: &str) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in text.as_bytes().chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        out.push(T[(b0 >> 2) as usize] as char);
        out.push(T[(((b0 & 3) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(T[(((b1 & 15) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(T[(b2 & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Real traffic through the bundled sing-box (proxy mode, loopback only), with `/usr/bin/curl` as the
/// "app". Its requests must follow the per-app exclude rule (matched by executable/bundle path, not just
/// a bare process name) and the per-app domain children, which override the app-wide rule.
#[test]
fn per_app_rules_route_real_connections() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::{Duration, Instant};
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let core = root.join("binaries/macos/sing-box");
    let curl = std::path::Path::new("/usr/bin/curl");
    if !core.exists() || !curl.exists() || !cfg!(target_os = "macos") {
        return;
    }
    // sing-box finds a connection's process in the kernel socket table. macOS hides that table from
    // processes whose responsible app may not see other apps' sockets (seen with ad-hoc signed launchers,
    // such as a cargo test binary started from some hosts); then nothing can be matched, so skip.
    let table = Command::new("/usr/sbin/sysctl").args(["-b", "net.inet.tcp.pcblist_n"]).output().map(|o| o.stdout.len()).unwrap_or(0);
    if table <= 64 {
        eprintln!("skipping per_app_rules_route_real_connections: the socket table is hidden from this process tree");
        return;
    }
    let free = || TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    let target_port = target.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in target.incoming().flatten() {
            let mut stream = stream;
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
        }
    });
    // The "VPN" is a SOCKS server that is not listening, so proxied requests fail and direct ones succeed.
    let profile = json!({"protocol":"socks","address":"127.0.0.1","port": free(), "remark":"dead", "username":"", "password":"", "tls":"none", "network":"tcp"});
    // Returns the outbound sing-box chose: "direct", or "proxy" for the profile or the final fallback.
    let run = |per_app: serde_json::Value, host: &str| -> String {
        let http_port = free();
        let mut settings = json!({
            "socks_enabled": false, "http_enabled": true, "http_port": http_port,
            "clash_port": free(), "sniffing": true, "routing_enabled": false,
            "remote_dns": "223.5.5.5", "domestic_dns": "223.5.5.5", "final": "proxy",
            "bypass_lan": false, "loglevel": "debug", "logging_enabled": true,
            "hosts": {"per-app.v2open.test": "127.0.0.1"}
        });
        for (k, v) in per_app.as_object().unwrap() {
            settings[k] = v.clone();
        }
        let config = build_config(&settings, &[profile.clone()], &[], std::path::Path::new("/nonexistent-rules"), "proxy").unwrap();
        let tmp = std::env::temp_dir().join(format!("v2open-per-app-live-{}-{http_port}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let file = tmp.join("config.json");
        std::fs::write(&file, serde_json::to_string(&config).unwrap()).unwrap();
        let mut child = Command::new(&core).args(["run", "-c"]).arg(&file).current_dir(&tmp)
            .stdout(std::process::Stdio::null()).stderr(std::fs::File::create(tmp.join("log.txt")).unwrap()).spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while TcpStream::connect(("127.0.0.1", http_port)).is_err() {
            assert!(Instant::now() < deadline, "sing-box did not start");
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = Command::new(curl)
            .args(["-s", "--max-time", "3", "--noproxy", "", "-x", &format!("http://127.0.0.1:{http_port}"), &format!("http://{host}:{target_port}/")])
            .output()
            .unwrap();
        let _ = child.kill();
        let _ = child.wait();
        let log = std::fs::read_to_string(tmp.join("log.txt")).unwrap_or_default();
        if std::env::var("V2OPEN_PER_APP_LOG").is_ok() {
            eprintln!("{log}");
        }
        let _ = std::fs::remove_dir_all(&tmp);
        let chosen = log
            .lines()
            .filter(|l| l.contains("router: match[") && l.contains("=> route("))
            .last()
            .and_then(|l| l.rsplit("=> route(").next())
            .map(|rest| rest.trim_end_matches(')').to_string())
            .unwrap_or_else(|| "proxy".into());
        if chosen == "direct" { chosen } else { "proxy".into() }
    };
    let host = "per-app.v2open.test";
    assert_eq!(run(json!({"per_app_mode": "off"}), host), "proxy");
    assert_eq!(run(json!({"per_app_mode": "exclude", "per_app_text": "curl"}), host), "direct", "excluded by executable name");
    assert_eq!(run(json!({"per_app_mode": "exclude", "per_app_text": "Not Curl", "per_app_paths": {"Not Curl": "/usr/bin"}}), host), "direct", "excluded by recorded bundle path");
    assert_eq!(run(json!({"per_app_mode": "exclude", "per_app_text": "SomeOtherApp"}), host), "proxy", "other apps are not excluded");
    let child_proxy = json!({"per_app_mode": "exclude", "per_app_text": "curl", "per_app_domains": {"curl": [{"value": "v2open.test", "action": "proxy"}]}});
    assert_eq!(run(child_proxy.clone(), host), "proxy", "a proxy child overrides the app-wide exclude");
    assert_eq!(run(child_proxy, "127.0.0.1"), "direct", "other destinations still follow the exclude");
    let child_direct = json!({"per_app_mode": "include", "per_app_text": "curl", "per_app_domains": {"curl": [{"value": host, "match": "domain", "action": "direct"}]}});
    assert_eq!(run(child_direct.clone(), host), "direct", "a direct child overrides the app-wide include");
    assert_eq!(run(child_direct, "127.0.0.1"), "proxy", "other destinations of an included app use the proxy");
}
