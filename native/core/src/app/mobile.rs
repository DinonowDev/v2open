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
        let mut config = build_config(&settings, &profiles, &self.routes, &self.rules, "tun")?;
        // libbox runs in-process, so sing-box writes its log straight to the `core.log` the Logs page
        // reads; each connect starts it fresh, like the Mac's `File::create` in `start_user`.
        let log_path = self.path.parent().unwrap_or(std::path::Path::new(".")).join("core.log");
        let _ = std::fs::write(&log_path, "");
        config["log"]["output"] = json!(log_path.to_string_lossy());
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
        self.runtime.profile_name = profile_name.clone();
        self.save();
        Ok(json!({
            "config": serde_json::to_string(&config).map_err(|e| e.to_string())?,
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
