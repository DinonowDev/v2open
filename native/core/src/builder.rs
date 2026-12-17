use crate::parser::{parse_link, split_host_port};
use serde_json::{json, Value};
use std::path::Path;

pub use crate::routing::preset;

fn s(v: &Value, key: &str) -> String {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

pub fn build_config(settings: &Value, profiles: &[Value], rules: &[Value], rules_dir: &Path, mode: &str) -> Result<Value, String> {
    assemble(settings, profiles, rules, rules_dir, mode, false)
}

pub fn build_pipe(settings: &Value, profiles: &[Value], rules: &[Value], rules_dir: &Path, mode: &str) -> Result<Value, String> {
    assemble(settings, profiles, rules, rules_dir, mode, true)
}

pub fn exclude_tunnel_addresses(config: &mut Value, ips: &[String]) {
    if ips.is_empty() {
        return;
    }
    let Some(inbounds) = config.get_mut("inbounds").and_then(|v| v.as_array_mut()) else { return };
    for inbound in inbounds {
        if inbound.get("type").and_then(|v| v.as_str()) != Some("tun") {
            continue;
        }
        let mut list = inbound.get("route_exclude_address").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        for ip in ips {
            let ip = ip.trim();
            if ip.is_empty() {
                continue;
            }
            let cidr = if ip.contains('/') {
                ip.to_string()
            } else if ip.contains(':') {
                format!("{ip}/128")
            } else {
                format!("{ip}/32")
            };
            let value = Value::String(cidr);
            if !list.contains(&value) {
                list.push(value);
            }
        }
        inbound["route_exclude_address"] = Value::Array(list);
    }
}

fn assemble(settings: &Value, profiles: &[Value], rules: &[Value], rules_dir: &Path, mode: &str, pipe: bool) -> Result<Value, String> {
    if profiles.is_empty() {
        return Err("no profile".into());
    }
    let mut outbounds = Vec::new();
    let mut endpoints = Vec::new();
    let mut tags: Vec<(String, String)> = Vec::new();
    for (i, profile) in profiles.iter().enumerate() {
        let produced = materialize(profile, &format!("p{i}"), settings)?;
        for (kind, tag, node) in &produced {
            if kind == "endpoint" {
                endpoints.push(node.clone());
            } else {
                outbounds.push(node.clone());
            }
            let _ = tag;
        }
        let last = produced.last().unwrap();
        tags.push((last.0.clone(), last.1.clone()));
    }
    let mut final_tag = if profiles.len() > 1 {
        let proxy_tags: Vec<String> = tags.iter().map(|(_, t)| t.clone()).collect();
        if proxy_tags.is_empty() {
            return Err("smart connect needs proxy profiles".into());
        }
        outbounds.push(json!({
            "type": "urltest",
            "tag": "auto",
            "outbounds": proxy_tags,
            "url": settings["probe_url"].as_str().filter(|s| !s.is_empty()).unwrap_or_else(|| settings["speed_endpoint"].as_str().unwrap_or("https://www.gstatic.com/generate_204")),
            "interval": settings["smart_interval"].as_str().unwrap_or("1m"),
            "tolerance": settings["smart_tolerance"].as_u64().unwrap_or(50)
        }));
        "auto".to_string()
    } else {
        tags[0].1.clone()
    };
    if let Some(chain) = settings.get("_warp_chain").filter(|v| v.is_object()) {
        let mut pieces = warp(chain, "warp")?;
        if let Some(first) = pieces.first_mut() {
            first.2["detour"] = json!(final_tag);
        }
        final_tag = pieces.last().map(|p| p.1.clone()).unwrap_or(final_tag);
        endpoints.extend(pieces.into_iter().map(|p| p.2));
    }
    outbounds.push(json!({"type":"direct","tag":"direct"}));
    outbounds.push(json!({"type":"block","tag":"block"}));
    for outbound in &mut outbounds {
        let kind = outbound["type"].as_str().unwrap_or("");
        if !matches!(kind, "direct" | "block" | "urltest") && outbound.get("domain_resolver").is_none() {
            outbound["domain_resolver"] = json!("dns-direct");
        }
    }
    let listen = if settings["lan_sharing"].as_bool().unwrap_or(false) { "0.0.0.0" } else { "127.0.0.1" };
    let bind_iface = settings["lan_iface"].as_str().unwrap_or("").trim().to_string();
    let mut inbounds = Vec::new();
    if mode == "tun" {
        let mut tun = json!({
            "type": "tun",
            "tag": "tun-in",
            "address": ["172.19.0.1/30"],
            "mtu": settings["mtu"].as_u64().unwrap_or(1500),
            "auto_route": true,
            "strict_route": settings["kill_switch"].as_bool().unwrap_or(false) || settings["enforce_routes"].as_bool().unwrap_or(false),
            "stack": "gvisor"
        });
        if !settings["include_local"].as_bool().unwrap_or(false) {
            tun["route_exclude_address"] = json!(["10.0.0.0/8","172.16.0.0/12","192.168.0.0/16","127.0.0.0/8","169.254.0.0/16","fc00::/7","fe80::/10"]);
        }
        inbounds.push(tun);
    }
    if settings["socks_enabled"].as_bool().unwrap_or(true) {
        let mut socks = json!({"type":"socks","tag":"socks-in","listen":listen,"listen_port": settings["socks_port"].as_u64().unwrap_or(10808)});
        if !bind_iface.is_empty() {
            socks["bind_interface"] = json!(bind_iface);
        }
        inbounds.push(socks);
    }
    if settings["http_enabled"].as_bool().unwrap_or(true) {
        let mut http = json!({"type":"http","tag":"http-in","listen":listen,"listen_port": settings["http_port"].as_u64().unwrap_or(10807)});
        if !bind_iface.is_empty() {
            http["bind_interface"] = json!(bind_iface);
        }
        inbounds.push(http);
    }
    let dns = dns(settings, rules_dir);
    let (route_rules, rule_sets) = route(settings, rules, rules_dir, mode, pipe)?;
    let mut experimental = json!({"clash_api": {"external_controller": format!("127.0.0.1:{}", settings["clash_port"].as_u64().unwrap_or(9097)), "secret": crate::local_auth::secret()}});
    if settings["fake_dns"].as_bool().unwrap_or(false) {
        experimental["cache_file"] = json!({"enabled": true, "path": rules_dir.join("fakeip.cache").to_string_lossy(), "store_fakeip": true});
    }
    let mut config = json!({
        "log": {"level": if settings["logging_enabled"].as_bool().unwrap_or(true) { level(settings) } else { "error" }, "timestamp": true},
        "dns": dns,
        "inbounds": inbounds,
        "outbounds": outbounds,
        "route": {
            "rules": route_rules,
            "rule_set": rule_sets,
            "final": final_tag,
            "auto_detect_interface": true,
            "default_domain_resolver": {"server":"dns-direct","strategy": strategy(settings)}
        },
        "experimental": experimental
    });
    if !endpoints.is_empty() {
        config["endpoints"] = Value::Array(endpoints);
    }
    rewrite(&mut config, &final_tag);
    if settings["per_app_mode"].as_str() == Some("include") && !process_names(settings).is_empty() {
        config["route"]["final"] = json!("direct");
    }
    Ok(config)
}

fn process_names(settings: &Value) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(arr) = settings["per_app_list"].as_array() {
        names.extend(arr.iter().filter_map(|v| v.as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()));
    }
    names.extend(settings["per_app_text"].as_str().unwrap_or("").lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
    names.sort();
    names.dedup();
    names
}

/// Looks up `key` in a settings object without caring about case (the UI keys these by process name).
fn lookup_ci<'a>(map: &'a Value, key: &str) -> Option<&'a Value> {
    let obj = map.as_object()?;
    obj.get(key).or_else(|| obj.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v))
}

fn regex_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        if "\\.+*?()|[]{}^$#&-~".contains(ch) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Extra processes that carry an app's traffic but live outside its bundle.
fn process_aliases(name: &str) -> &'static [&'static str] {
    match name.to_ascii_lowercase().as_str() {
        // Safari's network requests are made by the shared WebKit networking service.
        "safari" => &["com.apple.WebKit.Networking"],
        _ => &[],
    }
}

/// `process_path_regex` patterns for one selected app. macOS apps rarely open sockets from their main
/// executable: Chrome, Edge, Brave and Electron apps use "<Name> Helper" processes inside the bundle,
/// so matching only `process_name` misses them. These patterns match the executable itself, anything
/// inside `<Name>.app/`, anything inside the bundle path the UI recorded, and known out-of-bundle helpers.
fn app_path_patterns(name: &str, settings: &Value) -> Vec<String> {
    let esc = regex_escape(name);
    let mut out = vec![format!("(?i)/{esc}$"), format!("(?i)/{esc}\\.app/")];
    if let Some(path) = lookup_ci(&settings["per_app_paths"], name).and_then(|v| v.as_str()) {
        let path = path.trim().trim_end_matches('/');
        if path.starts_with('/') && path.len() > 1 {
            out.push(format!("^{}/", regex_escape(path)));
        }
    }
    for alias in process_aliases(name) {
        out.push(format!("/{}$", regex_escape(alias)));
    }
    out.dedup();
    out
}

fn process_path_patterns(settings: &Value, names: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in names {
        for pattern in app_path_patterns(name, settings) {
            if !out.contains(&pattern) {
                out.push(pattern);
            }
        }
    }
    out
}

/// Turns what a user typed ("https://www.YouTube.com/watch?v=1", "*.example.com", "example.com:443")
/// into the bare host sing-box matches on. Paths and queries are dropped: HTTPS hides them from the router.
pub fn normalize_domain(raw: &str) -> String {
    let mut text = raw.trim().to_ascii_lowercase();
    if let Some(index) = text.find("://") {
        text = text[index + 3..].to_string();
    }
    let host_end = text.find(['/', '?', '#']).unwrap_or(text.len());
    text.truncate(host_end);
    if let Some(at) = text.rfind('@') {
        text = text[at + 1..].to_string();
    }
    if let Some(colon) = text.rfind(':') {
        if text[colon + 1..].chars().all(|c| c.is_ascii_digit()) && !text[..colon].contains(':') {
            text.truncate(colon);
        }
    }
    text.trim_start_matches("*.").trim_start_matches('.').trim_end_matches('.').to_string()
}

/// Route rules for per-app domain lists (browser "children"): each rule ANDs the app's process
/// patterns with its domains, so only that app's requests to those domains are steered.
/// They run before the app-wide include/exclude rule, which is what lets a child override its parent.
fn app_domain_rules(settings: &Value, names: &[String]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for name in names {
        let Some(entries) = lookup_ci(&settings["per_app_domains"], name).and_then(|v| v.as_array()) else { continue };
        out.extend(site_rules(entries, "process_path_regex", json!(app_path_patterns(name, settings))));
    }
    out
}

/// Adds each site rule's service to it: a site the user set (chatgpt.com → VPN) also covers the
/// other domains of the smallest `geosite.dat` group that lists it (openai.com, oaistatic.com, …),
/// so pages that load from a CDN or API domain work too. The added entries go after all of the
/// user's own, so an explicit entry for one of them still wins. A group that the user's sites pull
/// both ways (chatgpt.com → VPN, openai.com → Direct) is ambiguous and adds nothing.
/// Returns `per_app_domains` as built.
pub fn with_related_sites(per_app_domains: &Value, groups: &[crate::geosite::Group]) -> Value {
    let Some(apps) = per_app_domains.as_object() else { return per_app_domains.clone() };
    let mut out = serde_json::Map::new();
    for (app, entries) in apps {
        let Some(list) = entries.as_array() else {
            out.insert(app.clone(), entries.clone());
            continue;
        };
        let mut seen: std::collections::HashSet<String> = list
            .iter()
            .map(|e| normalize_domain(e["value"].as_str().unwrap_or("")))
            .collect();
        // Each service group the user's sites belong to, with the actions they give it.
        let mut pulled: Vec<(&crate::geosite::Group, Vec<&str>)> = Vec::new();
        for entry in list {
            if entry["enabled"].as_bool() == Some(false) || !matches!(entry["match"].as_str().unwrap_or("suffix"), "suffix" | "domain" | "full") {
                continue;
            }
            let action = match entry["action"].as_str().unwrap_or("proxy") {
                "direct" => "direct",
                "block" => "block",
                _ => "proxy",
            };
            let host = normalize_domain(entry["value"].as_str().unwrap_or(""));
            let Some(group) = crate::geosite::service_group(groups, &host) else { continue };
            match pulled.iter_mut().find(|(g, _)| g.code == group.code) {
                Some((_, actions)) if !actions.contains(&action) => actions.push(action),
                Some(_) => {}
                None => pulled.push((group, vec![action])),
            }
        }
        let mut related = Vec::new();
        for (group, actions) in pulled {
            let [action] = actions.as_slice() else { continue };
            for item in &group.entries {
                if seen.insert(item.value.clone()) {
                    related.push(json!({
                        "value": item.value,
                        "match": item.kind.as_setting(),
                        "action": action,
                        "related": group.code
                    }));
                }
            }
        }
        let mut merged = list.clone();
        merged.extend(related);
        out.insert(app.clone(), Value::Array(merged));
    }
    Value::Object(out)
}

/// Apps in the list that send at least one site through the VPN (`per_app_domains` entry with
/// action `proxy`).
fn apps_with_vpn_sites(settings: &Value, names: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|name| {
            lookup_ci(&settings["per_app_domains"], name)
                .and_then(|v| v.as_array())
                .map(|entries| {
                    entries.iter().any(|e| {
                        e["enabled"].as_bool() != Some(false)
                            && e["action"].as_str().unwrap_or("proxy") == "proxy"
                            && !normalize_domain(e["value"].as_str().unwrap_or("")).is_empty()
                    })
                })
                .unwrap_or(false)
        })
        .cloned()
        .collect()
}

/// DNS rules for site rules: a site that goes through the VPN must also be resolved through it.
/// An excluded browser asks the system's DNS itself, and a filtering resolver (Shecan and the
/// like) answers a blocked or sanctioned site with its own server's IP. The connection then went
/// through the VPN to that IP and failed: the router only uses the sniffed name to pick the
/// rule, not to dial. Sites set to VPN resolve with `dns-remote`, sites set to Direct with
/// `direct_server`.
fn app_site_dns_rules(settings: &Value, names: &[String], direct_server: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for name in names {
        let Some(entries) = lookup_ci(&settings["per_app_domains"], name).and_then(|v| v.as_array()) else { continue };
        for mut rule in site_rules(entries, "process_path_regex", json!(app_path_patterns(name, settings))) {
            let server = match rule["outbound"].as_str() {
                Some("proxy") => "dns-remote",
                Some("direct") => direct_server,
                _ => continue,
            };
            let obj = rule.as_object_mut().unwrap();
            obj.remove("outbound");
            obj.insert("server".into(), json!(server));
            out.push(rule);
        }
    }
    out
}

/// The system's own DNS (`_system_dns`, read with `scutil --dns` when connecting) as a direct
/// `dns-system` server, so an excluded app keeps the resolver it would use without the VPN.
/// Loopback and the tunnel's own addresses are skipped.
fn system_dns_server(settings: &Value) -> Option<Value> {
    let ip = settings["_system_dns"].as_array()?.iter().filter_map(|v| v.as_str()).find_map(|raw| {
        let ip: std::net::IpAddr = raw.trim().parse().ok()?;
        let tunnel = match ip {
            std::net::IpAddr::V4(v4) => v4.octets()[..3] == [172, 19, 0],
            std::net::IpAddr::V6(v6) => v6.segments()[0] == 0xfdfe,
        };
        (!ip.is_loopback() && !ip.is_unspecified() && !tunnel).then(|| ip.to_string())
    })?;
    Some(json!({"type":"udp","tag":"dns-system","server": ip,"server_port":53}))
}

/// One app's site rules (`per_app_domains` entries) as route rules matched by `key: matcher`:
/// `process_path_regex` on the Mac, `package_name` on Android. Neighbouring entries with the same
/// action share a rule; `block` becomes `reject`.
pub(crate) fn site_rules(entries: &[Value], key: &str, matcher: Value) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut last_action = "";
    for entry in entries {
        if entry["enabled"].as_bool() == Some(false) {
            continue;
        }
        let raw = entry["value"].as_str().unwrap_or("");
        // Regex entries come from a service group (`with_related_sites`), not from what a user typed.
        let value = if entry["match"].as_str() == Some("regex") { raw.trim().to_string() } else { normalize_domain(raw) };
        if value.is_empty() {
            continue;
        }
        let action = match entry["action"].as_str().unwrap_or("proxy") {
            "direct" => "direct",
            "block" => "block",
            _ => "proxy",
        };
        let field = match entry["match"].as_str().unwrap_or("suffix") {
            "domain" | "full" => "domain",
            "keyword" => "domain_keyword",
            "regex" => "domain_regex",
            _ => "domain_suffix",
        };
        if action != last_action {
            let mut rule = if action == "block" {
                json!({"action": "reject"})
            } else {
                json!({"action": "route", "outbound": action})
            };
            rule[key] = matcher.clone();
            out.push(rule);
            last_action = action;
        }
        let rule = out.last_mut().unwrap();
        let list = rule.as_object_mut().unwrap().entry(field).or_insert_with(|| json!([]));
        if let Some(items) = list.as_array_mut() {
            if !items.iter().any(|v| v == &json!(value)) {
                items.push(json!(value));
            }
        }
    }
    out
}

fn level(settings: &Value) -> &'static str {
    match settings["loglevel"].as_str().unwrap_or("info") {
        "none" | "error" => "error",
        "warning" | "warn" => "warn",
        "debug" => "debug",
        _ => "info",
    }
}

fn rewrite(config: &mut Value, tag: &str) {
    if let Some(rules) = config["route"]["rules"].as_array_mut() {
        for rule in rules {
            if rule["outbound"].as_str() == Some("proxy") {
                rule["outbound"] = json!(tag);
            }
        }
    }
    if config["route"]["final"].as_str() == Some("proxy") {
        config["route"]["final"] = json!(tag);
    }
    if let Some(servers) = config["dns"]["servers"].as_array_mut() {
        for server in servers {
            if server["detour"].as_str() == Some("proxy") {
                server["detour"] = json!(tag);
            }
        }
    }
}

fn num(v: &Value, key: &str) -> u64 {
    match &v[key] {
        Value::Number(n) => n.as_u64().unwrap_or(0),
        Value::String(text) => text.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

fn truthy(v: &Value, key: &str) -> bool {
    match &v[key] {
        Value::Bool(b) => *b,
        Value::String(text) => matches!(text.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"),
        Value::Number(n) => n.as_u64().unwrap_or(0) > 0,
        _ => false,
    }
}

fn expand(profile: &Value, tag: &str, settings: &Value) -> Result<Vec<(String, String, Value)>, String> {
    let protocol = s(profile, "protocol");
    if protocol == "warp" {
        return warp(profile, tag);
    }
    if protocol == "shadowsocks" && !s(profile, "shadowtls_version").is_empty() {
        let wrap_tag = format!("{tag}t");
        let wrap = shadowtls(profile, &wrap_tag, settings);
        let (kind, mut inner) = node(profile, tag, settings)?;
        if let Some(obj) = inner.as_object_mut() {
            obj.remove("server");
            obj.remove("server_port");
            obj.remove("domain_resolver");
        }
        inner["detour"] = json!(wrap_tag);
        return Ok(vec![("outbound".into(), wrap_tag, wrap), (kind, tag.to_string(), inner)]);
    }
    let (kind, node) = node(profile, tag, settings)?;
    Ok(vec![(kind, tag.to_string(), node)])
}

fn materialize(profile: &Value, prefix: &str, settings: &Value) -> Result<Vec<(String, String, Value)>, String> {
    if s(profile, "protocol") != "chain" {
        return expand(profile, prefix, settings);
    }
    let mut hops = Vec::new();
    for hop in profile["chain"].as_array().cloned().unwrap_or_default() {
        if let Some(link) = hop.as_str() {
            hops.push(parse_link(link)?);
        } else if hop["protocol"].as_str().unwrap_or("").is_empty() {
            if let Some(link) = hop["link"].as_str() {
                hops.push(parse_link(link)?);
            }
        } else {
            hops.push(hop);
        }
    }
    if hops.is_empty() {
        return Err("chain has no hops".into());
    }
    let mut produced: Vec<(String, String, Value)> = Vec::new();
    for (i, hop) in hops.iter().enumerate() {
        if s(hop, "protocol") == "chain" {
            return Err("chain hops must be proxy links".into());
        }
        let mut pieces = expand(hop, &format!("{prefix}h{i}"), settings)?;
        if let (Some(previous), Some(first)) = (produced.last(), pieces.first_mut()) {
            first.2["detour"] = json!(previous.1);
        }
        produced.extend(pieces);
    }
    Ok(produced)
}

fn node(profile: &Value, tag: &str, settings: &Value) -> Result<(String, Value), String> {
    let protocol = s(profile, "protocol");
    // Mobile (libbox built `with_openvpn`): OpenVPN runs inside sing-box as an endpoint.
    if protocol == "openvpn" && settings["_openvpn_endpoint"].as_bool() == Some(true) {
        return Ok(("endpoint".into(), crate::openvpn::singbox_client(profile, tag)?));
    }
    if matches!(protocol.as_str(), "dnstt" | "masterdns" | "ping" | "openvpn" | "shadowsocksr" | "subscription") {
        return Err(format!("{protocol} is saved, and this core does not run it"));
    }
    if protocol == "wireguard" {
        return Ok(("endpoint".into(), wireguard(profile, tag)?));
    }
    Ok(("outbound".into(), proxy(profile, tag, settings)?))
}

fn proxy(profile: &Value, tag: &str, settings: &Value) -> Result<Value, String> {
    let protocol = s(profile, "protocol");
    let mut node = json!({
        "tag": tag,
        "server": s(profile, "address"),
        "server_port": profile["port"].as_u64().unwrap_or(443)
    });
    match protocol.as_str() {
        "vless" => {
            node["type"] = json!("vless");
            node["uuid"] = json!(s(profile, "uuid"));
            node["packet_encoding"] = json!(if s(profile, "packet_encoding").is_empty() { "xudp".into() } else { s(profile, "packet_encoding") });
            if !s(profile, "flow").is_empty() {
                node["flow"] = json!(s(profile, "flow"));
            }
        }
        "vmess" => {
            node["type"] = json!("vmess");
            node["uuid"] = json!(s(profile, "uuid"));
            let method = s(profile, "method");
            node["security"] = json!(if method.is_empty() { "auto".to_string() } else { method });
            node["alter_id"] = json!(profile["alter_id"].as_u64().unwrap_or(0));
        }
        "trojan" => {
            node["type"] = json!("trojan");
            node["password"] = json!(s(profile, "password"));
        }
        "shadowsocks" => {
            node["type"] = json!("shadowsocks");
            let method = s(profile, "method");
            node["method"] = json!(if method.is_empty() { "chacha20-ietf-poly1305".to_string() } else { method });
            node["password"] = json!(s(profile, "password"));
            let plugin = s(profile, "plugin");
            if matches!(plugin.as_str(), "obfs-local" | "v2ray-plugin") && s(profile, "shadowtls_version").is_empty() {
                node["plugin"] = json!(plugin);
                node["plugin_opts"] = json!(s(profile, "plugin_opts"));
            }
        }
        "tuic" => {
            node["type"] = json!("tuic");
            node["uuid"] = json!(s(profile, "uuid"));
            node["password"] = json!(s(profile, "password"));
            let cc = s(profile, "congestion_control");
            node["congestion_control"] = json!(if cc.is_empty() { "bbr".to_string() } else { cc });
            let relay = s(profile, "udp_relay_mode");
            if matches!(relay.as_str(), "native" | "quic") {
                node["udp_relay_mode"] = json!(relay);
            }
            if truthy(profile, "zero_rtt") {
                node["zero_rtt_handshake"] = json!(true);
            }
            if !s(profile, "heartbeat").is_empty() {
                node["heartbeat"] = json!(duration(&s(profile, "heartbeat"), "ms"));
            }
        }
        "anytls" => {
            node["type"] = json!("anytls");
            node["password"] = json!(s(profile, "password"));
            for key in ["idle_session_check_interval", "idle_session_timeout"] {
                if !s(profile, key).is_empty() {
                    node[key] = json!(duration(&s(profile, key), "s"));
                }
            }
            if num(profile, "min_idle_session") > 0 {
                node["min_idle_session"] = json!(num(profile, "min_idle_session"));
            }
        }
        "naive" => return Ok(naive_outbound(profile, tag)),
        "socks" => {
            node["type"] = json!("socks");
            node["version"] = json!("5");
            if !s(profile, "username").is_empty() {
                node["username"] = json!(s(profile, "username"));
                node["password"] = json!(s(profile, "password"));
            }
        }
        "http" => {
            node["type"] = json!("http");
            if !s(profile, "username").is_empty() {
                node["username"] = json!(s(profile, "username"));
                node["password"] = json!(s(profile, "password"));
            }
        }
        "ssh" => {
            node["type"] = json!("ssh");
            let user = s(profile, "username");
            node["user"] = json!(if user.is_empty() { "root".to_string() } else { user });
            node["password"] = json!(s(profile, "password"));
            node["server_port"] = json!(profile["port"].as_u64().unwrap_or(22));
            if !s(profile, "private_key").is_empty() {
                node["private_key"] = json!(s(profile, "private_key"));
            }
        }
        "hysteria2" => {
            let mut password = s(profile, "password");
            if !s(profile, "username").is_empty() {
                password = format!("{password}:{}", s(profile, "username"));
            }
            node["type"] = json!("hysteria2");
            node["password"] = json!(password);
            if num(profile, "up_mbps") > 0 {
                node["up_mbps"] = json!(num(profile, "up_mbps"));
            }
            if num(profile, "down_mbps") > 0 {
                node["down_mbps"] = json!(num(profile, "down_mbps"));
            }
            if !s(profile, "obfs").is_empty() {
                node["obfs"] = json!({"type": s(profile, "obfs"), "password": s(profile, "obfs_password")});
            }
            if !s(profile, "hop_port").is_empty() {
                node.as_object_mut().unwrap().remove("server_port");
                node["server_ports"] = json!([s(profile, "hop_port").replace('-', ":")]);
            }
        }
        "hysteria" => {
            node["type"] = json!("hysteria");
            node["auth_str"] = json!(s(profile, "password"));
            node["up_mbps"] = json!(Some(num(profile, "up_mbps")).filter(|n| *n > 0).unwrap_or(100));
            node["down_mbps"] = json!(Some(num(profile, "down_mbps")).filter(|n| *n > 0).unwrap_or(100));
            if !s(profile, "obfs").is_empty() {
                node["obfs"] = json!(s(profile, "obfs"));
            }
        }
        other => return Err(format!("unsupported protocol {other}")),
    }
    let tls_required = matches!(protocol.as_str(), "tuic" | "anytls" | "hysteria" | "hysteria2");
    let tls_value = tls(profile, settings).or_else(|| tls_required.then(|| tls(&forced_tls(profile), settings)).flatten());
    if let Some(mut tls) = tls_value {
        if protocol == "tuic" && truthy(profile, "disable_sni") {
            tls["disable_sni"] = json!(true);
        }
        if protocol == "tuic" && tls.get("alpn").is_none() {
            tls["alpn"] = json!(["h3"]);
        }
        if !matches!(protocol.as_str(), "shadowsocks" | "socks" | "ssh") {
            node["tls"] = tls;
        }
    }
    if let Some(transport) = transport(profile, settings)? {
        if matches!(protocol.as_str(), "vless" | "vmess" | "trojan") {
            node["transport"] = transport;
        }
    }
    if settings["mux_enabled"].as_bool().unwrap_or(false) && s(profile, "flow").is_empty() && matches!(protocol.as_str(), "vmess" | "vless" | "trojan" | "shadowsocks") {
        node["multiplex"] = json!({"enabled": true, "protocol": "smux", "max_connections": settings["mux_concurrency"].as_u64().unwrap_or(8)});
    }
    Ok(node)
}

fn tls(profile: &Value, settings: &Value) -> Option<Value> {
    let mode = s(profile, "tls");
    if mode == "none" || mode.is_empty() {
        return None;
    }
    let insecure = profile["insecure"].as_bool().unwrap_or(false) || (settings["allow_insecure"].as_bool().unwrap_or(false) && mode == "tls");
    let sni = s(profile, "sni");
    let host = s(profile, "host");
    let address = s(profile, "address");
    let server_name = if !sni.is_empty() { sni } else if !host.is_empty() { host } else { address };
    let mut tls = json!({"enabled": true, "server_name": server_name, "insecure": insecure});
    let alpn_raw = s(profile, "alpn");
    let alpn: Vec<String> = alpn_raw.split(',').map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect();
    if !alpn.is_empty() {
        tls["alpn"] = json!(alpn);
    }
    if let Some(fp) = utls_fingerprint(&s(profile, "fp"), false) {
        tls["utls"] = json!({"enabled": true, "fingerprint": fp});
    }
    if mode == "reality" {
        tls["reality"] = json!({"enabled": true, "public_key": s(profile, "pbk"), "short_id": s(profile, "sid")});
        tls["utls"] = json!({"enabled": true, "fingerprint": utls_fingerprint(&s(profile, "fp"), true)});
    } else if let Some(ech) = ech(profile) {
        tls["ech"] = ech;
    }
    Some(tls)
}

fn forced_tls(profile: &Value) -> Value {
    let mut copy = profile.clone();
    copy["tls"] = json!("tls");
    copy
}

fn ech(profile: &Value) -> Option<Value> {
    if !truthy(profile, "ech") {
        return None;
    }
    let mut ech = json!({"enabled": true});
    let config = s(profile, "ech_config");
    let config = config.trim();
    if !config.is_empty() && !config.contains("://") {
        let body = crate::parser::pem_to_b64(config);
        if !body.is_empty() {
            ech["config"] = json!(["-----BEGIN ECH CONFIGS-----", body, "-----END ECH CONFIGS-----"]);
        }
    }
    let name = s(profile, "ech_query_server_name");
    if !name.is_empty() {
        ech["query_server_name"] = json!(name);
    }
    Some(ech)
}

fn duration(raw: &str, unit: &str) -> String {
    let raw = raw.trim();
    if raw.chars().all(|c| c.is_ascii_digit()) {
        format!("{raw}{unit}")
    } else {
        raw.to_string()
    }
}

pub fn naive_outbound(profile: &Value, tag: &str) -> Value {
    let address = s(profile, "address");
    let sni = s(profile, "sni");
    let mut node = json!({
        "type": "naive",
        "tag": tag,
        "server": address,
        "server_port": profile["port"].as_u64().filter(|p| *p > 0).unwrap_or(443),
        "username": s(profile, "username"),
        "password": s(profile, "password"),
        "tls": {"enabled": true, "server_name": if sni.is_empty() { address.clone() } else { sni }}
    });
    if truthy(profile, "insecure") {
        node["tls"]["insecure"] = json!(true);
    }
    if truthy(profile, "naive_quic") {
        node["quic"] = json!(true);
    }
    if num(profile, "insecure_concurrency") > 0 {
        node["insecure_concurrency"] = json!(num(profile, "insecure_concurrency"));
    }
    let headers = s(profile, "extra_headers");
    if !headers.is_empty() {
        let mut map = serde_json::Map::new();
        for pair in headers.split(|c| c == '\n' || c == ',') {
            if let Some((k, v)) = pair.split_once(':').or_else(|| pair.split_once('=')) {
                if !k.trim().is_empty() {
                    map.insert(k.trim().to_string(), json!(v.trim()));
                }
            }
        }
        if !map.is_empty() {
            node["extra_headers"] = Value::Object(map);
        }
    }
    node
}

fn shadowtls(profile: &Value, tag: &str, settings: &Value) -> Value {
    let address = s(profile, "address");
    let sni = s(profile, "shadowtls_sni");
    let sni = if sni.is_empty() { s(profile, "sni") } else { sni };
    let fp = s(profile, "fp");
    let version = num(profile, "shadowtls_version").clamp(1, 3);
    let mut node = json!({
        "type": "shadowtls",
        "tag": tag,
        "server": address,
        "server_port": profile["port"].as_u64().unwrap_or(443),
        "version": version,
        "tls": {
            "enabled": true,
            "server_name": if sni.is_empty() { address.clone() } else { sni },
            "insecure": truthy(profile, "insecure") || settings["allow_insecure"].as_bool().unwrap_or(false),
            "utls": {"enabled": true, "fingerprint": utls_fingerprint(&fp, true)}
        }
    });
    if version > 1 {
        node["password"] = json!(s(profile, "shadowtls_password"));
    }
    node
}

fn transport(profile: &Value, settings: &Value) -> Result<Option<Value>, String> {
    let network = s(profile, "network");
    if matches!(network.as_str(), "tcp" | "raw" | "none" | "") {
        return Ok(None);
    }
    if network == "kcp" {
        return Err("mKCP is not available on this core".into());
    }
    let path = s(profile, "path");
    let path = if path.is_empty() { "/".to_string() } else { path };
    if network == "ws" {
        let mut headers = json!({});
        let host = s(profile, "host");
        if !host.is_empty() {
            headers["Host"] = json!(host);
        }
        return Ok(Some(json!({"type":"ws","path": path, "headers": headers})));
    }
    if network == "grpc" {
        return Ok(Some(json!({"type":"grpc","service_name": s(profile, "service_name")})));
    }
    if network == "h2" || network == "http" {
        let host = s(profile, "host");
        let hosts = if host.is_empty() { Vec::<String>::new() } else { vec![host] };
        return Ok(Some(json!({"type":"http","host": hosts, "path": path})));
    }
    if network == "httpupgrade" {
        return Ok(Some(json!({"type":"httpupgrade","host": s(profile, "host"), "path": path})));
    }
    if network == "xhttp" {
        let mode = s(profile, "mode");
        let mode = if mode.is_empty() { "auto".to_string() } else { mode };
        let padding = s(profile, "x_padding");
        let padding = if padding.is_empty() { "100-1000".to_string() } else { padding };
        let padding = match settings["xhttp_optimization"].as_str().unwrap_or("none") {
            "aggressive" => "10-100".to_string(),
            "normal" => "100-400".to_string(),
            _ => padding,
        };
        let mut xhttp = json!({"type":"xhttp","host": s(profile, "host"), "path": path, "mode": mode, "x_padding_bytes": padding});
        let extra = s(profile, "xhttp_extra");
        if !extra.is_empty() {
            if let Ok(value) = serde_json::from_str::<Value>(&extra) {
                xhttp["extra"] = value;
            }
        }
        return Ok(Some(xhttp));
    }
    if network == "quic" {
        return Ok(Some(json!({"type":"quic"})));
    }
    Err(format!("transport {network} is not available on this core"))
}

fn wireguard(profile: &Value, tag: &str) -> Result<Value, String> {
    let private_key = s(profile, "private_key");
    if private_key.is_empty() {
        return Err("WireGuard needs a private key".into());
    }
    let split = |raw: String| raw.split(',').map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect::<Vec<String>>();
    let mut local = split(s(profile, "local_address"));
    if local.is_empty() {
        local.push("10.0.0.2/32".into());
    }
    let mut allowed = split(s(profile, "allowed_ips"));
    if allowed.is_empty() {
        allowed = vec!["0.0.0.0/0".into(), "::/0".into()];
    }
    let mut peer = json!({
        "address": s(profile, "address"),
        "port": profile["port"].as_u64().filter(|p| *p > 0).unwrap_or(51820),
        "public_key": s(profile, "peer_public_key"),
        "allowed_ips": allowed
    });
    if !s(profile, "preshared_key").is_empty() {
        peer["pre_shared_key"] = json!(s(profile, "preshared_key"));
    }
    if num(profile, "keepalive") > 0 {
        peer["persistent_keepalive_interval"] = json!(num(profile, "keepalive").min(65535));
    }
    let mut endpoint = json!({
        "type": "wireguard",
        "tag": tag,
        "private_key": private_key,
        "address": local,
        "mtu": Some(num(profile, "mtu")).filter(|n| *n > 0).unwrap_or(1280),
        "peers": [peer],
        "domain_resolver": "dns-direct"
    });
    if let Some(amnezia) = amnezia(profile) {
        endpoint["amnezia"] = amnezia;
    }
    Ok(endpoint)
}

fn amnezia(profile: &Value) -> Option<Value> {
    let mut obj = serde_json::Map::new();
    for key in crate::parser::AWG_KEYS {
        let raw = s(profile, &format!("awg_{key}"));
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        if matches!(key, "jc" | "jmin" | "jmax" | "s1" | "s2" | "s3" | "s4") {
            if let Ok(n) = raw.parse::<i64>() {
                obj.insert(key.to_string(), json!(n));
            }
        } else {
            obj.insert(key.to_string(), json!(raw));
        }
    }
    if obj.is_empty() { None } else { Some(Value::Object(obj)) }
}

pub const WARP_ENDPOINT: &str = "162.159.192.1";
pub const WARP_PORT: u64 = 2408;
pub const WARP_PEER: &str = "bmXOC+F1FxEMF9dyiK2H5/1SUtzH0JuVo51h2wPfgyo=";

fn warp_wireguard(account: &Value, profile: &Value, tag: &str) -> Result<Value, String> {
    let mut wg = account.clone();
    if !wg.is_object() {
        wg = json!({});
    }
    let address = s(profile, "address");
    wg["address"] = json!(if address.is_empty() { WARP_ENDPOINT.to_string() } else { address });
    wg["port"] = json!(Some(num(profile, "port")).filter(|p| *p > 0).unwrap_or(WARP_PORT));
    if s(&wg, "peer_public_key").is_empty() {
        wg["peer_public_key"] = json!(WARP_PEER);
    }
    if num(&wg, "mtu") == 0 {
        wg["mtu"] = json!(Some(num(profile, "mtu")).filter(|n| *n > 0).unwrap_or(1280));
    }
    wireguard(&wg, tag)
}

fn warp(profile: &Value, tag: &str) -> Result<Vec<(String, String, Value)>, String> {
    if s(profile, "private_key").is_empty() {
        return Err("the WARP account is not registered yet".into());
    }
    let mut inner = warp_wireguard(profile, profile, tag)?;
    if !truthy(profile, "warp_wow") {
        return Ok(vec![("endpoint".into(), tag.to_string(), inner)]);
    }
    let mut outer_account = profile["warp_outer"].clone();
    if s(&outer_account, "private_key").is_empty() {
        return Err("WARP-on-WARP needs a second WARP account".into());
    }
    for key in crate::parser::AWG_KEYS {
        let field = format!("awg_{key}");
        outer_account[&field] = profile[&field].clone();
    }
    let outer_tag = format!("{tag}o");
    let outer = warp_wireguard(&outer_account, profile, &outer_tag)?;
    if let Some(obj) = inner.as_object_mut() {
        obj.remove("amnezia");
    }
    if num(profile, "mtu") == 0 {
        inner["mtu"] = json!(1200);
    }
    inner["detour"] = json!(outer_tag);
    Ok(vec![("endpoint".into(), outer_tag, outer), ("endpoint".into(), tag.to_string(), inner)])
}

fn strategy(settings: &Value) -> &'static str {
    if settings["prefer_ipv6"].as_bool().unwrap_or(false) && settings["query_strategy"].as_str() != Some("ipv4_only") {
        return "prefer_ipv6";
    }
    match settings["query_strategy"].as_str().unwrap_or("prefer_ipv4") {
        "ipv4_only" | "UseIPv4" => "ipv4_only",
        "ipv6_only" | "UseIPv6" => "ipv6_only",
        "prefer_ipv6" => "prefer_ipv6",
        _ => "prefer_ipv4",
    }
}

fn dns(settings: &Value, rules_dir: &Path) -> Value {
    let mut settings = settings.clone();
    crate::dns_items::sync_legacy_dns(&mut settings);
    let remote_id = settings["remote_dns_id"].as_str().unwrap_or("");
    let domestic_id = settings["domestic_dns_id"].as_str().unwrap_or("");
    let remote_item = crate::dns_items::item_by_id(&settings, remote_id);
    let domestic_item = crate::dns_items::item_by_id(&settings, domestic_id);
    let domestic = dns_server(settings["domestic_dns"].as_str().unwrap_or("223.5.5.5"), "dns-direct", None, domestic_item);
    let mut remote = dns_server(
        settings["remote_dns"].as_str().unwrap_or("https://1.1.1.1/dns-query"),
        "dns-remote",
        Some("proxy"),
        remote_item,
    );
    remote["domain_resolver"] = json!("dns-direct");
    let mut rules = Vec::new();
    if let Some(hosts) = settings["hosts"].as_object() {
        for (host, ip) in hosts {
            let ip = ip.as_str().unwrap_or("");
            if host.is_empty() || ip.is_empty() {
                continue;
            }
            let record = if ip.contains(':') { "AAAA" } else { "A" };
            rules.push(json!({"domain":[host], "action":"predefined", "rcode":"NOERROR", "answer":[format!("{host}. 300 IN {record} {ip}")]}));
        }
    }
    // Per-app DNS rules go after the user's hosts entries so a mapped host still wins.
    let app_slot = rules.len();
    let split = match settings["dns_split"].as_str().unwrap_or("none") {
        "cn" => Some("geosite-cn"),
        "ir" => Some("geosite-category-ir"),
        "ru" => Some("geosite-category-ru"),
        _ => None,
    };
    if let Some(tag) = split {
        if rules_dir.join(format!("{tag}.srs")).exists() {
            rules.push(json!({"rule_set": tag, "action":"route", "server":"dns-direct"}));
        }
    }
    if rules_dir.join("geosite-private.srs").exists() {
        rules.push(json!({"rule_set":"geosite-private","action":"route","server":"dns-direct"}));
    }
    let names = process_names(&settings);
    let patterns = process_path_patterns(&settings, &names);
    let mut dns_final = if settings["final"].as_str() == Some("direct") { "dns-direct" } else { "dns-remote" };
    // On macOS most lookups arrive from mDNSResponder, so these only catch apps that resolve on their own.
    let per_app_on = matches!(settings["per_app_mode"].as_str(), Some("exclude" | "include")) && !names.is_empty();
    let system = if per_app_on { system_dns_server(&settings) } else { None };
    let outside = if system.is_some() { "dns-system" } else { "dns-direct" };
    match settings["per_app_mode"].as_str().unwrap_or("off") {
        "exclude" if !names.is_empty() => {
            rules.insert(app_slot, json!({"process_path_regex": patterns, "action":"route", "server": outside}));
        }
        "include" if !names.is_empty() => {
            rules.insert(app_slot, json!({"process_path_regex": patterns, "action":"route", "server":"dns-remote"}));
            dns_final = "dns-direct";
        }
        _ => {}
    }
    if per_app_on {
        // Site rules come before the app-wide rule so a site overrides its app.
        for (offset, rule) in app_site_dns_rules(&settings, &names, outside).into_iter().enumerate() {
            rules.insert(app_slot + offset, rule);
        }
    }
    let mut servers = vec![domestic, remote];
    if let Some(system) = system {
        servers.push(system);
    }
    if settings["dns_disable_fallback"].as_bool().unwrap_or(false) {
        dns_final = if settings["final"].as_str() == Some("direct") { "dns-direct" } else { "dns-remote" };
    }
    if !settings["dns_disable_fallback"].as_bool().unwrap_or(false) {
    if let Some(items) = settings["dns_items"].as_array() {
        for item in items {
            if !item["enabled"].as_bool().unwrap_or(true) {
                continue;
            }
            let id = item["id"].as_str().unwrap_or("");
            if id.is_empty() || id == remote_id || id == domestic_id {
                continue;
            }
            let uri = crate::dns_items::item_to_uri(item);
            if uri.is_empty() {
                continue;
            }
            let tag = format!("dns-{id}");
            let detour = match item["role"].as_str().unwrap_or("remote") {
                "domestic" => None,
                _ => Some("proxy"),
            };
            let mut extra = dns_server(&uri, &tag, detour, Some(item));
            if detour.is_some() {
                extra["domain_resolver"] = json!("dns-direct");
            }
            servers.push(extra);
        }
    }
    }
    if settings["fake_dns"].as_bool().unwrap_or(false) {
        servers.insert(0, json!({"type":"fakeip","tag":"fakeip","inet4_range":"198.18.0.0/15","inet6_range":"fc00::/18"}));
        rules.push(json!({"query_type":["A","AAAA"],"action":"route","server":"fakeip"}));
    }
    let mut dns_doc = json!({
        "servers": servers,
        "rules": rules,
        "final": dns_final,
        "strategy": strategy(&settings),
        "disable_cache": settings["dns_cache"].as_bool() == Some(false),
        "disable_expire": false,
        "independent_cache": settings["dns_disable_fallback_if_match"].as_bool().unwrap_or(false),
        "reverse_mapping": false
    });
    let item_hosts = crate::dns_items::dns_hosts_map(&settings);
    if let Some(obj) = item_hosts.as_object() {
        if !obj.is_empty() {
            dns_doc["hosts"] = item_hosts;
        }
    }
    dns_doc
}

fn dns_server(raw: &str, tag: &str, detour: Option<&str>, item: Option<&Value>) -> Value {
    let first = raw.split(',').next().unwrap_or(raw).trim();
    let mut server = json!({"tag": tag});
    if let Some(body) = first.strip_prefix("https://") {
        let host = body.split('/').next().unwrap_or(body).split(':').next().unwrap_or(body);
        let name = if host.chars().next().unwrap_or('a').is_ascii_digit() { "cloudflare-dns.com" } else { host };
        server["type"] = json!("https");
        server["server"] = json!(host);
        server["tls"] = json!({"enabled": true, "server_name": name});
    } else if let Some(body) = first.strip_prefix("tls://") {
        let (host, port) = split_host_port(body, 853);
        server["type"] = json!("tls");
        server["server"] = json!(host.clone());
        server["server_port"] = json!(port);
        server["tls"] = json!({"enabled": true, "server_name": host});
    } else if let Some(body) = first.strip_prefix("quic://") {
        let (host, port) = split_host_port(body, 853);
        server["type"] = json!("quic");
        server["server"] = json!(host.clone());
        server["server_port"] = json!(port);
        server["tls"] = json!({"enabled": true, "server_name": host});
    } else {
        let (host, port) = split_host_port(first, 53);
        server["type"] = json!("udp");
        server["server"] = json!(host);
        server["server_port"] = json!(port);
    }
    if let Some(detour) = detour {
        server["detour"] = json!(detour);
    }
    if let Some(item) = item {
        crate::dns_items::apply_to_server(&mut server, item);
    }
    server
}

fn route(settings: &Value, rules: &[Value], rules_dir: &Path, mode: &str, pipe: bool) -> Result<(Vec<Value>, Vec<Value>), String> {
    let mut route_rules = vec![json!({"action":"sniff","timeout":"300ms"})];
    let per_app = settings["per_app_mode"].as_str().unwrap_or("off");
    let names = if matches!(per_app, "include" | "exclude") { process_names(settings) } else { Vec::new() };
    let patterns = process_path_patterns(settings, &names);
    route_rules.extend(app_domain_rules(settings, &names));
    if per_app == "exclude" && (mode == "tun" || settings["sniffing"].as_bool().unwrap_or(true)) {
        // An excluded app's DNS normally skips sing-box. An app with VPN sites hands its lookups to
        // sing-box instead, so those sites resolve through the VPN (see `app_site_dns_rules`).
        let with_sites = apps_with_vpn_sites(settings, &names);
        if !with_sites.is_empty() {
            route_rules.push(json!({"action":"hijack-dns","protocol":"dns","process_path_regex": process_path_patterns(settings, &with_sites)}));
        }
    }
    if per_app == "exclude" && !names.is_empty() {
        route_rules.push(json!({"action":"route","outbound":"direct","process_path_regex": patterns.clone()}));
    }
    if mode == "tun" || settings["sniffing"].as_bool().unwrap_or(true) {
        route_rules.push(json!({"action":"hijack-dns","protocol":"dns"}));
    }
    if per_app == "include" && !names.is_empty() {
        route_rules.push(json!({"action":"route","outbound":"proxy","process_path_regex": patterns}));
    }
    if settings["fake_dns"].as_bool().unwrap_or(false) {
        route_rules.push(json!({"action":"resolve","ip_cidr":["198.18.0.0/15","fc00::/18"]}));
    }
    let domain_strategy = settings["domain_strategy"].as_str().unwrap_or("AsIs");
    if matches!(domain_strategy, "IPOnDemand" | "IPIfNonMatch") && !settings["route_only"].as_bool().unwrap_or(false) {
        route_rules.push(json!({"action":"resolve","server":"dns-remote","strategy": strategy(settings)}));
    }
    if !pipe && settings["fragment_enabled"].as_bool().unwrap_or(false) {
        let packets = settings["fragment_packets"].as_str().unwrap_or("tlshello").to_ascii_lowercase();
        if matches!(packets.as_str(), "tlshello" | "1-1" | "1-3") {
            route_rules.push(json!({"action":"route-options","tls_fragment": true, "tls_fragment_fallback_delay": delay(settings["fragment_interval"].as_str().unwrap_or(""))}));
        } else {
            route_rules.push(json!({"action":"route-options","tls_record_fragment": true}));
        }
    }
    if !pipe && settings["block_udp_443"].as_bool().unwrap_or(false) && !covers_udp443(rules) {
        route_rules.push(json!({"action":"reject","network":"udp","port":443}));
    }
    if settings["bypass_lan"].as_bool().unwrap_or(true) && !covers_lan(rules) {
        route_rules.push(json!({"action":"route","outbound":"direct","ip_is_private": true}));
    }
    if !pipe && settings["apple_direct"].as_bool().unwrap_or(false) {
        route_rules.push(json!({"action":"route","outbound":"direct","domain_suffix":["apple.com","icloud.com","mzstatic.com","apple-cloudkit.com","cdn-apple.com"]}));
    }
    let mut needed = Vec::new();
    if !pipe && settings["routing_enabled"].as_bool().unwrap_or(true) {
        for rule in rules {
            if rule["enabled"].as_bool() == Some(false) {
                continue;
            }
            for mut piece in user_rule(rule) {
                if let Some(tag) = piece.get("_ruleset").and_then(|v| v.as_str()).map(|s| s.to_string()) {
                    piece.as_object_mut().unwrap().remove("_ruleset");
                    needed.push(tag);
                }
                route_rules.push(piece);
            }
        }
    }
    let split = match settings["dns_split"].as_str().unwrap_or("") {
        "cn" => Some("geosite-cn"),
        "ir" => Some("geosite-category-ir"),
        "ru" => Some("geosite-category-ru"),
        _ => None,
    };
    if let Some(tag) = split {
        needed.push(tag.to_string());
    }
    needed.push("geosite-private".into());
    let mut sets = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for tag in needed {
        if !seen.insert(tag.clone()) {
            continue;
        }
        let path = rules_dir.join(format!("{tag}.srs"));
        if !path.exists() {
            if tag == "geosite-private" || Some(tag.as_str()) == split {
                continue;
            }
            return Err(format!("missing geo asset {tag}.srs"));
        }
        sets.push(json!({"type":"local","tag": tag, "format":"binary","path": path.to_string_lossy()}));
    }
    Ok((route_rules, sets))
}

fn delay(raw: &str) -> String {
    let number = raw.split('-').next().unwrap_or("").trim().parse::<u64>().unwrap_or(100);
    format!("{}ms", number.max(10))
}

fn user_rule(rule: &Value) -> Vec<Value> {
    let behavior = rule["behavior"].as_str().unwrap_or("proxy");
    let mut base = json!({"action": if behavior == "block" { "reject" } else { "route" }});
    if behavior != "block" {
        let balancer = rule["balancer_tag"].as_str().unwrap_or("").trim();
        if !balancer.is_empty() {
            base["outbound"] = json!(balancer);
        } else {
            base["outbound"] = json!(if behavior == "direct" { "direct" } else { "proxy" });
        }
    }
    let mut extras = json!({});
    let inbounds = list(&rule["inbounds"]);
    if !inbounds.is_empty() {
        extras["inbound"] = json!(inbounds);
    }
    let sources = list(&rule["sources"]);
    if !sources.is_empty() {
        extras["source_ip_cidr"] = json!(sources);
    }
    let source_port = rule["source_port"].as_str().unwrap_or("").trim();
    if !source_port.is_empty() {
        if source_port.contains('-') || source_port.contains(':') {
            extras["source_port_range"] = json!(source_port.replace('-', ":"));
        } else if let Ok(n) = source_port.parse::<u64>() {
            extras["source_port"] = json!(n);
        }
    }
    let users = list(&rule["users"]);
    if !users.is_empty() {
        extras["auth_user"] = json!(users);
    }
    let port = rule["port"].as_str().unwrap_or("").trim();
    if !port.is_empty() && port != "0-65535" {
        if port.contains('-') || port.contains(':') {
            extras["port_range"] = json!(port.replace('-', ":"));
        } else if let Ok(n) = port.parse::<u64>() {
            extras["port"] = json!(n);
        }
    }
    let network = rule["network"].as_str().unwrap_or("");
    if network == "tcp" || network == "udp" {
        extras["network"] = json!(network);
    }
    let protocol = rule["protocol"].as_str().unwrap_or("");
    if !protocol.is_empty() {
        extras["protocol"] = json!(protocol);
    }
    let mut pieces = Vec::new();
    let (dmatch, dsets) = domain_match(&list(&rule["domains"]));
    let (imatch, isets) = ip_match(&list(&rule["ips"]));
    if !dmatch.as_object().unwrap().is_empty() {
        let mut item = base.clone();
        merge(&mut item, &extras);
        merge(&mut item, &dmatch);
        pieces.push(item);
    }
    for tag in dsets {
        let mut item = base.clone();
        merge(&mut item, &extras);
        item["rule_set"] = json!(tag);
        item["_ruleset"] = json!(tag);
        pieces.push(item);
    }
    if !imatch.as_object().unwrap().is_empty() {
        let mut item = base.clone();
        merge(&mut item, &extras);
        merge(&mut item, &imatch);
        pieces.push(item);
    }
    for tag in isets {
        let mut item = base.clone();
        merge(&mut item, &extras);
        item["rule_set"] = json!(tag);
        item["_ruleset"] = json!(tag);
        pieces.push(item);
    }
    if pieces.is_empty() && extras.as_object().map(|o| !o.is_empty()).unwrap_or(false) {
        let mut item = base;
        merge(&mut item, &extras);
        pieces.push(item);
    }
    pieces
}

fn covers_udp443(rules: &[Value]) -> bool {
    rules.iter().any(|rule| {
        rule["enabled"].as_bool() != Some(false)
            && rule["behavior"].as_str() == Some("block")
            && rule["network"].as_str() == Some("udp")
            && rule["port"].as_str() == Some("443")
    })
}

fn covers_lan(rules: &[Value]) -> bool {
    rules.iter().any(|rule| {
        if rule["enabled"].as_bool() == Some(false) {
            return false;
        }
        list(&rule["ips"]).iter().any(|item| item == "geoip:private" || item == "private")
            || list(&rule["domains"]).iter().any(|item| item == "geosite:private")
    })
}

fn merge(dst: &mut Value, src: &Value) {
    if let (Some(d), Some(s)) = (dst.as_object_mut(), src.as_object()) {
        for (k, v) in s {
            d.insert(k.clone(), v.clone());
        }
    }
}

fn list(value: &Value) -> Vec<String> {
    if let Some(arr) = value.as_array() {
        return arr.iter().filter_map(|v| v.as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()).collect();
    }
    value.as_str().unwrap_or("").lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

fn domain_match(items: &[String]) -> (Value, Vec<String>) {
    let mut sets = Vec::new();
    let mut suffixes = Vec::new();
    let mut full = Vec::new();
    let mut keywords = Vec::new();
    for item in items {
        if let Some(rest) = item.strip_prefix("geosite:") {
            sets.push(format!("geosite-{rest}"));
        } else if let Some(rest) = item.strip_prefix("domain:") {
            suffixes.push(rest.trim_start_matches('.').to_string());
        } else if let Some(rest) = item.strip_prefix("full:") {
            full.push(rest.to_string());
        } else if let Some(rest) = item.strip_prefix("keyword:") {
            keywords.push(rest.to_string());
        } else {
            suffixes.push(item.trim_start_matches('.').to_string());
        }
    }
    let mut match_v = json!({});
    if !suffixes.is_empty() {
        match_v["domain_suffix"] = json!(suffixes);
    }
    if !full.is_empty() {
        match_v["domain"] = json!(full);
    }
    if !keywords.is_empty() {
        match_v["domain_keyword"] = json!(keywords);
    }
    (match_v, sets)
}

fn ip_match(items: &[String]) -> (Value, Vec<String>) {
    let mut sets = Vec::new();
    let mut cidrs = Vec::new();
    let mut private = false;
    for item in items {
        if item == "geoip:private" || item == "private" {
            private = true;
        } else if let Some(rest) = item.strip_prefix("geoip:") {
            sets.push(format!("geoip-{rest}"));
        } else if item.contains('/') {
            cidrs.push(item.clone());
        } else if item.split('.').count() == 4 && item.split('.').all(|p| p.parse::<u8>().is_ok()) {
            cidrs.push(format!("{item}/32"));
        } else {
            cidrs.push(item.clone());
        }
    }
    let mut match_v = json!({});
    if !cidrs.is_empty() {
        match_v["ip_cidr"] = json!(cidrs);
    }
    if private {
        match_v["ip_is_private"] = json!(true);
    }
    (match_v, sets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tunnel_excludes_server_address() {
        let mut config = json!({
            "inbounds": [{
                "type": "tun",
                "route_exclude_address": ["10.0.0.0/8"]
            }]
        });
        exclude_tunnel_addresses(&mut config, &["203.0.113.10".into(), "203.0.113.10".into(), "2001:db8::1".into()]);
        let list = &config["inbounds"][0]["route_exclude_address"];
        assert_eq!(list, &json!(["10.0.0.0/8", "203.0.113.10/32", "2001:db8::1/128"]));
    }

    fn per_app_rules(settings: &Value) -> Vec<Value> {
        route(settings, &[], Path::new("/nonexistent-rules"), "tun", false).unwrap().0
    }

    /// Chrome excluded, two sites through the VPN, system DNS is a filtering resolver (Shecan).
    fn excluded_chrome_with_vpn_sites() -> Value {
        json!({
            "per_app_mode": "exclude",
            "per_app_text": "Google Chrome",
            "per_app_paths": {"Google Chrome": "/Applications/Google Chrome.app"},
            "per_app_domains": {"Google Chrome": [
                {"value": "chatgpt.com", "match": "suffix", "action": "proxy"},
                {"value": "x.com", "match": "suffix", "action": "proxy"},
                {"value": "bank.example", "match": "suffix", "action": "direct"}
            ]},
            "_system_dns": ["127.0.0.1", "172.19.0.2", "178.22.122.101", "185.51.200.1"]
        })
    }

    #[test]
    fn related_sites_follow_their_site() {
        let groups = crate::geosite::parse(&crate::geosite::tests::sample()).unwrap();
        let domains = json!({"Google Chrome": [
            {"value": "https://chatgpt.com/c/1", "action": "proxy"},
            {"value": "x.com", "match": "suffix", "action": "proxy", "enabled": false},
            {"value": "unknown.example", "action": "proxy"}
        ]});
        let built = with_related_sites(&domains, &groups);
        let list = built["Google Chrome"].as_array().unwrap();
        assert_eq!(&list[..3], domains["Google Chrome"].as_array().unwrap().as_slice(), "the user's entries stay first, unchanged");
        let added: Vec<_> = list[3..].iter().map(|e| (e["value"].as_str().unwrap(), e["match"].as_str().unwrap(), e["action"].as_str().unwrap())).collect();
        assert_eq!(added, vec![
            ("openai.com", "suffix", "proxy"),
            ("oaistatic.com", "suffix", "proxy"),
            ("openaicom.imgix.net", "domain", "proxy"),
            ("^chatgpt-async-\\S+\\.azure\\.com$", "regex", "proxy"),
        ], "chatgpt.com brings the rest of OpenAI; a disabled x.com adds nothing");

        let mut settings = excluded_chrome_with_vpn_sites();
        settings["per_app_domains"] = built;
        let rules = per_app_rules(&settings);
        let vpn = rules.iter().find(|r| r["outbound"] == "proxy" && r["domain_suffix"].as_array().map_or(false, |d| d.contains(&json!("oaistatic.com")))).unwrap();
        assert_eq!(vpn["domain"], json!(["openaicom.imgix.net"]));
        assert_eq!(vpn["domain_regex"], json!(["^chatgpt-async-\\S+\\.azure\\.com$"]));
        let doc = dns(&settings, Path::new("/nonexistent-rules"));
        assert!(doc["rules"].as_array().unwrap().iter().any(|r| r["server"] == "dns-remote" && r["domain_suffix"].as_array().map_or(false, |d| d.contains(&json!("oaistatic.com")))), "related sites resolve through the VPN too");
    }

    /// The geosite.dat bundled with the app: chatgpt.com and x.com pull in OpenAI and Twitter, and the
    /// built config (with the data's real regexes) passes `sing-box check`.
    #[test]
    fn bundled_geosite_expands_real_sites_and_passes_sing_box_check() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (Ok(bytes), singbox) = (std::fs::read(root.join("binaries/macos/geosite.dat")), root.join("binaries/macos/sing-box")) else {
            eprintln!("skip: no bundled geosite.dat");
            return;
        };
        let groups = crate::geosite::parse(&bytes).expect("bundled geosite.dat parses");
        let mut settings = excluded_chrome_with_vpn_sites();
        settings["per_app_domains"] = with_related_sites(&settings["per_app_domains"], &groups);
        let chrome: Vec<_> = settings["per_app_domains"]["Google Chrome"].as_array().unwrap().iter().filter_map(|e| e["value"].as_str()).collect();
        for related in ["openai.com", "oaistatic.com", "oaiusercontent.com", "twimg.com", "t.co"] {
            assert!(chrome.contains(&related), "{related} missing from {chrome:?}");
        }
        assert!(chrome.len() < 120, "only the two services, not an umbrella list: {}", chrome.len());
        if !singbox.exists() {
            return;
        }
        let node = crate::parser::parse_link("vless://b1a2c3d4-1111-2222-3333-444455556666@example.com:443?encryption=none&security=tls&sni=example.com&type=tcp#Demo").unwrap();
        let config = build_config(&settings, &[node], &[], Path::new("/nonexistent-rules"), "tun").unwrap();
        let file = std::env::temp_dir().join(format!("v2open-related-{}.json", std::process::id()));
        std::fs::write(&file, serde_json::to_string(&config).unwrap()).unwrap();
        let check = std::process::Command::new(&singbox).args(["check", "-c"]).arg(&file).output().unwrap();
        let _ = std::fs::remove_file(&file);
        assert!(check.status.success(), "{}", String::from_utf8_lossy(&check.stderr));
    }

    #[test]
    fn a_service_pulled_both_ways_adds_nothing() {
        let groups = crate::geosite::parse(&crate::geosite::tests::sample()).unwrap();
        let domains = json!({"Arc": [
            {"value": "chatgpt.com", "action": "proxy"},
            {"value": "openai.com", "action": "direct"},
            {"value": "x.com", "action": "proxy"}
        ]});
        let built = with_related_sites(&domains, &groups);
        let values: Vec<_> = built["Arc"].as_array().unwrap().iter().map(|e| e["value"].as_str().unwrap()).collect();
        assert_eq!(values, vec!["chatgpt.com", "openai.com", "x.com", "twimg.com", "t.co"], "OpenAI is ambiguous, Twitter is not");
        assert_eq!(with_related_sites(&json!({}), &groups), json!({}));
    }

    #[test]
    fn excluded_app_with_vpn_sites_hands_its_dns_to_singbox() {
        // Chrome resolves on its own; excluded, its lookups went straight to the system resolver,
        // which answered chatgpt.com with its own proxy IP, and the VPN connection to it failed.
        let rules = per_app_rules(&excluded_chrome_with_vpn_sites());
        let hijack = rules.iter().position(|r| r["action"] == "hijack-dns" && r.get("process_path_regex").is_some()).expect("app DNS hijack");
        let exclude = rules.iter().position(|r| r["outbound"] == "direct" && r.get("domain_suffix").is_none() && r.get("process_path_regex").is_some()).unwrap();
        assert!(hijack < exclude, "the app's DNS is taken before the app-wide direct rule: {rules:#?}");
        assert_eq!(rules[hijack]["protocol"], "dns");

        // No VPN sites: an excluded app's DNS still skips sing-box.
        let mut plain = excluded_chrome_with_vpn_sites();
        plain["per_app_domains"] = json!({"Google Chrome": [{"value": "bank.example", "action": "direct"}]});
        assert!(!per_app_rules(&plain).iter().any(|r| r["action"] == "hijack-dns" && r.get("process_path_regex").is_some()));
    }

    #[test]
    fn vpn_sites_resolve_remotely_and_the_rest_of_the_app_keeps_system_dns() {
        let doc = dns(&excluded_chrome_with_vpn_sites(), Path::new("/nonexistent-rules"));
        let rules = doc["rules"].as_array().unwrap();
        let vpn = rules.iter().position(|r| r["server"] == "dns-remote" && r["domain_suffix"] == json!(["chatgpt.com", "x.com"])).expect("VPN sites resolve through the VPN");
        let direct = rules.iter().position(|r| r["server"] == "dns-system" && r["domain_suffix"] == json!(["bank.example"])).expect("direct site");
        let app = rules.iter().position(|r| r["server"] == "dns-system" && r.get("domain_suffix").is_none()).expect("rest of the app");
        assert!(vpn < app && direct < app, "site rules before the app-wide rule: {rules:#?}");
        assert!(rules[vpn]["process_path_regex"].as_array().unwrap().iter().any(|p| p == "(?i)/Google Chrome\\.app/"));
        let system = doc["servers"].as_array().unwrap().iter().find(|s| s["tag"] == "dns-system").expect("dns-system server");
        assert_eq!(system["server"], "178.22.122.101", "loopback and tunnel addresses are skipped");
        assert!(system.get("detour").is_none(), "system DNS goes direct");
    }

    #[test]
    fn without_system_dns_sites_fall_back_to_the_direct_server() {
        let mut settings = excluded_chrome_with_vpn_sites();
        settings["_system_dns"] = json!(["127.0.0.1"]);
        let doc = dns(&settings, Path::new("/nonexistent-rules"));
        assert!(!doc["servers"].as_array().unwrap().iter().any(|s| s["tag"] == "dns-system"));
        assert!(doc["rules"].as_array().unwrap().iter().any(|r| r["server"] == "dns-direct" && r["domain_suffix"] == json!(["bank.example"])));
    }

    #[test]
    fn included_app_direct_sites_resolve_outside_the_vpn() {
        let mut settings = excluded_chrome_with_vpn_sites();
        settings["per_app_mode"] = json!("include");
        let doc = dns(&settings, Path::new("/nonexistent-rules"));
        let rules = doc["rules"].as_array().unwrap();
        let direct = rules.iter().position(|r| r["server"] == "dns-system" && r["domain_suffix"] == json!(["bank.example"])).unwrap();
        let app = rules.iter().position(|r| r["server"] == "dns-remote" && r.get("domain_suffix").is_none() && r.get("process_path_regex").is_some()).unwrap();
        assert!(direct < app);
        // Included apps already hand all DNS to sing-box; no extra per-app hijack.
        assert!(!per_app_rules(&settings).iter().any(|r| r["action"] == "hijack-dns" && r.get("process_path_regex").is_some()));
    }

    #[test]
    fn exclude_matches_app_helpers_not_just_main_executable() {
        // Chrome's sockets belong to "Google Chrome Helper (…)" inside the bundle; a bare
        // process_name "Google Chrome" never matched them, so excluded Chrome still used the VPN.
        let settings = json!({
            "per_app_mode": "exclude",
            "per_app_text": "Google Chrome\nTelegram",
            "per_app_paths": {"google chrome": "/Applications/Google Chrome.app/"}
        });
        let rules = per_app_rules(&settings);
        let direct = rules.iter().find(|r| r["outbound"] == "direct" && r.get("process_path_regex").is_some()).unwrap();
        assert!(direct.get("process_name").is_none(), "process_name would AND with the path patterns");
        let patterns: Vec<&str> = direct["process_path_regex"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
        assert!(patterns.contains(&"^/Applications/Google Chrome\\.app/"));
        assert!(patterns.contains(&"(?i)/Google Chrome\\.app/"));
        assert!(patterns.contains(&"(?i)/Google Chrome$"));
        assert!(patterns.contains(&"(?i)/Telegram$"));
        let hijack = rules.iter().position(|r| r["action"] == "hijack-dns").unwrap();
        let exclude = rules.iter().position(|r| r == direct).unwrap();
        assert!(exclude < hijack);
    }

    #[test]
    fn safari_also_matches_webkit_networking() {
        let patterns = app_path_patterns("Safari", &json!({}));
        assert!(patterns.contains(&"/com\\.apple\\.WebKit\\.Networking$".to_string()));
    }

    #[test]
    fn per_app_off_emits_no_process_rules() {
        let settings = json!({
            "per_app_mode": "off",
            "per_app_text": "Safari",
            "per_app_domains": {"Safari": [{"value": "example.com", "action": "direct"}]}
        });
        let rules = per_app_rules(&settings);
        assert!(rules.iter().all(|r| r.get("process_path_regex").is_none() && r.get("process_name").is_none()));
    }

    #[test]
    fn browser_domains_and_process_in_one_rule_before_app_rule() {
        let settings = json!({
            "per_app_mode": "exclude",
            "per_app_text": "Google Chrome",
            "per_app_domains": {"Google Chrome": [
                {"value": "https://www.YouTube.com/watch?v=1", "match": "suffix", "action": "proxy"},
                {"value": "*.googlevideo.com", "action": "proxy"},
                {"value": "chat.example.com", "match": "domain", "action": "proxy"},
                {"value": "bank", "match": "keyword", "action": "direct"},
                {"value": "off.example.com", "action": "direct", "enabled": false},
                {"value": "   "}
            ]}
        });
        let rules = per_app_rules(&settings);
        let proxy = rules.iter().position(|r| r["outbound"] == "proxy" && r.get("domain_suffix").is_some()).unwrap();
        let rule = &rules[proxy];
        assert_eq!(rule["domain_suffix"], json!(["www.youtube.com", "googlevideo.com"]));
        assert_eq!(rule["domain"], json!(["chat.example.com"]));
        assert!(rule["process_path_regex"].as_array().unwrap().iter().any(|v| v == "(?i)/Google Chrome$"));
        let direct = &rules[proxy + 1];
        assert_eq!(direct["outbound"], "direct");
        assert_eq!(direct["domain_keyword"], json!(["bank"]));
        assert!(direct.get("domain_suffix").is_none(), "disabled entries are skipped");
        let app_wide = rules.iter().position(|r| r["outbound"] == "direct" && r.get("domain_keyword").is_none() && r.get("process_path_regex").is_some()).unwrap();
        assert!(proxy < app_wide, "children must run before the app-wide exclude rule");
    }

    #[test]
    fn browser_domains_only_for_listed_apps() {
        let settings = json!({
            "per_app_mode": "include",
            "per_app_text": "firefox",
            "per_app_domains": {
                "Firefox": [{"value": "example.org", "action": "direct"}],
                "Safari": [{"value": "example.com", "action": "direct"}]
            }
        });
        let rules = per_app_rules(&settings);
        let children: Vec<&Value> = rules.iter().filter(|r| r.get("domain_suffix").is_some() && r.get("process_path_regex").is_some()).collect();
        assert_eq!(children.len(), 1);
        assert_eq!(children[0]["domain_suffix"], json!(["example.org"]));
        assert_eq!(children[0]["outbound"], "direct");
    }

    #[test]
    fn browser_block_entries_reject() {
        let settings = json!({
            "per_app_mode": "exclude",
            "per_app_text": "Arc",
            "per_app_domains": {"Arc": [{"value": "ads.example.com", "action": "block"}]}
        });
        let rules = per_app_rules(&settings);
        assert!(rules.iter().any(|r| r["action"] == "reject" && r["domain_suffix"] == json!(["ads.example.com"])));
    }

    #[test]
    fn normalize_domain_strips_scheme_path_port_and_wildcards() {
        assert_eq!(normalize_domain(" HTTPS://User@Www.Example.com:8443/a/b?c=1#x "), "www.example.com");
        assert_eq!(normalize_domain("*.example.com"), "example.com");
        assert_eq!(normalize_domain(".example.com."), "example.com");
        assert_eq!(normalize_domain("example.com/path"), "example.com");
        assert_eq!(normalize_domain(""), "");
    }

    #[test]
    fn regex_escape_keeps_names_literal() {
        assert_eq!(regex_escape("App (Beta) 1.0+"), "App \\(Beta\\) 1\\.0\\+");
    }

    #[test]
    fn iran_rules_include_udp443_reject() {
        let rules = preset("iran")["rules"].as_array().cloned().unwrap();
        let block = rules.iter().find(|r| r["remark"] == "Block udp443").unwrap();
        let pieces = user_rule(block);
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0]["action"], "reject");
        assert_eq!(pieces[0]["network"], "udp");
        assert_eq!(pieces[0]["port"], 443);
    }
}

/// uTLS fingerprints sing-box knows (`common/tls/utls_client.go`).
const SINGBOX_FINGERPRINTS: &[&str] = &[
    "chrome", "chrome_psk", "chrome_psk_shuffle", "chrome_padding_psk_shuffle", "chrome_pq", "chrome_pq_psk",
    "firefox", "edge", "safari", "360", "qq", "ios", "android", "random", "randomized",
];

/// The uTLS fingerprint to give sing-box for a link's `fp`. Links from Xray panels can carry
/// values sing-box refuses at start ("unknown uTLS fingerprint: unsafe" stopped the whole tunnel,
/// also Smart Connect with one such config in the group): Xray's `unsafe` / `none` mean plain TLS,
/// so no uTLS (None) unless it is `required` (REALITY, ShadowTLS), then `chrome`; other unknown
/// values become `chrome`. Case is ignored.
pub(crate) fn utls_fingerprint(fp: &str, required: bool) -> Option<String> {
    let fp = fp.trim().to_ascii_lowercase();
    if SINGBOX_FINGERPRINTS.contains(&fp.as_str()) {
        return Some(fp);
    }
    if !required && (fp.is_empty() || fp == "unsafe" || fp == "none") {
        return None;
    }
    Some("chrome".into())
}

#[cfg(test)]
mod utls_tests {
    use super::utls_fingerprint;

    #[test]
    fn unknown_fingerprints_never_reach_sing_box() {
        assert_eq!(utls_fingerprint("firefox", false).as_deref(), Some("firefox"));
        assert_eq!(utls_fingerprint(" Chrome ", false).as_deref(), Some("chrome"));
        assert_eq!(utls_fingerprint("unsafe", false), None, "Xray's plain TLS");
        assert_eq!(utls_fingerprint("", false), None);
        assert_eq!(utls_fingerprint("unsafe", true).as_deref(), Some("chrome"), "REALITY needs uTLS");
        assert_eq!(utls_fingerprint("", true).as_deref(), Some("chrome"));
        assert_eq!(utls_fingerprint("hellogolang", false).as_deref(), Some("chrome"));
    }
}

