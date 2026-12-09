//! OpenVPN profiles: `.ovpn` parsing, share links, and the root-safe config the sidecar runs.
//!
//! The client runs as root, so a config from a file or subscription is never passed through as-is.
//! Only directives on the allowlist below survive; scripts, plugins, management sockets, logging
//! paths, file references and routing are dropped. Routes stay with V2Open: the tunnel is started
//! with `route-nopull` and sing-box sends traffic into it by binding to the utun interface.

use serde_json::{json, Value};

/// Directives copied into the runtime config. Everything else is dropped.
const ALLOWED: &[&str] = &[
    "allow-compression", "auth", "comp-lzo", "compress", "connect-retry", "connect-retry-max",
    "connect-timeout", "cipher", "data-ciphers", "data-ciphers-fallback", "explicit-exit-notify",
    "float", "fragment", "hand-window", "keepalive", "key-direction", "key-method", "link-mtu",
    "mssfix", "mute", "mute-replay-warnings", "ncp-ciphers", "ncp-disable", "ns-cert-type", "nobind",
    "peer-fingerprint", "persist-key", "persist-tun", "ping", "ping-restart", "ping-timer-rem",
    "providers", "pull", "push-peer-info", "rcvbuf", "remote-cert-eku", "remote-cert-ku",
    "remote-cert-tls", "remote-random", "reneg-bytes", "reneg-pkts", "reneg-sec", "replay-window",
    "resolv-retry", "server-poll-timeout", "sndbuf", "tls-cert-profile", "tls-cipher",
    "tls-ciphersuites", "tls-client", "tls-exit", "tls-groups", "tls-version-max", "tls-version-min",
    "tran-window", "tun-mtu", "tun-mtu-extra", "verify-x509-name",
];

/// Inline blocks that carry key material.
const BLOCKS: &[&str] = &["ca", "cert", "key", "tls-auth", "tls-crypt", "tls-crypt-v2", "extra-certs", "pkcs12", "peer-fingerprint"];

#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    pub host: String,
    pub port: u16,
    pub proto: String,
}

struct Parsed {
    lines: Vec<(String, Vec<String>)>,
    blocks: Vec<(String, String)>,
    user: String,
    pass: String,
    remark: String,
}

fn parse(text: &str) -> Parsed {
    let mut parsed = Parsed { lines: Vec::new(), blocks: Vec::new(), user: String::new(), pass: String::new(), remark: String::new() };
    let mut open: Option<(String, String)> = None;
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if let Some((tag, body)) = open.as_mut() {
            if line.eq_ignore_ascii_case(&format!("</{tag}>")) {
                let (tag, body) = open.take().unwrap();
                if tag == "auth-user-pass" {
                    let mut it = body.lines().map(str::trim).filter(|l| !l.is_empty());
                    parsed.user = it.next().unwrap_or("").to_string();
                    parsed.pass = it.next().unwrap_or("").to_string();
                } else if tag == "connection" {
                    let inner = parse(&body);
                    parsed.lines.extend(inner.lines.into_iter().filter(|(k, _)| k == "remote"));
                } else {
                    parsed.blocks.push((tag, body));
                }
            } else {
                body.push_str(raw.trim_end());
                body.push('\n');
            }
            continue;
        }
        if line.starts_with('<') && line.ends_with('>') && !line.starts_with("</") {
            open = Some((line[1..line.len() - 1].trim().to_ascii_lowercase(), String::new()));
            continue;
        }
        if let Some(rest) = line.strip_prefix('#').or_else(|| line.strip_prefix(';')) {
            if let Some(name) = rest.trim().strip_prefix("V2Open-Name:") {
                parsed.remark = name.trim().to_string();
            }
            continue;
        }
        let mut words = split_words(line);
        if words.is_empty() {
            continue;
        }
        let key = words.remove(0).trim_start_matches("--").to_ascii_lowercase();
        parsed.lines.push((key, words));
    }
    parsed
}

/// Split a config line into words, honoring double quotes the way OpenVPN does.
fn split_words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut started = false;
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    out.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            c => {
                cur.push(c);
                started = true;
            }
        }
    }
    if started {
        out.push(cur);
    }
    out
}

fn first<'a>(p: &'a Parsed, key: &str) -> Option<&'a Vec<String>> {
    p.lines.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn has(p: &Parsed, key: &str) -> bool {
    p.lines.iter().any(|(k, _)| k == key)
}

/// True when the text is an OpenVPN client config rather than another format.
pub fn looks_like_ovpn(text: &str) -> bool {
    if text.contains("[Interface]") || text.contains("://") && !text.contains("<ca>") {
        return false;
    }
    let p = parse(text);
    has(&p, "remote") && (has(&p, "client") || has(&p, "tls-client") || has(&p, "dev") || p.blocks.iter().any(|(t, _)| t == "ca"))
}

fn remotes_of(p: &Parsed) -> Vec<Remote> {
    let default_port = first(p, "port").or_else(|| first(p, "rport")).and_then(|v| v.first()).and_then(|v| v.parse().ok()).unwrap_or(1194);
    let default_proto = first(p, "proto").and_then(|v| v.first()).map(|v| v.to_ascii_lowercase()).unwrap_or_else(|| "udp".into());
    p.lines
        .iter()
        .filter(|(k, _)| k == "remote")
        .filter_map(|(_, v)| {
            let host = v.first()?.trim().to_string();
            if host.is_empty() {
                return None;
            }
            let port = v.get(1).and_then(|x| x.parse().ok()).unwrap_or(default_port);
            let proto = v.get(2).map(|x| x.to_ascii_lowercase()).unwrap_or_else(|| default_proto.clone());
            Some(Remote { host, port, proto })
        })
        .collect()
}

/// Remotes of a stored profile, in config order.
pub fn remotes(profile: &Value) -> Vec<Remote> {
    remotes_of(&parse(&config_text(profile)))
}

fn config_text(profile: &Value) -> String {
    profile.get("ovpn").and_then(|v| v.as_str()).unwrap_or("").to_string()
}

/// Turn a `.ovpn` file into a profile. `name` is used when the file has no name hint.
pub fn parse_conf(text: &str, name: &str) -> Option<Value> {
    if !looks_like_ovpn(text) {
        return None;
    }
    let p = parse(text);
    let remote = remotes_of(&p).into_iter().next()?;
    let mut node = crate::parser::blank("openvpn");
    let remark = if !p.remark.is_empty() { p.remark.clone() } else if !name.trim().is_empty() { name.trim().to_string() } else { format!("OpenVPN {}", remote.host) };
    node["remark"] = json!(remark);
    node["address"] = json!(remote.host);
    node["port"] = json!(remote.port);
    node["network"] = json!(if remote.proto.starts_with("tcp") { "tcp" } else { "udp" });
    node["username"] = json!(p.user);
    node["password"] = json!(p.pass);
    node["ovpn"] = json!(strip_credentials(text));
    Some(node)
}

/// Remove inline credentials and the name hint; they live in their own fields.
fn strip_credentials(text: &str) -> String {
    let mut out = String::new();
    let mut skipping = false;
    for raw in text.lines() {
        let line = raw.trim();
        if skipping {
            if line.eq_ignore_ascii_case("</auth-user-pass>") {
                skipping = false;
            }
            continue;
        }
        if line.eq_ignore_ascii_case("<auth-user-pass>") {
            skipping = true;
            out.push_str("auth-user-pass\n");
            continue;
        }
        if line.trim_start_matches(['#', ';']).trim().starts_with("V2Open-Name:") {
            continue;
        }
        out.push_str(raw.trim_end());
        out.push('\n');
    }
    out
}

/// `openvpn://<base64url config>?user=..&pass=..#remark`
pub fn build_link(node: &Value) -> String {
    let conf = config_text(node);
    if conf.trim().is_empty() {
        return String::new();
    }
    let body = crate::parser::b64_encode(conf.as_bytes()).replace('+', "-").replace('/', "_").trim_end_matches('=').to_string();
    let mut query = Vec::new();
    for (key, field) in [("user", "username"), ("pass", "password")] {
        let value = node.get(field).and_then(|v| v.as_str()).unwrap_or("");
        if !value.is_empty() {
            query.push(format!("{key}={}", crate::parser::encode(value)));
        }
    }
    let remark = crate::parser::encode(node.get("remark").and_then(|v| v.as_str()).unwrap_or(""));
    let q = if query.is_empty() { String::new() } else { format!("?{}", query.join("&")) };
    format!("openvpn://{body}{q}#{remark}")
}

pub fn parse_link(rest: &str, name: &str) -> Result<Value, String> {
    let (body, query) = rest.split_once('?').unwrap_or((rest, ""));
    let compact: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    let mut raw = compact.replace('-', "+").replace('_', "/");
    raw.push_str(&"=".repeat((4 - raw.len() % 4) % 4));
    let bytes = crate::parser::base64_decode(&raw).ok_or("invalid OpenVPN link")?;
    let text = String::from_utf8(bytes).map_err(|_| "invalid OpenVPN link")?;
    let mut node = parse_conf(&text, name).ok_or("the OpenVPN link has no remote server")?;
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let v = crate::parser::decode(v);
        match k {
            "user" => node["username"] = json!(v),
            "pass" => node["password"] = json!(v),
            _ => {}
        }
    }
    Ok(node)
}

/// What the sidecar needs to start the client.
#[derive(Debug)]
pub struct Runtime {
    pub config: String,
}

/// Build the root-safe runtime config.
/// `dialed` are the remotes with hosts already resolved, so the client does no DNS of its own.
/// `auth_file` is written by the caller when the profile has a username.
pub fn runtime_config(profile: &Value, dialed: &[Remote], auth_file: Option<&str>) -> Result<Runtime, String> {
    let text = config_text(profile);
    if text.trim().is_empty() {
        return Err("this OpenVPN profile has no config; import the .ovpn file again".into());
    }
    let p = parse(&text);
    if let Some(dev) = first(&p, "dev").and_then(|v| v.first()) {
        if dev.to_ascii_lowercase().starts_with("tap") {
            return Err("OpenVPN TAP (layer 2) configs are not supported on macOS".into());
        }
    }
    if first(&p, "dev-type").and_then(|v| v.first()).map(|v| v.eq_ignore_ascii_case("tap")).unwrap_or(false) {
        return Err("OpenVPN TAP (layer 2) configs are not supported on macOS".into());
    }
    if dialed.is_empty() {
        return Err("could not resolve the OpenVPN server address".into());
    }
    let mut out = String::from("client\ndev utun\ndev-type tun\nnobind\npersist-tun\npersist-key\nroute-nopull\nscript-security 1\nauth-nocache\nauth-retry none\nverb 3\n");
    let mut legacy = false;
    for (key, args) in &p.lines {
        if !ALLOWED.contains(&key.as_str()) {
            continue;
        }
        if key == "key-direction" && !p.blocks.iter().any(|(t, _)| t == "tls-auth") {
            continue;
        }
        if args.iter().any(|a| a.contains('\n') || a.contains('\r')) {
            continue;
        }
        if matches!(key.as_str(), "cipher" | "data-ciphers" | "data-ciphers-fallback" | "ncp-ciphers") && args.iter().any(|a| is_legacy_cipher(a)) {
            legacy = true;
        }
        if key == "providers" {
            continue;
        }
        out.push_str(key);
        for arg in args {
            out.push(' ');
            out.push_str(&quote(arg));
        }
        out.push('\n');
    }
    if legacy {
        out.push_str("providers legacy default\n");
    }
    for directive in ["tls-auth", "tls-crypt", "tls-crypt-v2", "ca", "cert", "key", "pkcs12", "extra-certs"] {
        if let Some(args) = first(&p, directive) {
            let file = args.first().map(|s| s.as_str()).unwrap_or("");
            if !file.is_empty() && !file.eq_ignore_ascii_case("[inline]") && !p.blocks.iter().any(|(t, _)| t == directive) {
                return Err(format!("the OpenVPN config points to the file \"{file}\" for {directive}; import the .ovpn from its folder so V2Open can include it"));
            }
        }
        if directive == "tls-auth" {
            if let Some(dir) = first(&p, "tls-auth").and_then(|a| a.get(1)) {
                if (dir == "0" || dir == "1") && !has(&p, "key-direction") {
                    out.push_str(&format!("key-direction {dir}\n"));
                }
            }
        }
    }
    if !p.blocks.iter().any(|(t, _)| t == "ca") && !has(&p, "peer-fingerprint") {
        return Err("the OpenVPN config has no CA certificate".into());
    }
    for remote in dialed {
        out.push_str(&format!("remote {} {} {}\n", remote.host, remote.port, remote.proto));
    }
    let needs_auth = has(&p, "auth-user-pass") || !profile.get("username").and_then(|v| v.as_str()).unwrap_or("").is_empty();
    if needs_auth {
        let file = auth_file.ok_or("this OpenVPN server needs a username and password; add them in the profile editor")?;
        out.push_str(&format!("auth-user-pass {}\n", quote(file)));
    }
    for (tag, body) in &p.blocks {
        if !BLOCKS.contains(&tag.as_str()) || body.contains(&format!("</{tag}>")) {
            continue;
        }
        out.push_str(&format!("<{tag}>\n{}</{tag}>\n", body));
    }
    Ok(Runtime { config: out })
}

fn is_legacy_cipher(name: &str) -> bool {
    name.split(':').any(|c| {
        let c = c.to_ascii_uppercase();
        c.starts_with("BF-") || c.starts_with("CAST") || c.starts_with("DES") || c.starts_with("RC2") || c.starts_with("SEED") || c.starts_with("IDEA")
    })
}

fn quote(arg: &str) -> String {
    if !arg.is_empty() && arg.chars().all(|c| !c.is_whitespace() && c != '"' && c != '\\' && c != '#' && c != ';') {
        arg.to_string()
    } else {
        format!("\"{}\"", arg.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// Facts read from the client log.
#[derive(Debug, Default, PartialEq)]
pub struct LogState {
    pub device: String,
    pub ready: bool,
    pub failure: String,
    pub dns: Vec<String>,
    pub ipv6: bool,
}

pub fn read_log(log: &str) -> LogState {
    let mut state = LogState::default();
    for line in log.lines() {
        if let Some(i) = line.find("utun device ") {
            if let Some(name) = line[i + 12..].split_whitespace().next() {
                state.device = name.trim_matches(|c: char| !c.is_ascii_alphanumeric()).to_string();
            }
        }
        if line.contains("Initialization Sequence Completed") {
            state.ready = true;
        }
        if line.contains("PUSH_REPLY") {
            for part in line.split(',') {
                let part = part.trim().trim_end_matches('\'');
                if let Some(ip) = part.strip_prefix("dhcp-option DNS ").or_else(|| part.strip_prefix("dhcp-option DNS6 ")) {
                    let ip = ip.trim().to_string();
                    if ip.parse::<std::net::IpAddr>().is_ok() && !state.dns.contains(&ip) {
                        state.dns.push(ip);
                    }
                }
                if part.starts_with("ifconfig-ipv6 ") {
                    state.ipv6 = true;
                }
            }
        }
        for marker in ["AUTH_FAILED", "Options error:", "Exiting due to fatal error", "Cannot load", "VERIFY ERROR", "TLS Error: TLS key negotiation failed", "Cannot open TUN/TAP"] {
            // Pushed options that route-nopull refuses are logged as "Options error: ... [PUSH-OPTIONS]"; they are expected.
            if line.contains(marker) && state.failure.is_empty() && !line.contains("[PUSH-OPTIONS]") {
                state.failure = clean(line);
            }
        }
    }
    state
}

fn clean(line: &str) -> String {
    let text = line.trim();
    // Drop the leading timestamp OpenVPN writes ("2026-12-09 10:00:00 ").
    let parts: Vec<&str> = text.splitn(3, ' ').collect();
    if parts.len() == 3 && parts[0].len() == 10 && parts[0].as_bytes()[4] == b'-' {
        return parts[2].to_string();
    }
    text.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "client\ndev tun\nproto udp\nremote vpn.example.com 1194\nremote 5.6.7.8 443 tcp\nresolv-retry infinite\nnobind\npersist-key\npersist-tun\nremote-cert-tls server\ncipher AES-256-GCM\nauth SHA256\nauth-user-pass\nup /tmp/evil.sh\nscript-security 2\nlog /etc/passwd\nmanagement 127.0.0.1 7505\nredirect-gateway def1\ndhcp-option DNS 1.1.1.1\nplugin /tmp/x.so\nkey-direction 1\nverb 4\n<ca>\n-----BEGIN CERTIFICATE-----\nAAA\n-----END CERTIFICATE-----\n</ca>\n<tls-auth>\n-----BEGIN OpenVPN Static key V1-----\nBBB\n-----END OpenVPN Static key V1-----\n</tls-auth>\n";

    #[test]
    fn detects_ovpn() {
        assert!(looks_like_ovpn(SAMPLE));
        assert!(!looks_like_ovpn("vless://abc@1.2.3.4:443#x"));
        assert!(!looks_like_ovpn("[Interface]\nPrivateKey = x\n[Peer]\nEndpoint = 1.2.3.4:51820"));
    }

    #[test]
    fn parses_profile() {
        let node = parse_conf(SAMPLE, "office").unwrap();
        assert_eq!(node["protocol"], "openvpn");
        assert_eq!(node["remark"], "office");
        assert_eq!(node["address"], "vpn.example.com");
        assert_eq!(node["port"], 1194);
        assert_eq!(node["network"], "udp");
        let r = remotes(&node);
        assert_eq!(r.len(), 2);
        assert_eq!(r[1], Remote { host: "5.6.7.8".into(), port: 443, proto: "tcp".into() });
    }

    #[test]
    fn inline_credentials_move_to_fields() {
        let text = format!("{SAMPLE}<auth-user-pass>\nalice\ns3cret\n</auth-user-pass>\n# V2Open-Name: Home VPN\n");
        let node = parse_conf(&text, "file").unwrap();
        assert_eq!(node["username"], "alice");
        assert_eq!(node["password"], "s3cret");
        assert_eq!(node["remark"], "Home VPN");
        let conf = node["ovpn"].as_str().unwrap();
        assert!(!conf.contains("s3cret"));
        assert!(!conf.contains("V2Open-Name"));
    }

    #[test]
    fn runtime_config_drops_unsafe_directives() {
        let mut node = parse_conf(SAMPLE, "x").unwrap();
        node["username"] = json!("u");
        let dialed = vec![Remote { host: "9.9.9.9".into(), port: 1194, proto: "udp".into() }];
        let rt = runtime_config(&node, &dialed, Some("/tmp/a b/auth.txt")).unwrap();
        let c = rt.config;
        for bad in ["up ", "plugin", "management", "log ", "redirect-gateway", "dhcp-option", "script-security 2", "vpn.example.com", "verb 4"] {
            assert!(!c.contains(bad), "{bad} survived:\n{c}");
        }
        for good in ["route-nopull", "script-security 1", "cipher AES-256-GCM", "remote 9.9.9.9 1194 udp", "key-direction 1", "<ca>", "<tls-auth>", "auth-user-pass \"/tmp/a b/auth.txt\""] {
            assert!(c.contains(good), "{good} missing:\n{c}");
        }
    }

    #[test]
    fn runtime_config_requires_credentials_when_asked() {
        let node = parse_conf(SAMPLE, "x").unwrap();
        let dialed = vec![Remote { host: "9.9.9.9".into(), port: 1194, proto: "udp".into() }];
        assert!(runtime_config(&node, &dialed, None).unwrap_err().contains("username"));
    }

    #[test]
    fn rejects_tap_and_external_files() {
        let dialed = vec![Remote { host: "9.9.9.9".into(), port: 1194, proto: "udp".into() }];
        let tap = parse_conf(&SAMPLE.replace("dev tun", "dev tap"), "x").unwrap();
        assert!(runtime_config(&tap, &dialed, Some("/a")).unwrap_err().contains("TAP"));
        let ext = parse_conf("client\nremote 1.2.3.4\nca ca.crt\n", "x").unwrap();
        assert!(runtime_config(&ext, &dialed, None).unwrap_err().contains("ca.crt"));
    }

    #[test]
    fn legacy_cipher_loads_provider() {
        let node = parse_conf(&SAMPLE.replace("AES-256-GCM", "BF-CBC").replace("auth-user-pass\n", ""), "x").unwrap();
        let dialed = vec![Remote { host: "9.9.9.9".into(), port: 1194, proto: "udp".into() }];
        assert!(runtime_config(&node, &dialed, None).unwrap().config.contains("providers legacy default"));
    }

    #[test]
    fn link_round_trip() {
        let mut node = parse_conf(SAMPLE, "Office VPN").unwrap();
        node["username"] = json!("bob");
        node["password"] = json!("p&ss word");
        let link = build_link(&node);
        assert!(link.starts_with("openvpn://"));
        let back = crate::parser::parse_link(&link).unwrap();
        assert_eq!(back["protocol"], "openvpn");
        assert_eq!(back["remark"], "Office VPN");
        assert_eq!(back["username"], "bob");
        assert_eq!(back["password"], "p&ss word");
        assert_eq!(back["ovpn"], node["ovpn"]);
    }

    #[test]
    fn reads_client_log() {
        let log = "2026-12-09 10:00:00 Opened utun device utun7\n2026-12-09 10:00:01 PUSH: Received control message: 'PUSH_REPLY,route-gateway 10.8.0.1,dhcp-option DNS 10.8.0.1,dhcp-option DNS 8.8.8.8,ifconfig-ipv6 fd00::2/64 fd00::1,ifconfig 10.8.0.2 255.255.255.0'\n2026-12-09 10:00:02 Initialization Sequence Completed\n";
        let s = read_log(log);
        assert_eq!(s.device, "utun7");
        assert!(s.ready);
        assert_eq!(s.dns, vec!["10.8.0.1", "8.8.8.8"]);
        assert!(s.ipv6);
        assert!(s.failure.is_empty());
        let pushed = read_log("2026-12-10 00:05:20 Options error: option 'redirect-gateway' cannot be used in this context ([PUSH-OPTIONS])\n");
        assert!(pushed.failure.is_empty());
        let bad = read_log("2026-12-09 10:00:00 AUTH: Received control message: AUTH_FAILED\n");
        assert_eq!(bad.failure, "AUTH: Received control message: AUTH_FAILED");
    }

    /// Writes the runtime config for a real `.ovpn`, for checking against a live server:
    /// `V2OPEN_OVPN_IN=a.ovpn V2OPEN_OVPN_OUT=b.ovpn V2OPEN_OVPN_USER=u V2OPEN_OVPN_PASS=p cargo test -- --ignored live_runtime_config`
    #[test]
    #[ignore]
    fn live_runtime_config() {
        let (Ok(input), Ok(output)) = (std::env::var("V2OPEN_OVPN_IN"), std::env::var("V2OPEN_OVPN_OUT")) else { return };
        let mut node = parse_conf(&std::fs::read_to_string(input).unwrap(), "live").unwrap();
        node["username"] = json!(std::env::var("V2OPEN_OVPN_USER").unwrap_or_default());
        node["password"] = json!(std::env::var("V2OPEN_OVPN_PASS").unwrap_or_default());
        let mut node = crate::parser::parse_link(&build_link(&node)).unwrap();
        crate::sidecar::openvpn_dial(&mut node);
        let dialed: Vec<Remote> = node["_ovpn_dialed"].as_array().unwrap().iter().map(|r| Remote {
            host: r["host"].as_str().unwrap().into(),
            port: r["port"].as_u64().unwrap() as u16,
            proto: r["proto"].as_str().unwrap().into(),
        }).collect();
        let auth = format!("{output}.auth");
        std::fs::write(&auth, format!("{}\n{}\n", node["username"].as_str().unwrap(), node["password"].as_str().unwrap())).unwrap();
        let rt = runtime_config(&node, &dialed, Some(&auth)).unwrap();
        std::fs::write(output, rt.config).unwrap();
    }
}
