//! The Clash API of the running core: status, connections and selector control.

use super::*;

pub(super) fn clash_http(port: u16, path: &str) -> Result<Value, String> {
    clash_request("GET", port, path, None)
}

pub(super) fn clash_meta_str(meta: &Value, key: &str) -> String {
    meta.get(key)
        .map(|v| {
            if let Some(s) = v.as_str() {
                s.to_string()
            } else if let Some(n) = v.as_u64() {
                n.to_string()
            } else if let Some(n) = v.as_i64() {
                n.to_string()
            } else {
                String::new()
            }
        })
        .unwrap_or_default()
}

pub(super) fn enrich_clash_connection(item: &Value) -> Value {
    let meta = item.get("metadata").cloned().unwrap_or(json!({}));
    let host = {
        let h = clash_meta_str(&meta, "host");
        if h.is_empty() {
            clash_meta_str(&meta, "destinationIP")
        } else {
            h
        }
    };
    let process_path = clash_meta_str(&meta, "processPath");
    let process = {
        let p = clash_meta_str(&meta, "process");
        if p.is_empty() {
            process_path.rsplit('/').next().unwrap_or("").to_string()
        } else {
            p
        }
    };
    let network = clash_meta_str(&meta, "network");
    let destination_port = clash_meta_str(&meta, "destinationPort");
    let mut out = item.clone();
    if let Some(obj) = out.as_object_mut() {
        obj.insert("host".into(), json!(host));
        obj.insert("process".into(), json!(process));
        obj.insert("network".into(), json!(network));
        obj.insert("destinationPort".into(), json!(destination_port));
        if !obj.contains_key("rule") {
            obj.insert("rule".into(), item.get("rule").cloned().unwrap_or(json!("")));
        }
        if !obj.contains_key("rulePayload") {
            obj.insert("rulePayload".into(), item.get("rulePayload").cloned().unwrap_or(json!("")));
        }
    }
    out
}

pub(super) fn clash_request(method: &str, port: u16, path: &str, body: Option<&str>) -> Result<Value, String> {
    let url = format!("http://127.0.0.1:{port}{path}");
    let req = ureq::request(method, &url).timeout(Duration::from_secs(6));
    let response = if let Some(body) = body {
        req.set("Content-Type", "application/json").send_string(body)
    } else {
        req.call()
    }
    .map_err(|e| e.to_string())?;
    let text = response.into_string().map_err(|e| e.to_string())?;
    if text.trim().is_empty() {
        return Ok(json!({"ok": true}));
    }
    serde_json::from_str(&text).or_else(|_| Ok(json!({"raw": text})))
}

pub(super) fn percent_encode(raw: &str) -> String {
    let mut out = String::new();
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

impl Core {
    pub(super) fn clash_status(&self) -> Result<Value, String> {
        let port = self.settings["clash_port"].as_u64().unwrap_or(9097) as u16;
        if !self.runtime.connected {
            return Ok(json!({
                "connected": false,
                "port": port,
                "proxies": {},
                "connections": []
            }));
        }
        let proxies = clash_http(port, "/proxies").unwrap_or(json!({}));
        let connections = clash_http(port, "/connections").unwrap_or(json!({}));
        let rows = connections
            .get("connections")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .take(120)
            .map(|item| enrich_clash_connection(&item))
            .collect::<Vec<_>>();
        Ok(json!({
            "connected": true,
            "port": port,
            "proxies": proxies.get("proxies").cloned().unwrap_or(proxies),
            "connections": rows,
            "upload_total": connections.get("uploadTotal").cloned().unwrap_or(json!(0)),
            "download_total": connections.get("downloadTotal").cloned().unwrap_or(json!(0))
        }))
    }
}
