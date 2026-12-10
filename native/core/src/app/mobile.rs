//! Mobile tunnel config: Android (and later iOS) run sing-box in-process as libbox, so the app asks
//! the core for a ready `tun` config instead of letting it spawn engines or sidecar processes.

use serde_json::{json, Value};

use super::Core;
use crate::builder::build_config;

/// Protocols that need a helper process (sidecar) or a Rust bridge the mobile apps do not run yet.
const NEEDS_SIDECAR: [&str; 6] = ["openvpn", "dnstt", "masterdns", "ping", "naive", "shadowsocksr"];

pub(crate) const ERR_UNSUPPORTED: &str = "this config type is not supported on mobile yet";

fn mobile_ready(profile: &Value) -> bool {
    let protocol = profile["protocol"].as_str().unwrap_or("");
    !NEEDS_SIDECAR.contains(&protocol)
}

/// `per_app_mode` with the Android package list (`per_app_packages`) → the tun option to set.
/// The Mac's process-name list (`per_app_list` / `per_app_text`) is not used: the names differ.
fn per_app_packages(settings: &Value) -> Option<(&'static str, Vec<String>)> {
    let key = match settings["per_app_mode"].as_str().unwrap_or("off") {
        "include" => "include_package",
        "exclude" => "exclude_package",
        _ => return None,
    };
    let mut packages: Vec<String> = settings["per_app_packages"]
        .as_array()
        .map(|list| list.iter().filter_map(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    packages.sort();
    packages.dedup();
    if packages.is_empty() {
        None
    } else {
        Some((key, packages))
    }
}

/// Android's libbox is stock sing-box, which has no WireGuard `amnezia` block (the Mac's extended
/// build does). Junk-packet noise alone (`jc` / `jmin` / `jmax`, what WARP uses) is client-side, so
/// it is dropped; real AmneziaWG (`s1`…, `h1`…, `i1`…) changes the protocol and cannot run here.
pub(crate) const ERR_AMNEZIA: &str = "AmneziaWG is not supported on mobile yet";

fn strip_amnezia_noise(config: &mut Value) -> Result<(), String> {
    for endpoint in config["endpoints"].as_array_mut().into_iter().flatten() {
        let Some(obj) = endpoint.as_object_mut() else { continue };
        let Some(amnezia) = obj.get("amnezia").and_then(Value::as_object) else { continue };
        if amnezia.keys().any(|key| !matches!(key.as_str(), "jc" | "jmin" | "jmax")) {
            return Err(ERR_AMNEZIA.into());
        }
        obj.remove("amnezia");
    }
    Ok(())
}

impl Core {
    /// `mobile_config {id?, smart?, group_id?}` → `{config, profile_name, id, smart}`.
    /// `config` is sing-box JSON (text) with a `tun-in` inbound and the Clash API for traffic stats;
    /// the app hands it to libbox, then reports `mark_connected` / `disconnect` like the Mac tunnel.
    pub(super) fn mobile_config(&mut self, id: &str, smart: bool, group_id: &str) -> Result<Value, String> {
        let mut profiles = self.profiles_for(id, smart, group_id);
        if profiles.is_empty() {
            return Err("no profile".into());
        }
        if smart {
            profiles.retain(mobile_ready);
            if profiles.is_empty() {
                return Err(ERR_UNSUPPORTED.into());
            }
        } else if !mobile_ready(&profiles[0]) {
            return Err(ERR_UNSUPPORTED.into());
        }
        self.ensure_warp(&mut profiles)?;
        if !group_id.is_empty() {
            self.settings["smart_group_id"] = json!(group_id);
        }
        let mut settings = self.settings.clone();
        // The VPN carries every app; local SOCKS/HTTP listeners would only be an open door on the phone.
        settings["socks_enabled"] = json!(false);
        settings["http_enabled"] = json!(false);
        settings["lan_sharing"] = json!(false);
        // Android cannot tell sing-box which process owns a connection, so per-app routing is done by
        // the VPN itself: the tun inbound gets the package list and the process-name rules are left out.
        let per_app = per_app_packages(&settings);
        settings["per_app_mode"] = json!("off");
        let mut config = build_config(&settings, &profiles, &self.routes, &self.rules, "tun")?;
        strip_amnezia_noise(&mut config)?;
        if let Some((key, packages)) = per_app {
            if let Some(inbounds) = config["inbounds"].as_array_mut() {
                for inbound in inbounds.iter_mut().filter(|i| i["type"].as_str() == Some("tun")) {
                    inbound[key] = json!(packages);
                }
            }
        }
        // libbox runs in-process, so sing-box writes its log straight to the `core.log` the Logs page
        // reads; each connect starts it fresh, like the Mac's `File::create` in `start_user`.
        let log_path = self.path.parent().unwrap_or(std::path::Path::new(".")).join("core.log");
        let _ = std::fs::write(&log_path, "");
        config["log"]["output"] = json!(log_path.to_string_lossy());
        let text = serde_json::to_string(&config).map_err(|e| e.to_string())?;
        // Like the Mac's `config.json`: Diagnostics shows and lists the config the tunnel runs.
        let _ = std::fs::write(self.path.parent().unwrap_or(std::path::Path::new(".")).join("config.json"), serde_json::to_string_pretty(&config).unwrap_or_else(|_| text.clone()));
        let profile_name = if profiles.len() > 1 {
            "Smart".to_string()
        } else {
            profiles[0]["remark"].as_str().unwrap_or("").to_string()
        };
        let chosen = if profiles.len() == 1 { profiles[0]["id"].as_str().unwrap_or("").to_string() } else { String::new() };
        if !smart && !chosen.is_empty() {
            self.settings["selected_id"] = json!(chosen);
        }
        self.runtime.smart = profiles.len() > 1;
        self.runtime.mobile = true;
        self.runtime.profile_name = profile_name.clone();
        self.save();
        Ok(json!({
            "config": text,
            "profile_name": profile_name,
            "id": chosen,
            "smart": profiles.len() > 1,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidecar_protocols_are_not_mobile_ready() {
        for protocol in NEEDS_SIDECAR {
            assert!(!mobile_ready(&json!({"protocol": protocol})), "{protocol}");
        }
        for protocol in ["vless", "vmess", "trojan", "shadowsocks", "hysteria2", "tuic", "wireguard"] {
            assert!(mobile_ready(&json!({"protocol": protocol})), "{protocol}");
        }
    }
}
