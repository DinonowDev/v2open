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
    let req = ureq::request(method, &url)
        .timeout(Duration::from_secs(6))
        .set("Authorization", &format!("Bearer {}", crate::local_auth::secret()));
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

/// A Clash API call planned under the core lock and run without it (`offlock.rs`): an optional
/// action (select a proxy, close connections), then either a delay test or the status snapshot.
pub(crate) struct ClashCall {
    pub port: u16,
    pub connected: bool,
    pub action: Option<(&'static str, String, Option<String>)>,
    pub delay: Option<String>,
}

impl ClashCall {
    pub(crate) fn run(self) -> Result<Value, String> {
        if let Some((method, path, body)) = &self.action {
            clash_request(method, self.port, path, body.as_deref())?;
        }
        if let Some(path) = &self.delay {
            return clash_http(self.port, path);
        }
        Ok(clash_status_at(self.port, self.connected))
    }
}

/// `clash_status`: proxies, the latest 120 connections and totals from the running core.
pub(super) fn clash_status_at(port: u16, connected: bool) -> Value {
    if !connected {
        return json!({
            "connected": false,
            "port": port,
            "proxies": {},
            "connections": []
        });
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
    json!({
        "connected": true,
        "port": port,
        "proxies": proxies.get("proxies").cloned().unwrap_or(proxies),
        "connections": rows,
        "upload_total": connections.get("uploadTotal").cloned().unwrap_or(json!(0)),
        "download_total": connections.get("downloadTotal").cloned().unwrap_or(json!(0))
    })
}

impl Core {
    /// Plans `clash_status` / `clash_select` / `clash_close` / `clash_delay` (same args and errors as before).
    pub(super) fn clash_call(&self, method: &str, args: &Value) -> Result<ClashCall, String> {
        let port = self.settings["clash_port"].as_u64().unwrap_or(9097) as u16;
        let mut call = ClashCall { port, connected: self.runtime.connected, action: None, delay: None };
        match method {
            "clash_select" => {
                let group = args["group"].as_str().unwrap_or("GLOBAL");
                let name = args["name"].as_str().ok_or("missing proxy name")?;
                let body = format!("{{\"name\":{}}}", serde_json::to_string(name).unwrap_or_else(|_| "\"\"".into()));
                call.action = Some(("PUT", format!("/proxies/{}", percent_encode(group)), Some(body)));
            }
            "clash_close" => {
                let id = args["id"].as_str().unwrap_or("");
                let path = if id.is_empty() { "/connections".to_string() } else { format!("/connections/{}", percent_encode(id)) };
                call.action = Some(("DELETE", path, None));
            }
            "clash_delay" => {
                let name = args["name"].as_str().ok_or("missing proxy name")?;
                let url = percent_encode(self.settings["probe_url"].as_str().unwrap_or("https://www.gstatic.com/generate_204"));
                call.delay = Some(format!("/proxies/{}/delay?url={}&timeout=4000", percent_encode(name), url));
            }
            _ => {}
        }
        Ok(call)
    }
}
