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

/// A standalone `.ovpn` file for other OpenVPN clients: the imported config as stored,
/// with the saved login put back as an inline `<auth-user-pass>` block when there is one.
pub fn export_file(node: &Value) -> Result<String, String> {
    let conf = config_text(node);
    if conf.trim().is_empty() {
        return Err("this OpenVPN profile has no config; import the .ovpn file again".into());
    }
    let user = node.get("username").and_then(|v| v.as_str()).unwrap_or("");
    let pass = node.get("password").and_then(|v| v.as_str()).unwrap_or("");
    let remark = node.get("remark").and_then(|v| v.as_str()).unwrap_or("").trim();
    let mut out = String::new();
    if !remark.is_empty() {
        out.push_str(&format!("# V2Open-Name: {}\n", remark.replace(['\n', '\r'], " ")));
    }
    let block = format!("<auth-user-pass>\n{user}\n{pass}\n</auth-user-pass>\n");
    let is_auth = |raw: &str| split_words(raw.trim()).first().map(|w| w.trim_start_matches("--").eq_ignore_ascii_case("auth-user-pass")).unwrap_or(false);
    // Import turns the inline block into the last `auth-user-pass` line, so put it back there:
    // re-importing the exported file then gives the same profile.
    let last_auth = if user.is_empty() { None } else { conf.lines().collect::<Vec<_>>().iter().rposition(|l| is_auth(l)) };
    for (i, raw) in conf.lines().enumerate() {
        if Some(i) == last_auth {
            out.push_str(&block);
            continue;
        }
        out.push_str(raw.trim_end());
        out.push('\n');
    }
    if !user.is_empty() && last_auth.is_none() {
        out.push_str(&block);
    }
    Ok(out)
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

const P_CONTROL_HARD_RESET_CLIENT_V2: u8 = 7;
const P_CONTROL_HARD_RESET_SERVER_V2: u8 = 8;

/// The 256-byte `OpenVPN Static key V1` inside a `<tls-auth>` / `<tls-crypt>` block.
fn static_key(body: &str) -> Option<Vec<u8>> {
    let hex: String = body
        .lines()
        .map(str::trim)
        .skip_while(|l| !l.starts_with("-----BEGIN OpenVPN Static key V1-----"))
        .skip(1)
        .take_while(|l| !l.starts_with("-----END"))
        .filter(|l| !l.starts_with('#'))
        .collect();
    if hex.len() != 512 {
        return None;
    }
    (0..256).map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()).collect()
}

fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> Vec<u8> {
    use hmac::{Hmac, Mac};
    let mut mac = <Hmac<sha2::Sha256> as Mac>::new_from_slice(key).expect("hmac key");
    parts.iter().for_each(|p| mac.update(p));
    mac.finalize().into_bytes().to_vec()
}

fn hmac_digest(digest: &str, key: &[u8], parts: &[&[u8]]) -> Option<Vec<u8>> {
    use hmac::{Hmac, Mac};
    macro_rules! run {
        ($d:ty) => {{
            let mut mac = <Hmac<$d> as Mac>::new_from_slice(key).ok()?;
            parts.iter().for_each(|p| mac.update(p));
            Some(mac.finalize().into_bytes().to_vec())
        }};
    }
    match digest.to_ascii_uppercase().replace('-', "").as_str() {
        "SHA1" => run!(sha1::Sha1),
        "SHA256" => run!(sha2::Sha256),
        "SHA384" => run!(sha2::Sha384),
        "SHA512" => run!(sha2::Sha512),
        _ => None,
    }
}

fn digest_len(digest: &str) -> Option<usize> {
    match digest.to_ascii_uppercase().replace('-', "").as_str() {
        "SHA1" => Some(20),
        "SHA256" => Some(32),
        "SHA384" => Some(48),
        "SHA512" => Some(64),
        _ => None,
    }
}

/// The client's first UDP packet (`P_CONTROL_HARD_RESET_CLIENT_V2`), wrapped like the real client
/// would for plain, `tls-auth` or `tls-crypt` configs. `None` when it cannot be built (`tls-crypt-v2`,
/// an unknown digest or a key that does not parse); the caller then falls back to ICMP.
fn hard_reset_packet(p: &Parsed, session: [u8; 8], now: u32) -> Option<Vec<u8>> {
    let op = P_CONTROL_HARD_RESET_CLIENT_V2 << 3;
    let block = |tag: &str| p.blocks.iter().find(|(t, _)| t == tag).map(|(_, b)| b.as_str());
    if block("tls-crypt-v2").is_some() || has(p, "tls-crypt-v2") {
        return None;
    }
    // ack array length 0, message packet id 0.
    let body = [0u8, 0, 0, 0, 0];
    let pid = 1u32.to_be_bytes();
    let time = now.to_be_bytes();
    if let Some(text) = block("tls-crypt") {
        use cipher::{KeyIvInit, StreamCipher};
        let key = static_key(text)?;
        // The client sends with the second half of the key (direction "inverse").
        let (cipher_key, hmac_key) = (&key[128..160], &key[192..224]);
        let mut header = vec![op];
        header.extend_from_slice(&session);
        header.extend_from_slice(&pid);
        header.extend_from_slice(&time);
        let tag = hmac_sha256(hmac_key, &[&header, &body]);
        let mut enc = body.to_vec();
        ctr::Ctr128BE::<aes::Aes256>::new_from_slices(cipher_key, &tag[..16]).ok()?.apply_keystream(&mut enc);
        let mut out = header;
        out.extend_from_slice(&tag);
        out.extend_from_slice(&enc);
        return Some(out);
    }
    if let Some(text) = block("tls-auth") {
        let key = static_key(text)?;
        let digest = first(p, "auth").and_then(|v| v.first()).map(|s| s.as_str()).unwrap_or("SHA1");
        let len = digest_len(digest)?;
        let direction = first(p, "key-direction").and_then(|v| v.first()).map(|s| s.as_str())
            .or_else(|| first(p, "tls-auth").and_then(|v| v.get(1)).map(|s| s.as_str()));
        let hmac_key = if direction == Some("1") { &key[192..192 + len] } else { &key[64..64 + len] };
        let mac = hmac_digest(digest, hmac_key, &[&pid, &time, &[op], &session, &body])?;
        let mut out = vec![op];
        out.extend_from_slice(&session);
        out.extend_from_slice(&mac);
        out.extend_from_slice(&pid);
        out.extend_from_slice(&time);
        out.extend_from_slice(&body);
        return Some(out);
    }
    let mut out = vec![op];
    out.extend_from_slice(&session);
    out.extend_from_slice(&body);
    Some(out)
}

fn is_server_reset(reply: &[u8]) -> bool {
    reply.len() >= 9 && reply[0] >> 3 == P_CONTROL_HARD_RESET_SERVER_V2
}

fn udp_socket(addr: std::net::SocketAddr, bind_index: Option<u32>) -> std::io::Result<std::net::UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let socket = Socket::new(if addr.is_ipv4() { Domain::IPV4 } else { Domain::IPV6 }, Type::DGRAM, Some(Protocol::UDP))?;
    // Pinned to the physical NIC (IP_BOUND_IF / SO_BINDTODEVICE / IP_UNICAST_IF); Android keeps
    // probes off its VPN with `protect` instead.
    if let (Some(index), false) = (bind_index, addr.ip().is_loopback()) {
        crate::platform::bind_socket_iface(&socket, addr.is_ipv4(), index)?;
    }
    // Linux without CAP_NET_RAW may already have bound the NIC's source address.
    let bound = socket.local_addr().ok().and_then(|a| a.as_socket()).map(|a| a.port() != 0 || !a.ip().is_unspecified()).unwrap_or(false);
    if !bound {
        let any: std::net::SocketAddr = if addr.is_ipv4() { "0.0.0.0:0".parse().unwrap() } else { "[::]:0".parse().unwrap() };
        socket.bind(&any.into())?;
    }
    Ok(socket.into())
}

/// Round trip of an OpenVPN UDP handshake start, trying each remote in order.
/// `None` when no probe packet can be built; `Some(None)` when no remote answered.
/// `bind_index` pins the probe to the physical interface, the path the real connection takes
/// (V2Open routes the server outside any tunnel), so another VPN's tunnel does not swallow it.
pub fn udp_probe_ms(profile: &Value, timeout: std::time::Duration, bind_index: Option<u32>) -> Option<Option<u64>> {
    use std::net::ToSocketAddrs;
    let p = parse(&config_text(profile));
    let mut session = [0u8; 8];
    getrandom::getrandom(&mut session).ok()?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as u32).unwrap_or(0);
    let packet = hard_reset_packet(&p, session, now)?;
    let mut remotes: Vec<Remote> = remotes_of(&p).into_iter().filter(|r| r.proto.starts_with("udp")).collect();
    if remotes.is_empty() {
        let host = profile["address"].as_str().unwrap_or("").to_string();
        let port = profile["port"].as_u64().unwrap_or(1194) as u16;
        remotes.push(Remote { host, port, proto: "udp".into() });
    }
    for remote in remotes {
        let Ok(addrs) = (remote.host.as_str(), remote.port).to_socket_addrs() else { continue };
        for addr in addrs {
            let Ok(sock) = udp_socket(addr, bind_index) else { continue };
            if sock.connect(addr).is_err() || sock.set_read_timeout(Some(timeout / 2)).is_err() {
                continue;
            }
            // Two tries: a single lost datagram should not read as a dead server.
            for _ in 0..2 {
                let started = std::time::Instant::now();
                if sock.send(&packet).is_err() {
                    break;
                }
                let mut buf = [0u8; 2048];
                while let Ok(n) = sock.recv(&mut buf) {
                    if is_server_reset(&buf[..n]) {
                        return Some(Some(started.elapsed().as_millis().max(1) as u64));
                    }
                }
            }
        }
    }
    Some(None)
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

/// The `openvpn-client` endpoint of sing-box (built with `with_openvpn`) for the same profile: the
/// mobile apps run OpenVPN inside libbox (userspace, no root, no second tun) instead of the Mac's
/// root `openvpn` sidecar. Only the allowlisted directives are read; routes stay with V2Open:
/// pushed routes are ignored and every connection the router sends to the endpoint goes into it.
pub fn singbox_client(profile: &Value, tag: &str) -> Result<Value, String> {
    let text = config_text(profile);
    if text.trim().is_empty() {
        return Err("this OpenVPN profile has no config; import the .ovpn file again".into());
    }
    let p = parse(&text);
    let tap = first(&p, "dev").and_then(|v| v.first()).map(|d| d.to_ascii_lowercase().starts_with("tap")).unwrap_or(false)
        || first(&p, "dev-type").and_then(|v| v.first()).map(|v| v.eq_ignore_ascii_case("tap")).unwrap_or(false);
    if tap {
        return Err("OpenVPN TAP (layer 2) configs are not supported".into());
    }
    for directive in ["tls-auth", "tls-crypt", "tls-crypt-v2", "ca", "cert", "key", "secret"] {
        if let Some(args) = first(&p, directive) {
            let file = args.first().map(|s| s.as_str()).unwrap_or("");
            if !file.is_empty() && !file.eq_ignore_ascii_case("[inline]") && !p.blocks.iter().any(|(t, _)| t == directive) {
                return Err(format!("the OpenVPN config points to the file \"{file}\" for {directive}; import the .ovpn from its folder so V2Open can include it"));
            }
        }
    }
    if first(&p, "pkcs12").is_some() || p.blocks.iter().any(|(t, _)| t == "pkcs12") {
        return Err("OpenVPN PKCS#12 (.p12) configs are not supported on mobile; use a config with inline <cert> and <key>".into());
    }
    let block = |tag: &str| p.blocks.iter().find(|(t, _)| t == tag).map(|(_, body)| body.trim().to_string());
    let arg = |key: &str, index: usize| first(&p, key).and_then(|v| v.get(index)).cloned();
    let static_key = block("secret");
    if static_key.is_none() && block("ca").is_none() && !has(&p, "peer-fingerprint") {
        return Err("the OpenVPN config has no CA certificate".into());
    }
    let mut remotes = remotes_of(&p);
    // The editor can change the server of an imported profile: the stored address wins over the file's first remote.
    let address = profile.get("address").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if !address.is_empty() && remotes.first().map(|r| r.host != address).unwrap_or(true) {
        let port = profile.get("port").and_then(|v| v.as_u64()).unwrap_or(1194).min(65535) as u16;
        let proto = profile.get("network").and_then(|v| v.as_str()).unwrap_or("udp").to_string();
        remotes.insert(0, Remote { host: address, port, proto });
    }
    if remotes.is_empty() {
        return Err("could not resolve the OpenVPN server address".into());
    }
    let network = |proto: &str| -> &'static str {
        let proto = proto.to_ascii_lowercase();
        let tcp = proto.starts_with("tcp");
        match (tcp, proto.contains('6'), proto.contains('4')) {
            (true, true, _) => "tcp6",
            (true, _, true) => "tcp4",
            (true, _, _) => "tcp",
            (false, true, _) => "udp6",
            (false, _, true) => "udp4",
            _ => "udp",
        }
    };
    let mut node = json!({
        "type": "openvpn-client",
        "tag": tag,
        "auth_retry": "none",
        // V2Open does the routing: ignore pushed routes, accept every destination sing-box hands over.
        "route_no_pull": true,
        "redirect_gateway": true,
        "redirect_gateway_flags": ["def1"],
    });
    // sing-box takes either one `server` or a `servers` list, never both.
    if remotes.len() == 1 {
        node["server"] = json!(remotes[0].host);
        node["server_port"] = json!(remotes[0].port);
        node["network"] = json!(network(&remotes[0].proto));
    } else {
        let servers: Vec<Value> = remotes.iter().map(|r| json!({"server": r.host, "server_port": r.port, "network": network(&r.proto)})).collect();
        node["servers"] = json!(servers);
        if has(&p, "remote-random") {
            node["remote_random"] = json!(true);
        }
    }
    let user = profile.get("username").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let user = if user.is_empty() { p.user.clone() } else { user };
    let pass = profile.get("password").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let pass = if pass.is_empty() { p.pass.clone() } else { pass };
    if has(&p, "auth-user-pass") && user.is_empty() {
        return Err("this OpenVPN server needs a username and password; add them in the profile editor".into());
    }
    if !user.is_empty() {
        node["username"] = json!(user);
        node["password"] = json!(pass);
    }
    let key_direction = arg("key-direction", 0).or_else(|| arg("tls-auth", 1)).or_else(|| arg("secret", 1));
    let direction = key_direction.as_deref().and_then(|d| match d {
        "0" => Some("server"),
        "1" => Some("client"),
        _ => None,
    });
    if let Some(secret) = static_key {
        node["mode"] = json!("static_key");
        node["static_key"] = json!([secret]);
        // Static-key tunnels have no server push: `ifconfig <local> <remote>` gives the addresses.
        let (Some(local), Some(peer)) = (arg("ifconfig", 0), arg("ifconfig", 1)) else {
            return Err("this static-key OpenVPN config has no ifconfig line".into());
        };
        node["address"] = json!([format!("{local}/32")]);
        node["peer_address"] = json!(peer);
        // No server push in static-key mode, so none of the pull or user/password options apply.
        if let Some(o) = node.as_object_mut() {
            for key in ["username", "password", "auth_retry", "route_no_pull", "redirect_gateway", "redirect_gateway_flags"] {
                o.remove(key);
            }
        }
        if let Some(d) = direction {
            node["key_direction"] = json!(d);
        }
    } else {
        node["mode"] = json!("tls");
        let mut tls = json!({});
        if let Some(ca) = block("ca") {
            tls["certificate"] = json!([ca]);
        }
        if let Some(cert) = block("cert") {
            let mut chain = cert;
            if let Some(extra) = block("extra-certs") {
                chain = format!("{chain}\n{extra}");
            }
            tls["client_certificate"] = json!([chain]);
        }
        if let Some(key) = block("key") {
            tls["client_key"] = json!([key]);
        }
        let fingerprints: Vec<String> = block("peer-fingerprint")
            .map(|b| b.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
            .or_else(|| first(&p, "peer-fingerprint").map(|v| v.clone()))
            .unwrap_or_default();
        if !fingerprints.is_empty() {
            tls["peer_fingerprint"] = json!(fingerprints);
        }
        if let Some(v) = arg("remote-cert-tls", 0).filter(|v| v == "server" || v == "client") {
            tls["remote_certificate_tls"] = json!(v);
        }
        if let Some(v) = arg("ns-cert-type", 0).filter(|v| v == "server" || v == "client") {
            tls["ns_certificate_type"] = json!(v);
        }
        if let Some(ku) = first(&p, "remote-cert-ku").filter(|v| !v.is_empty()) {
            tls["remote_certificate_ku"] = json!(ku);
        }
        if let Some(eku) = arg("remote-cert-eku", 0) {
            tls["remote_certificate_eku"] = json!(eku);
        }
        if let Some(name) = arg("verify-x509-name", 0) {
            tls["server_name"] = json!(name);
            let kind = arg("verify-x509-name", 1).unwrap_or_else(|| "subject".into());
            if matches!(kind.as_str(), "subject" | "name" | "name-prefix") {
                tls["server_name_type"] = json!(kind);
            }
        }
        for (key, field) in [("tls-version-min", "version_min"), ("tls-version-max", "version_max")] {
            if let Some(v) = arg(key, 0).filter(|v| matches!(v.as_str(), "1.0" | "1.1" | "1.2" | "1.3")) {
                tls[field] = json!(v);
            }
        }
        if let Some(v) = arg("tls-cert-profile", 0).filter(|v| matches!(v.as_str(), "legacy" | "preferred" | "insecure" | "suiteb")) {
            tls["certificate_profile"] = json!(v);
        }
        if let Some(v) = arg("tls-cipher", 0).and_then(|v| tls_cipher_list(&v)) {
            tls["cipher"] = json!(v);
        }
        if let Some(v) = arg("tls-groups", 0) {
            tls["groups"] = json!(v);
        }
        for (directive, kind) in [("tls-auth", "tls_auth"), ("tls-crypt", "tls_crypt"), ("tls-crypt-v2", "tls_crypt_v2")] {
            if let Some(key) = block(directive) {
                let mut wrap = json!({"type": kind, "key": [key]});
                if directive == "tls-auth" {
                    if let Some(d) = direction {
                        wrap["direction"] = json!(d);
                    }
                }
                tls["control_wrap"] = wrap;
                break;
            }
        }
        node["tls"] = tls;
    }
    let static_mode = node["mode"] == "static_key";
    if static_mode {
        // sing-box takes `cipher` (and needs `address`) only in static-key mode, the data-cipher
        // options only in TLS mode.
        if let Some(v) = arg("cipher", 0) {
            node["cipher"] = json!(v);
        }
    } else {
        let data_ciphers = arg("data-ciphers", 0).or_else(|| arg("ncp-ciphers", 0));
        if let Some(v) = data_ciphers {
            node["data_ciphers"] = json!(v.split(':').filter(|c| !c.is_empty()).collect::<Vec<_>>());
        }
        // As in OpenVPN 2.5+, a TLS config's `cipher` is the fallback for servers that do not negotiate.
        if let Some(v) = arg("data-ciphers-fallback", 0).or_else(|| arg("cipher", 0)) {
            node["data_ciphers_fallback"] = json!(v);
        }
    }
    if let Some(v) = arg("auth", 0) {
        node["auth"] = json!(v);
    }
    if has(&p, "compress") {
        let algo = arg("compress", 0).unwrap_or_else(|| "stub".into()).to_ascii_lowercase();
        if matches!(algo.as_str(), "lz4" | "lz4-v2" | "stub" | "stub-v2") {
            node["compression"] = json!(algo);
        }
    }
    if has(&p, "comp-lzo") {
        let mode = arg("comp-lzo", 0).unwrap_or_else(|| "adaptive".into()).to_ascii_lowercase();
        if matches!(mode.as_str(), "yes" | "no" | "adaptive") {
            node["compression_lzo"] = json!(mode);
        }
    }
    if let Some(v) = arg("allow-compression", 0).filter(|v| matches!(v.as_str(), "no" | "asym" | "yes")) {
        node["allow_compression"] = json!(v);
    }
    let number = |key: &str, index: usize| arg(key, index).and_then(|v| v.parse::<u64>().ok());
    if let Some(v) = number("tun-mtu", 0).filter(|v| *v >= 576) {
        node["mtu"] = json!(v);
    }
    if has(&p, "mssfix") {
        match number("mssfix", 0) {
            Some(0) => node["mss_fix_disabled"] = json!(true),
            Some(v) => node["mss_fix"] = json!(v),
            None => {}
        }
    }
    if let Some(v) = number("fragment", 0).filter(|v| *v > 0) {
        node["fragment"] = json!(v);
    }
    let (ping, restart) = match (number("keepalive", 0), number("keepalive", 1)) {
        (Some(a), Some(b)) => (Some(a), Some(b)),
        _ => (number("ping", 0), number("ping-restart", 0)),
    };
    if let Some(v) = ping.filter(|v| *v > 0) {
        node["ping_interval"] = json!(format!("{v}s"));
    }
    if let Some(v) = restart.filter(|v| *v > 0) {
        node["ping_restart"] = json!(format!("{v}s"));
    }
    match number("reneg-sec", 0) {
        Some(0) => node["renegotiate_disabled"] = json!(true),
        Some(v) => node["renegotiate_interval"] = json!(format!("{v}s")),
        None => {}
    }
    if let Some(v) = number("reneg-bytes", 0).filter(|v| *v > 0) {
        node["renegotiate_bytes"] = json!(v);
    }
    if let Some(v) = number("reneg-pkts", 0).filter(|v| *v > 0) {
        node["renegotiate_packets"] = json!(v);
    }
    if let Some(v) = number("hand-window", 0).filter(|v| *v > 0) {
        node["handshake_window"] = json!(format!("{v}s"));
    }
    if let Some(v) = number("replay-window", 0).filter(|v| *v > 0) {
        node["replay_window"] = json!(v);
    }
    if has(&p, "explicit-exit-notify") {
        node["explicit_exit_notify"] = json!(number("explicit-exit-notify", 0).unwrap_or(1));
    }
    Ok(node)
}

/// TLS 1.2 suites sing-box's OpenVPN client knows, by OpenSSL name, with OpenVPN's own (IANA)
/// spelling of each. sing-openvpn's `tls_config.go` accepts only the OpenSSL names (or Go's), so a
/// `.ovpn` with `tls-cipher TLS-ECDHE-ECDSA-WITH-AES-128-GCM-SHA256` failed to start on the phone.
const TLS_CIPHERS: &[(&str, &str)] = &[
    ("AES128-SHA", "TLS-RSA-WITH-AES-128-CBC-SHA"),
    ("AES256-SHA", "TLS-RSA-WITH-AES-256-CBC-SHA"),
    ("AES128-SHA256", "TLS-RSA-WITH-AES-128-CBC-SHA256"),
    ("AES128-GCM-SHA256", "TLS-RSA-WITH-AES-128-GCM-SHA256"),
    ("AES256-GCM-SHA384", "TLS-RSA-WITH-AES-256-GCM-SHA384"),
    ("ECDHE-ECDSA-AES128-SHA", "TLS-ECDHE-ECDSA-WITH-AES-128-CBC-SHA"),
    ("ECDHE-ECDSA-AES256-SHA", "TLS-ECDHE-ECDSA-WITH-AES-256-CBC-SHA"),
    ("ECDHE-RSA-AES128-SHA", "TLS-ECDHE-RSA-WITH-AES-128-CBC-SHA"),
    ("ECDHE-RSA-AES256-SHA", "TLS-ECDHE-RSA-WITH-AES-256-CBC-SHA"),
    ("ECDHE-ECDSA-AES128-SHA256", "TLS-ECDHE-ECDSA-WITH-AES-128-CBC-SHA256"),
    ("ECDHE-RSA-AES128-SHA256", "TLS-ECDHE-RSA-WITH-AES-128-CBC-SHA256"),
    ("ECDHE-ECDSA-AES128-GCM-SHA256", "TLS-ECDHE-ECDSA-WITH-AES-128-GCM-SHA256"),
    ("ECDHE-RSA-AES128-GCM-SHA256", "TLS-ECDHE-RSA-WITH-AES-128-GCM-SHA256"),
    ("ECDHE-ECDSA-AES256-GCM-SHA384", "TLS-ECDHE-ECDSA-WITH-AES-256-GCM-SHA384"),
    ("ECDHE-RSA-AES256-GCM-SHA384", "TLS-ECDHE-RSA-WITH-AES-256-GCM-SHA384"),
    ("ECDHE-ECDSA-CHACHA20-POLY1305", "TLS-ECDHE-ECDSA-WITH-CHACHA20-POLY1305-SHA256"),
    ("ECDHE-RSA-CHACHA20-POLY1305", "TLS-ECDHE-RSA-WITH-CHACHA20-POLY1305-SHA256"),
];

/// A `tls-cipher` list as OpenSSL names sing-box accepts: OpenVPN's IANA names (and Go's) are
/// translated, names it does not know (`DEFAULT`, `!aNULL`, TLS 1.3 suites, …) are left out like
/// OpenVPN skips them, and nothing left means sing-box's defaults (`None`).
fn tls_cipher_list(value: &str) -> Option<String> {
    let mut out: Vec<&str> = Vec::new();
    for token in value.split(':').map(str::trim).filter(|t| !t.is_empty()) {
        let wanted = token.replace('_', "-").to_ascii_uppercase();
        if let Some((openssl, _)) = TLS_CIPHERS.iter().find(|(o, iana)| *o == wanted || *iana == wanted) {
            if !out.contains(openssl) {
                out.push(openssl);
            }
        }
    }
    (!out.is_empty()).then(|| out.join(":"))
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
    fn export_file_restores_login_and_reimports() {
        let text = format!("{SAMPLE}<auth-user-pass>\nalice\ns3cret\n</auth-user-pass>\n");
        let node = parse_conf(&text, "Home VPN").unwrap();
        let out = export_file(&node).unwrap();
        assert!(out.starts_with("# V2Open-Name: Home VPN\n"));
        assert!(out.contains("<auth-user-pass>\nalice\ns3cret\n</auth-user-pass>"));
        assert_eq!(out.lines().filter(|l| l.trim() == "auth-user-pass").count(), 1, "the bare directive stays, the block returns:\n{out}");
        assert_eq!(out.matches("<auth-user-pass>").count(), 1);
        assert!(out.contains("<ca>") && out.contains("remote 5.6.7.8 443 tcp"));
        let back = parse_conf(&out, "").unwrap();
        assert_eq!(back["remark"], "Home VPN");
        assert_eq!(back["username"], "alice");
        assert_eq!(back["password"], "s3cret");
        assert_eq!(back["ovpn"], node["ovpn"]);

        // No saved login: the file keeps the plain `auth-user-pass` prompt.
        let plain = export_file(&parse_conf(SAMPLE, "x").unwrap()).unwrap();
        assert!(plain.lines().any(|l| l.trim() == "auth-user-pass"));
        assert!(!plain.contains("<auth-user-pass>"));
        assert!(export_file(&json!({"protocol": "openvpn", "ovpn": ""})).unwrap_err().contains("no config"));
    }

    fn test_key() -> (Vec<u8>, String) {
        let key: Vec<u8> = (0..=255u8).collect();
        let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
        let lines: Vec<&str> = (0..16).map(|i| &hex[i * 32..i * 32 + 32]).collect();
        (key, format!("#\n# 2048 bit OpenVPN static key\n#\n-----BEGIN OpenVPN Static key V1-----\n{}\n-----END OpenVPN Static key V1-----\n", lines.join("\n")))
    }

    #[test]
    fn hard_reset_plain_and_reply() {
        let p = parse("client\nremote 1.2.3.4 1194\n");
        let pkt = hard_reset_packet(&p, [9; 8], 0).unwrap();
        assert_eq!(pkt, [vec![7 << 3], vec![9; 8], vec![0; 5]].concat());
        assert!(is_server_reset(&[8 << 3, 1, 2, 3, 4, 5, 6, 7, 8]));
        assert!(!is_server_reset(&pkt));
        assert!(!is_server_reset(&[8 << 3]));
    }

    #[test]
    fn hard_reset_tls_crypt_decrypts_with_client_key() {
        use cipher::{KeyIvInit, StreamCipher};
        let (key, block) = test_key();
        assert_eq!(static_key(&block).unwrap(), key);
        let p = parse(&format!("client\nremote 1.2.3.4 1194\n<tls-crypt>\n{block}</tls-crypt>\n"));
        let pkt = hard_reset_packet(&p, [1; 8], 0x01020304).unwrap();
        assert_eq!(pkt.len(), 17 + 32 + 5);
        assert_eq!(pkt[0], 7 << 3);
        assert_eq!(&pkt[9..17], &[0, 0, 0, 1, 1, 2, 3, 4]);
        let (header, tag, enc) = (&pkt[..17], &pkt[17..49], &pkt[49..]);
        let mut plain = enc.to_vec();
        ctr::Ctr128BE::<aes::Aes256>::new_from_slices(&key[128..160], &tag[..16]).unwrap().apply_keystream(&mut plain);
        assert_eq!(plain, [0; 5]);
        assert_eq!(hmac_sha256(&key[192..224], &[header, &plain]), tag);
    }

    #[test]
    fn hard_reset_tls_auth_uses_direction_and_digest() {
        let (key, block) = test_key();
        let p = parse(&format!("client\nremote 1.2.3.4\nauth SHA256\nkey-direction 1\n<tls-auth>\n{block}</tls-auth>\n"));
        let pkt = hard_reset_packet(&p, [2; 8], 5).unwrap();
        assert_eq!(pkt.len(), 1 + 8 + 32 + 8 + 5);
        let (mac, rest) = (&pkt[9..41], &pkt[41..]);
        let want = hmac_digest("SHA256", &key[192..224], &[&rest[..8], &pkt[..9], &rest[8..]]).unwrap();
        assert_eq!(mac, want.as_slice());
        // No direction and default SHA1: the first key half, 20-byte HMAC.
        let p = parse(&format!("client\nremote 1.2.3.4\n<tls-auth>\n{block}</tls-auth>\n"));
        assert_eq!(hard_reset_packet(&p, [2; 8], 5).unwrap().len(), 1 + 8 + 20 + 8 + 5);
        assert!(hard_reset_packet(&parse("client\nremote x\n<tls-crypt-v2>\nAAA\n</tls-crypt-v2>\n"), [0; 8], 0).is_none());
    }

    #[test]
    fn udp_probe_hits_a_loopback_server() {
        let server = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let mut buf = [0u8; 512];
            if let Ok((n, from)) = server.recv_from(&mut buf) {
                assert_eq!(buf[0] >> 3, 7, "client hard reset");
                assert!(n >= 14);
                let _ = server.send_to(&[8 << 3, 1, 2, 3, 4, 5, 6, 7, 8, 0, 0], from);
            }
        });
        let node = parse_conf(&format!("client\nremote 127.0.0.1 {port} udp\n<ca>\nX\n</ca>\n"), "x").unwrap();
        let ms = udp_probe_ms(&node, std::time::Duration::from_secs(2), None).unwrap();
        assert!(ms.is_some(), "loopback OpenVPN reply not seen");
        // A port nobody answers on times out instead of hanging.
        let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let dead = parse_conf(&format!("client\nremote 127.0.0.1 {} udp\n<ca>\nX\n</ca>\n", silent.local_addr().unwrap().port()), "x").unwrap();
        assert_eq!(udp_probe_ms(&dead, std::time::Duration::from_millis(400), None).unwrap(), None);
    }

    /// Probes a real server: `V2OPEN_OVPN_IN=a.ovpn cargo test -p v2core --lib -- --ignored --nocapture live_udp_probe`
    #[test]
    #[ignore]
    fn live_udp_probe() {
        let Ok(input) = std::env::var("V2OPEN_OVPN_IN") else { return };
        let node = parse_conf(&std::fs::read_to_string(input).unwrap(), "live").unwrap();
        let bound = crate::platform::physical_iface().map(|n| crate::platform::iface_index(&n)).filter(|i| *i != 0);
        println!("default route: {:?}", udp_probe_ms(&node, std::time::Duration::from_millis(2500), None));
        let ms = udp_probe_ms(&node, std::time::Duration::from_millis(2500), bound);
        println!("physical interface {bound:?}: {ms:?}");
        assert!(matches!(ms, Some(Some(_))));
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

    #[test]
    fn tls_cipher_names_become_ones_the_phone_accepts() {
        use super::tls_cipher_list;
        assert_eq!(tls_cipher_list("TLS-ECDHE-ECDSA-WITH-AES-128-GCM-SHA256").as_deref(), Some("ECDHE-ECDSA-AES128-GCM-SHA256"));
        assert_eq!(
            tls_cipher_list("TLS-ECDHE-RSA-WITH-AES-256-GCM-SHA384:ECDHE-RSA-CHACHA20-POLY1305:TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384").as_deref(),
            Some("ECDHE-RSA-AES256-GCM-SHA384:ECDHE-RSA-CHACHA20-POLY1305")
        );
        assert_eq!(tls_cipher_list("DEFAULT:!aNULL:TLS-ECDHE-RSA-WITH-AES-128-CBC-SHA").as_deref(), Some("ECDHE-RSA-AES128-SHA"));
        assert_eq!(tls_cipher_list("DEFAULT:!EXP"), None, "nothing known: sing-box's defaults, not a start error");
    }
}
