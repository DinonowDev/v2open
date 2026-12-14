//! Backups, .v2box packages (password zip), iCloud catalog and share-locked text.

use super::*;

pub(super) fn share_locked_text(catalog: &Value) -> String {
    let note = catalog["note"].as_str().unwrap_or("").trim();
    let mut uris = Vec::new();
    if let Some(groups) = catalog["groups"].as_array() {
        for group in groups {
            for profile in group["profiles"].as_array().cloned().unwrap_or_default() {
                let link = profile["link"].as_str().unwrap_or("").trim();
                if !link.is_empty() {
                    uris.push(link.to_string());
                }
            }
        }
    }
    let body = if note.is_empty() {
        uris.join("\n")
    } else {
        format!("# {note}\n{}", uris.join("\n"))
    };
    body
}

pub(super) fn write_v2box_zip(path: &str, password: &str, catalog: &Value) -> Result<(), String> {
    let groups = catalog["groups"].clone();
    let mut uris = Vec::new();
    let mut configs = Vec::new();
    if let Some(arr) = groups.as_array() {
        for group in arr {
            for profile in group["profiles"].as_array().cloned().unwrap_or_default() {
                let link = profile["link"].as_str().unwrap_or("").trim();
                if !link.is_empty() {
                    uris.push(link.to_string());
                }
                configs.push(profile);
            }
        }
    }
    let note = catalog["note"].as_str().unwrap_or("").trim();
    let manifest = json!({
        "format": "v2box",
        "app": "V2Open",
        "version": 2,
        "created_at": catalog["created_at"],
        "note": note,
        "expires_at": catalog["expires_at"],
        "allowed_ids": catalog["allowed_ids"],
        "device_id": catalog["device_id"],
        "files": [
            "manifest.json",
            "groups.json",
            "configs.json",
            "uris.txt",
            "settings.json",
            "routes.json",
            "route_sets.json",
            "dns.json"
        ]
    });
    let route_sets = catalog
        .get("route_sets")
        .or_else(|| catalog["catalog"].get("route_sets.json"))
        .cloned()
        .unwrap_or_else(|| json!([]));
    let pretty = |value: &Value| serde_json::to_vec_pretty(value).unwrap_or_default();
    let mut entries: Vec<(String, Vec<u8>)> = vec![
        ("manifest.json".into(), pretty(&manifest)),
        ("groups.json".into(), pretty(&groups)),
        ("configs.json".into(), pretty(&json!(configs))),
        ("uris.txt".into(), uris.join("\n").into_bytes()),
        ("settings.json".into(), pretty(&catalog["settings"])),
        ("routes.json".into(), pretty(&catalog["routes"])),
        ("route_sets.json".into(), pretty(&route_sets)),
        ("dns.json".into(), pretty(&catalog["dns_items"])),
    ];
    if !note.is_empty() {
        entries.push(("note.txt".into(), note.as_bytes().to_vec()));
    }
    if password.len() >= 4 {
        if let Ok(raw) = serde_json::to_vec(catalog) {
            if let Ok(sealed) = crate::vault::seal(password, &raw) {
                entries.push(("payload.v2open".into(), sealed));
            }
        }
    }
    fs::write(path, crate::zipper::write(&entries, password)).map_err(|e| e.to_string())?;
    Ok(())
}

pub(super) fn read_json_bytes(body: &[u8]) -> Option<Value> {
    serde_json::from_slice(body).ok()
}

pub(super) fn unzip_library(password: &str, bytes: &[u8]) -> Result<ZipPayload, String> {
    let files = crate::zipper::read(bytes, password).map_err(|_| "wrong password or the archive is not a zip".to_string())?;
    let base = |name: &str| name.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    for (path, body) in &files {
        let name = base(path);
        if name == "payload.v2open" {
            if body.starts_with(b"V2OPEN1") {
                if let Ok(plain) = crate::vault::open(password, body).or_else(|_| crate::vault::open("", body)) {
                    return Ok(ZipPayload::Json(plain));
                }
            }
        }
    }
    let mut manifest = Value::Null;
    let mut groups = Value::Null;
    let mut settings = Value::Null;
    let mut routes = Value::Null;
    let mut route_sets = Value::Null;
    let mut dns = Value::Null;
    for (path, body) in &files {
        let name = base(path);
        if name == "manifest.json" {
            manifest = read_json_bytes(body).unwrap_or(Value::Null);
        } else if name == "groups.json" {
            groups = read_json_bytes(body).unwrap_or(Value::Null);
        } else if name == "settings.json" {
            settings = read_json_bytes(body).unwrap_or(Value::Null);
        } else if name == "routes.json" {
            routes = read_json_bytes(body).unwrap_or(Value::Null);
        } else if name == "route_sets.json" {
            route_sets = read_json_bytes(body).unwrap_or(Value::Null);
        } else if name == "dns.json" {
            dns = read_json_bytes(body).unwrap_or(Value::Null);
        }
    }
    if groups.is_array() || groups.is_object() {
        let route_sets = if route_sets.is_array() {
            route_sets
        } else {
            json!([])
        };
        let wrapped = json!({
            "format": "v2box",
            "device_id": manifest["device_id"],
            "note": manifest["note"],
            "expires_at": manifest["expires_at"],
            "allowed_ids": manifest["allowed_ids"],
            "meta": manifest,
            "catalog": {
                "settings.json": settings,
                "groups.json": groups,
                "routes.json": routes,
                "route_sets.json": route_sets,
                "dns.json": dns
            },
            "settings": settings,
            "groups": groups,
            "routes": routes,
            "route_sets": route_sets,
            "dns_items": dns
        });
        return Ok(ZipPayload::Json(serde_json::to_vec(&wrapped).unwrap_or_default()));
    }
    for (path, body) in &files {
        let name = base(path);
        if name.ends_with(".json") || name.contains("library") || name.contains("groups") {
            if serde_json::from_slice::<Value>(body).is_ok() {
                return Ok(ZipPayload::Json(body.clone()));
            }
        }
    }
    let mut links = Vec::new();
    for (_, body) in &files {
        links.extend(extract_share_links(body));
    }
    if !links.is_empty() {
        links.sort();
        links.dedup();
        return Ok(ZipPayload::Links(links.join("\n")));
    }
    Err("the archive did not contain a library".into())
}

pub(super) fn extract_share_links(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let mut links = Vec::new();
    for prefix in ["vless://", "vmess://", "trojan://", "ss://", "ssr://", "hysteria2://", "hy2://", "hysteria://", "wireguard://", "socks://", "ssh://"] {
        let mut rest = text.as_ref();
        while let Some(at) = rest.find(prefix) {
            let chunk = &rest[at..];
            let end = chunk.find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == '<' || c == '>' || c == '\0').unwrap_or(chunk.len());
            let link = chunk[..end].trim_end_matches(|c: char| matches!(c, '.' | ',' | ';' | ')' | ']'));
            if link.len() > prefix.len() + 4 {
                links.push(link.to_string());
            }
            rest = &chunk[prefix.len()..];
        }
    }
    links
}

#[cfg(test)]
mod v2box_zip_tests {
    use super::{share_locked_text, unzip_library, write_v2box_zip};
    use serde_json::json;
    use std::fs;

    #[test]
    fn zip_roundtrip_keeps_links_and_note() {
        let dir = std::env::temp_dir().join(format!("v2open-zip-test-{}", super::now()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("pack.v2box");
        let catalog = json!({
            "format": "v2box",
            "created_at": 1,
            "note": "hello from v2open",
            "expires_at": 0,
            "allowed_ids": [],
            "device_id": "dev-1",
            "settings": {"theme": "dark"},
            "groups": [{"id": "g1", "name": "Local", "profiles": [{"id": "p1", "link": "vless://uuid@host:443?type=tcp#node"}]}],
            "routes": [],
            "dns_items": [],
            "catalog": {"groups.json": []}
        });
        write_v2box_zip(path.to_str().unwrap(), "", &catalog).expect("zip");
        let bytes = fs::read(&path).expect("read zip");
        assert!(bytes.starts_with(b"PK"));
        let unzipped = unzip_library("", &bytes).expect("unzip");
        match unzipped {
            super::ZipPayload::Json(body) => {
                let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
                assert_eq!(value["note"], "hello from v2open");
                let groups = value["groups"].as_array().or_else(|| value["catalog"]["groups.json"].as_array()).unwrap();
                assert!(!groups.is_empty());
            }
            super::ZipPayload::Links(text) => {
                assert!(text.contains("vless://"));
            }
        }
        let text = share_locked_text(&catalog);
        assert!(text.contains("hello from v2open"));
        assert!(text.contains("vless://"));
        let _ = fs::remove_dir_all(&dir);
    }
}

/// Settings that belong to this device and are never taken from a restored backup or pack.
pub(crate) const DEVICE_SETTINGS: &[&str] = &["lan_sharing", "allow_insecure", "allow_automation", "send_hwid", "hwid"];

impl Core {
    pub(super) fn write_icloud_catalog(&self, dir: &Path) {
        let _ = fs::create_dir_all(dir);
        let catalog = self.package_catalog();
        if let Some(files) = catalog["catalog"].as_object() {
            for (name, value) in files {
                let path = dir.join(name);
                let _ = fs::write(path, serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".into()));
            }
        }
        let _ = fs::write(dir.join("meta.json"), serde_json::to_string_pretty(&catalog["meta"]).unwrap_or_else(|_| "{}".into()));
    }

    pub(super) fn package_catalog(&self) -> Value {
        self.package_catalog_with(&json!({}))
    }

    pub(super) fn package_catalog_with(&self, extra: &Value) -> Value {
        let expires = extra["expires_at"].as_u64().unwrap_or(0);
        let note = extra["note"].as_str().unwrap_or("").trim();
        let allowed: Vec<String> = extra["allowed_ids"].as_str().unwrap_or("").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        json!({
            "format": "v2box",
            "version": 2,
            "device_id": self.settings["hwid"],
            "created_at": now(),
            "expires_at": expires,
            "note": note,
            "allowed_ids": allowed,
            "meta": {
                "app": "V2Open",
                "device_id": self.settings["hwid"],
                "created_at": now(),
                "expires_at": expires,
                "note": note,
                "allowed_ids": allowed,
                "files": [
                    "settings.json",
                    "groups.json",
                    "routes.json",
                    "route_sets.json",
                    "dns.json",
                    "balancers.json"
                ]
            },
            "catalog": {
                "settings.json": self.settings,
                "groups.json": self.groups,
                "routes.json": self.routes,
                "route_sets.json": self.route_sets,
                "dns.json": self.settings["dns_items"],
                "balancers.json": self.settings["xray_balancers"]
            },
            "settings": self.settings,
            "groups": self.groups,
            "routes": self.routes,
            "route_sets": self.route_sets,
            "dns_items": self.settings["dns_items"],
            "xray_balancers": self.settings["xray_balancers"]
        })
    }

    pub(super) fn flatten_catalog(&self, data: &Value) -> Value {
        let cat = &data["catalog"];
        json!({
            "device_id": data.get("device_id").cloned().unwrap_or_else(|| data["meta"]["device_id"].clone()),
            "note": data.get("note").cloned().unwrap_or_else(|| data["meta"]["note"].clone()),
            "expires_at": data.get("expires_at").cloned().unwrap_or_else(|| data["meta"]["expires_at"].clone()),
            "allowed_ids": data.get("allowed_ids").cloned().unwrap_or_else(|| data["meta"]["allowed_ids"].clone()),
            "settings": cat.get("settings.json").cloned().unwrap_or(data["settings"].clone()),
            "groups": cat.get("groups.json").cloned().unwrap_or(data["groups"].clone()),
            "routes": cat.get("routes.json").cloned().unwrap_or(data["routes"].clone()),
            "route_sets": cat
                .get("route_sets.json")
                .cloned()
                .or_else(|| data.get("route_sets").cloned())
                .unwrap_or(json!([])),
            "dns_items": cat.get("dns.json").cloned().unwrap_or(data["dns_items"].clone()),
            "xray_balancers": cat.get("balancers.json").cloned().unwrap_or(data["xray_balancers"].clone())
        })
    }

    pub(super) fn restore_payload(&mut self, data: &Value) {
        if let Some(settings) = data.get("settings") {
            let mut merged = defaults();
            if let (Some(dst), Some(src)) = (merged.as_object_mut(), settings.as_object()) {
                for (k, v) in src {
                    dst.insert(k.clone(), v.clone());
                }
                // A backup or pack may come from someone else: it never opens this device's
                // proxies to the LAN, turns off TLS checks, lets other apps connect, or changes
                // the device id; those stay as they are here.
                for key in DEVICE_SETTINGS {
                    match self.settings.get(*key) {
                        Some(current) => { dst.insert(key.to_string(), current.clone()); }
                        None => { dst.remove(*key); }
                    }
                }
                if let Some(assets) = dst.get_mut("geo_assets").and_then(|v| v.as_array_mut()) {
                    assets.retain(|a| safe_geo_name(a["name"].as_str().unwrap_or("")));
                }
            }
            self.settings = merged;
            crate::migrate::migrate_settings(&mut self.settings);
            crate::dns_items::ensure_dns_items(&mut self.settings);
            crate::xray_balancers::ensure_balancers(&mut self.settings);
        }
        if data.get("groups").is_some() {
            self.groups = data["groups"].as_array().cloned().unwrap_or_default();
        }
        if data.get("routes").is_some() {
            self.routes = data["routes"].as_array().cloned().unwrap_or_default();
        }
        if data.get("route_sets").is_some() {
            self.route_sets = data["route_sets"].as_array().cloned().unwrap_or_default();
        }
        self.ensure_route_sets();
        self.load_routes_from_active_set();
        self.unlocked.clear();
        self.save();
    }
}
