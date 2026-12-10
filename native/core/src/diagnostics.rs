use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub fn parse_ifconfig(text: &str, wifi_iface: &str) -> Vec<Value> {
    let mut rows = Vec::new();
    let mut name = String::new();
    let mut flags = String::new();
    let mut ipv4 = String::new();
    let mut ipv6 = String::new();
    let flush = |name: &str, flags: &str, ipv4: &str, ipv6: &str, wifi_iface: &str, rows: &mut Vec<Value>| {
        if name.is_empty() {
            return;
        }
        if skip_iface(name) {
            return;
        }
        if ipv4.is_empty() && ipv6.is_empty() {
            return;
        }
        let up = flags.to_ascii_uppercase().contains("UP") || flags.contains("<UP");
        rows.push(json!({
            "name": name,
            "kind": iface_kind(name, wifi_iface),
            "ipv4": ipv4,
            "ipv6": ipv6,
            "status": if up { "active" } else { "inactive" }
        }));
    };
    for line in text.lines() {
        if !line.starts_with('\t') && !line.starts_with(' ') && line.contains(':') {
            flush(&name, &flags, &ipv4, &ipv6, wifi_iface, &mut rows);
            name = line.split(':').next().unwrap_or("").trim().to_string();
            flags = line.to_string();
            ipv4.clear();
            ipv6.clear();
            continue;
        }
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("inet ") {
            if ipv4.is_empty() {
                ipv4 = rest.split_whitespace().next().unwrap_or("").to_string();
            }
        } else if let Some(rest) = trimmed.strip_prefix("inet6 ") {
            let candidate = rest.split_whitespace().next().unwrap_or("");
            if ipv6.is_empty() && !candidate.starts_with("fe80:") && !candidate.contains('%') {
                ipv6 = candidate.split('%').next().unwrap_or(candidate).to_string();
            }
        }
    }
    flush(&name, &flags, &ipv4, &ipv6, wifi_iface, &mut rows);
    rows
}

pub fn iface_names_from_rows(rows: &[Value]) -> Vec<String> {
    rows.iter()
        .filter_map(|row| {
            let name = row["name"].as_str().unwrap_or("");
            if name.is_empty() || crate::platform::is_tunnel_iface(name) {
                None
            } else {
                Some(name.to_string())
            }
        })
        .collect()
}

pub fn parse_scutil_proxy(text: &str) -> Value {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim().trim_start_matches('<').trim_end_matches('>');
        let Some((key, value)) = line.split_once(':') else { continue };
        let key = key.trim();
        let value = value.trim();
        if key.is_empty() || key == "dictionary" || key == "array" {
            continue;
        }
        map.insert(key.to_string(), value.to_string());
    }
    let http = proxy_entry(&map, "HTTPEnable", "HTTPProxy", "HTTPPort");
    let https = proxy_entry(&map, "HTTPSEnable", "HTTPSProxy", "HTTPSPort");
    let socks = proxy_entry(&map, "SOCKSEnable", "SOCKSProxy", "SOCKSPort");
    let pac_on = flag_on(map.get("ProxyAutoConfigEnable").map(String::as_str));
    let pac_url = map.get("ProxyAutoConfigURLString").cloned().unwrap_or_default();
    let active = http["enabled"].as_bool() == Some(true)
        || https["enabled"].as_bool() == Some(true)
        || socks["enabled"].as_bool() == Some(true)
        || (pac_on && !pac_url.is_empty());
    json!({
        "active": active,
        "http": http,
        "https": https,
        "socks": socks,
        "pac": { "enabled": pac_on && !pac_url.is_empty(), "url": pac_url },
        "raw": text
    })
}

pub fn parse_dns_nameservers(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.split_once("nameserver[") else { continue };
        let Some((_, value)) = rest.1.split_once(':') else { continue };
        let ip = value.trim();
        if ip.is_empty() || out.iter().any(|item: &String| item == ip) {
            continue;
        }
        out.push(ip.to_string());
    }
    out
}

pub fn parse_default_route(text: &str) -> (String, String) {
    let mut gateway = String::new();
    let mut iface = String::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("gateway:") {
            gateway = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("interface:") {
            iface = rest.trim().to_string();
        }
    }
    (gateway, iface)
}

pub fn parse_route_rows(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter(|line| line.contains('.') || line.contains("default") || line.contains("Destination"))
        .take(80)
        .map(|line| line.to_string())
        .collect()
}

pub fn file_entry(name: &str, path: &Path) -> Value {
    let meta = fs::metadata(path).ok();
    json!({
        "name": name,
        "path": path.display().to_string(),
        "exists": meta.is_some(),
        "size": meta.as_ref().map(|m| m.len()).unwrap_or(0)
    })
}

/// What the phone app reads from Android's network APIs (it has no ifconfig / scutil / netstat),
/// in the shapes the Mac commands' parsers produce.
pub struct DeviceFacts {
    pub network: String,
    pub interface: String,
    pub gateway: String,
    pub ssid: String,
    pub iface_rows: Vec<Value>,
    pub dns_servers: Vec<String>,
    pub routes_text: String,
    pub route_rows: Vec<String>,
    pub proxy_raw: String,
    pub proxy_info: Value,
}

/// `device` = `{network, interface, gateway, ssid, ifaces: [{name, kind?, ipv4, ipv6, up}],
/// dns_servers: [..], routes: [".."], proxy: {host, port, pac}}`.
pub fn device_facts(device: &Value) -> DeviceFacts {
    let text = |key: &str| device[key].as_str().unwrap_or("").trim().to_string();
    let interface = text("interface");
    let wifi_iface = if text("network") == "wifi" { interface.clone() } else { String::new() };
    let iface_rows = device["ifaces"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|row| {
                    let name = row["name"].as_str().unwrap_or("").trim();
                    let ipv4 = row["ipv4"].as_str().unwrap_or("").trim();
                    let ipv6 = row["ipv6"].as_str().unwrap_or("").trim();
                    if name.is_empty() || skip_iface(name) || (ipv4.is_empty() && ipv6.is_empty()) {
                        return None;
                    }
                    let kind = match row["kind"].as_str().unwrap_or("") {
                        "" => iface_kind(name, &wifi_iface),
                        given => given,
                    };
                    let up = row["up"].as_bool().unwrap_or(true);
                    Some(json!({
                        "name": name, "kind": kind, "ipv4": ipv4, "ipv6": ipv6,
                        "status": if up { "active" } else { "inactive" }
                    }))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let strings = |key: &str| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for item in device[key].as_array().into_iter().flatten() {
            let value = item.as_str().unwrap_or("").trim();
            if !value.is_empty() && !out.iter().any(|v| v == value) {
                out.push(value.to_string());
            }
        }
        out
    };
    let route_rows: Vec<String> = strings("routes").into_iter().take(80).collect();
    let host = device["proxy"]["host"].as_str().unwrap_or("").trim().to_string();
    let port = device["proxy"]["port"].as_u64().map(|p| p.to_string())
        .unwrap_or_else(|| device["proxy"]["port"].as_str().unwrap_or("").trim().to_string());
    let pac = device["proxy"]["pac"].as_str().unwrap_or("").trim().to_string();
    let enabled = !host.is_empty();
    let summary = if !enabled { String::new() } else if port.is_empty() || port == "0" { host.clone() } else { format!("{host}:{port}") };
    let http = json!({"enabled": enabled, "host": host, "port": port, "summary": summary});
    let none = json!({"enabled": false, "host": "", "port": "", "summary": ""});
    let proxy_info = json!({
        "active": enabled || !pac.is_empty(),
        "http": http,
        "https": http,
        "socks": none,
        "pac": {"enabled": !pac.is_empty(), "url": pac},
        "raw": ""
    });
    let proxy_raw = if enabled || !pac.is_empty() {
        [if enabled { format!("HTTP proxy: {summary}") } else { String::new() }, if pac.is_empty() { String::new() } else { format!("PAC: {pac}") }]
            .into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
    } else {
        String::new()
    };
    DeviceFacts {
        network: text("network"),
        interface,
        gateway: text("gateway"),
        ssid: text("ssid"),
        iface_rows,
        dns_servers: strings("dns_servers"),
        routes_text: route_rows.join("\n"),
        route_rows,
        proxy_raw,
        proxy_info,
    }
}

pub fn tun_from_rows(rows: &[Value]) -> Value {
    rows.iter()
        .find(|row| row["kind"].as_str() == Some("tun"))
        .cloned()
        .unwrap_or(json!({"name": "", "ipv4": "", "ipv6": "", "kind": "tun", "status": "inactive"}))
}

fn proxy_entry(map: &BTreeMap<String, String>, enable: &str, host: &str, port: &str) -> Value {
    let enabled = flag_on(map.get(enable).map(String::as_str));
    let host = map.get(host).cloned().unwrap_or_default();
    let port = map.get(port).cloned().unwrap_or_default();
    let summary = if enabled && !host.is_empty() {
        if port.is_empty() { host.clone() } else { format!("{host}:{port}") }
    } else {
        String::new()
    };
    json!({ "enabled": enabled, "host": host, "port": port, "summary": summary })
}

fn flag_on(value: Option<&str>) -> bool {
    matches!(value, Some("1") | Some("true") | Some("YES") | Some("yes"))
}

fn skip_iface(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n == "lo0"
        || n.starts_with("lo")
        || n.starts_with("awdl")
        || n.starts_with("llw")
        || n.starts_with("gif")
        || n.starts_with("stf")
        || n.starts_with("anpi")
        || n.starts_with("ap")
        || n.starts_with("bridge")
}

fn iface_kind(name: &str, wifi_iface: &str) -> &'static str {
    let n = name.to_ascii_lowercase();
    if !wifi_iface.is_empty() && name == wifi_iface {
        return "wifi";
    }
    if n.starts_with("utun") || n.starts_with("ipsec") || n.starts_with("ppp") || n.starts_with("tun") {
        return "tun";
    }
    // Android: Wi-Fi is wlanN, mobile data rmnet* / ccmni*.
    if n.starts_with("wlan") {
        return "wifi";
    }
    if n.starts_with("rmnet") || n.starts_with("ccmni") {
        return "cellular";
    }
    if n.starts_with("en") {
        return "ethernet";
    }
    "other"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ifconfig_wifi_and_tun() {
        let text = "\
en0: flags=8863<UP,BROADCAST,RUNNING> mtu 1500
	inet 192.168.1.10 netmask 0xffffff00 broadcast 192.168.1.255
	inet6 fe80::1%en0 prefixlen 64 scopeid 0x7
	inet6 2a00:1::10 prefixlen 64
utun4: flags=8051<UP,POINTOPOINT,RUNNING> mtu 1500
	inet 172.19.0.1 --> 172.19.0.2 netmask 0xfffffffc
lo0: flags=8049<UP,LOOPBACK,RUNNING>
	inet 127.0.0.1 netmask 0xff000000
";
        let rows = parse_ifconfig(text, "en0");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["name"], "en0");
        assert_eq!(rows[0]["kind"], "wifi");
        assert_eq!(rows[0]["ipv4"], "192.168.1.10");
        assert_eq!(rows[0]["ipv6"], "2a00:1::10");
        assert_eq!(rows[1]["name"], "utun4");
        assert_eq!(rows[1]["kind"], "tun");
        assert_eq!(rows[1]["ipv4"], "172.19.0.1");
        let names = iface_names_from_rows(&rows);
        assert_eq!(names, vec!["en0".to_string()]);
        let tun = tun_from_rows(&rows);
        assert_eq!(tun["name"], "utun4");
    }

    #[test]
    fn device_facts_from_the_phone() {
        let facts = device_facts(&json!({
            "network": "wifi", "interface": "wlan0", "gateway": "10.0.2.2",
            "ifaces": [
                {"name": "wlan0", "ipv4": "10.0.2.16", "ipv6": "", "up": true},
                {"name": "tun0", "ipv4": "172.19.0.1", "ipv6": "", "up": true},
                {"name": "rmnet_data0", "ipv4": "10.1.2.3"},
                {"name": "lo", "ipv4": "127.0.0.1"},
                {"name": "dummy0", "ipv4": "", "ipv6": ""}
            ],
            "dns_servers": ["10.0.2.3", "10.0.2.3", ""],
            "routes": ["default via 10.0.2.2 dev wlan0", "10.0.2.0/24 dev wlan0"],
            "proxy": {"host": "192.168.1.5", "port": 3128, "pac": ""}
        }));
        let kinds: Vec<&str> = facts.iface_rows.iter().map(|r| r["kind"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["wifi", "tun", "cellular"]);
        assert_eq!(tun_from_rows(&facts.iface_rows)["name"], "tun0");
        assert_eq!(facts.dns_servers, vec!["10.0.2.3".to_string()]);
        assert_eq!(facts.route_rows.len(), 2);
        assert_eq!(facts.gateway, "10.0.2.2");
        assert_eq!(facts.proxy_info["active"], true);
        assert_eq!(facts.proxy_info["http"]["summary"], "192.168.1.5:3128");
        let empty = device_facts(&json!({}));
        assert_eq!(empty.proxy_info["active"], false);
        assert!(empty.proxy_raw.is_empty() && empty.iface_rows.is_empty());
    }

    #[test]
    fn parses_system_proxy_and_dns() {
        let proxy = parse_scutil_proxy(
            "\
<dictionary> {
  HTTPEnable : 1
  HTTPPort : 10807
  HTTPProxy : 127.0.0.1
  HTTPSEnable : 0
  SOCKSEnable : 1
  SOCKSPort : 10808
  SOCKSProxy : 127.0.0.1
  ProxyAutoConfigEnable : 0
}
",
        );
        assert_eq!(proxy["active"], true);
        assert_eq!(proxy["http"]["summary"], "127.0.0.1:10807");
        assert_eq!(proxy["socks"]["enabled"], true);
        assert_eq!(proxy["https"]["enabled"], false);

        let dns = parse_dns_nameservers(
            "\
resolver #1
  nameserver[0] : 1.1.1.1
  nameserver[1] : 8.8.8.8
resolver #2
  nameserver[0] : 1.1.1.1
",
        );
        assert_eq!(dns, vec!["1.1.1.1".to_string(), "8.8.8.8".to_string()]);

        let (gateway, iface) = parse_default_route("gateway: 192.168.1.1\ninterface: en0\n");
        assert_eq!(gateway, "192.168.1.1");
        assert_eq!(iface, "en0");
    }
}
