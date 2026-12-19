//! Mobile tunnel config: Android (and later iOS) run sing-box in-process as libbox, so the app asks
//! the core for a ready `tun` config instead of letting it spawn engines or sidecar processes.

use serde_json::{json, Value};

use super::Core;
use crate::builder::build_config;

/// Protocols the Mac runs through a sidecar. On the phone OpenVPN and NaiveProxy run inside libbox
/// (built `with_openvpn` / `with_naive_outbound`), SSR is the core's own Rust bridge, and DNSTT,
/// MasterDNS and the ping tunnel are helpers shipped in the app's native library folder.
const SIDECARS: [&str; 4] = ["dnstt", "masterdns", "ping", "shadowsocksr"];

pub(crate) const ERR_UNSUPPORTED: &str = "this config type is not supported on mobile yet";

/// `tools`: the app's native library folder (`tools_dir`), where the sidecar helpers are.
fn mobile_ready(profile: &Value, tools: Option<&std::path::Path>) -> bool {
    let protocol = profile["protocol"].as_str().unwrap_or("");
    if protocol == "subscription" {
        return false;
    }
    !SIDECARS.contains(&protocol) || crate::sidecar::mobile_can_run(profile, tools)
}

fn is_sidecar(profile: &Value) -> bool {
    SIDECARS.contains(&profile["protocol"].as_str().unwrap_or(""))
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

/// Browser site rules on Android: `per_app_domains` keyed by package name, as `package_name` route
/// rules (sing-box asks the app which package owns a connection). Returns the rules and the package
/// list for the tun after the change: an excluded app with VPN / block sites must still enter the
/// VPN, so it leaves `exclude_package` and a `package_name → direct` rule after its sites keeps the
/// rest of it off the VPN, like the Mac's exclude rule after the site rules.
pub(super) fn package_site_rules(settings: &Value, per_app: Option<(&'static str, Vec<String>)>) -> (Vec<Value>, Option<(&'static str, Vec<String>)>) {
    let Some((key, mut packages)) = per_app else { return (Vec::new(), None) };
    let mut rules = Vec::new();
    let mut kept_in = Vec::new();
    for package in &packages {
        let Some(entries) = settings["per_app_domains"].get(package.as_str()).and_then(|v| v.as_array()) else { continue };
        let site = crate::builder::site_rules(entries, "package_name", json!([package]));
        if site.is_empty() {
            continue;
        }
        if key == "exclude_package" {
            // Direct-only sites change nothing for an app that skips the VPN anyway.
            if site.iter().all(|r| r["outbound"] == "direct") {
                continue;
            }
            rules.extend(site);
            rules.push(json!({"action": "route", "outbound": "direct", "package_name": [package]}));
            kept_in.push(package.clone());
        } else {
            rules.extend(site);
        }
    }
    packages.retain(|p| !kept_in.contains(p));
    let per_app = if packages.is_empty() { None } else { Some((key, packages)) };
    (rules, per_app)
}

/// Puts the site rules right after the leading `sniff` rule (they need the sniffed domain and must
/// run before any other rule), or first when there is none.
pub(super) fn insert_site_rules(config: &mut Value, site: Vec<Value>) {
    if site.is_empty() {
        return;
    }
    let Some(rules) = config["route"]["rules"].as_array_mut() else {
        config["route"]["rules"] = json!(site);
        return;
    };
    let at = rules.iter().position(|r| r["action"] == "sniff").map(|i| i + 1).unwrap_or(0);
    for (offset, rule) in site.into_iter().enumerate() {
        rules.insert(at + offset, rule);
    }
}

/// Smart Connect on the phone hands every ready profile to sing-box's urltest; one xray process
/// each would be too many, so larger sets are dialed by sing-box itself (the Mac races down to 8).
const MAX_XRAY_FRONTS: usize = 8;

const XRAY_PIDS: &str = "xray.pids";

/// Helper processes the phone starts (xray and the sidecars), matched by command line.
const HELPER_NAMES: [&str; 4] = ["xray", "libdnstt.so", "libmasterdns.so", "libpingtunnel.so"];

/// Writes the helper pids a crash would leave behind: the new run's and, during a switch, the old
/// one's still running.
fn remember_xray(dir: &std::path::Path, children: &[std::process::Child], retiring: &[std::process::Child]) {
    let text: Vec<String> = children.iter().chain(retiring).map(|c| c.id().to_string()).collect();
    let _ = std::fs::write(dir.join(XRAY_PIDS), text.join("\n"));
}

/// The xray port range for the next switch: the other one, so old and new xray never collide.
pub(crate) fn next_xray_port_base(current: u16) -> u16 {
    if current == super::XRAY_PORT_BASE { super::XRAY_PORT_ALT } else { super::XRAY_PORT_BASE }
}

/// xray and sidecar processes from a run the app did not stop (killed, crashed): same uid, so they
/// would keep their ports. Only pids whose command line is still one of our helpers are killed.
fn kill_stale_xray(dir: &std::path::Path, keep: &[u32]) {
    let Ok(text) = std::fs::read_to_string(dir.join(XRAY_PIDS)) else { return };
    for pid in text.lines().filter_map(|l| l.trim().parse::<i32>().ok()).filter(|pid| !keep.contains(&(*pid as u32))) {
        let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
        let cmdline = String::from_utf8_lossy(&cmdline);
        if HELPER_NAMES.iter().any(|name| cmdline.contains(name)) {
            #[cfg(unix)]
            unsafe { libc::kill(pid, libc::SIGKILL) };
        }
    }
    let _ = std::fs::remove_file(dir.join(XRAY_PIDS));
}

impl Core {
    /// `demand_action {kind, ssid}` → `{enabled, action}`: what On Demand wants on this network.
    /// `action` is `connect`, `disconnect`, `ignore` or null (On Demand off, or no rule matches).
    /// The phone calls it when its network changes; the Mac's watchdog uses the same rules.
    pub(super) fn demand_decision(&self, kind: &str, ssid: &str) -> Value {
        let enabled = self.settings["on_demand"].as_bool().unwrap_or(false);
        let action = if enabled { super::demand_action(self.settings["on_demand_text"].as_str().unwrap_or(""), kind, ssid) } else { None };
        json!({"enabled": enabled, "action": action})
    }

    /// `mobile_config {id?, smart?, group_id?, xray_bin?, tools_dir?}` → `{config, profile_name, id, smart, engine}`.
    /// `config` is sing-box JSON (text) with a `tun-in` inbound and the Clash API for traffic stats;
    /// the app hands it to libbox, then reports `mark_connected` / `disconnect` like the Mac tunnel.
    pub(super) fn mobile_config(&mut self, id: &str, smart: bool, group_id: &str, xray_bin: &str, tools_dir: &str) -> Result<Value, String> {
        let tools_dir = tools_dir.trim();
        let tools = (!tools_dir.is_empty()).then(|| std::path::PathBuf::from(tools_dir));
        let dir = self.data_dir();
        // An earlier switch that never finished: its old helpers can go now.
        crate::sidecar::stop(&mut self.retiring);
        if self.runtime.connected && self.runtime.mobile {
            // Switching while connected: the running tunnel keeps its helpers until the new one is
            // up (`mark_connected`). Stopping them here first left the old tunnel dead while the new
            // config was planned, so its probes waited out timeouts (a switch took ~18 s) and the
            // notification showed frozen speeds. The new xray listens on the other port range.
            self.retiring = std::mem::replace(&mut self.bridges, crate::sidecar::Running::new());
            self.xray_port_base = next_xray_port_base(self.xray_port_base);
        } else {
            // A fresh connect or a reconnect replaces the last run's helpers.
            crate::sidecar::stop(&mut self.bridges);
            self.xray_port_base = super::XRAY_PORT_BASE;
        }
        let keep: Vec<u32> = self.retiring.children.iter().map(|c| c.id()).collect();
        // Any an app crash left behind, but not the ones still carrying the running tunnel.
        kill_stale_xray(&dir, &keep);
        let mut profiles = self.profiles_for(id, smart, group_id);
        if profiles.is_empty() {
            return Err("no profile".into());
        }
        // `mark_connected` names the session "Smart" like the Mac (not the selected config).
        self.runtime.smart = smart && profiles.len() > 1;
        if smart {
            profiles.retain(|p| mobile_ready(p, tools.as_deref()));
            if profiles.is_empty() {
                return Err(ERR_UNSUPPORTED.into());
            }
        } else if !mobile_ready(&profiles[0], tools.as_deref()) {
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
        let (site_rules, per_app) = package_site_rules(&settings, per_app_packages(&settings));
        settings["per_app_mode"] = json!("off");
        // libbox carries the OpenVPN client: the builder emits an `openvpn-client` endpoint.
        settings["_openvpn_endpoint"] = json!(true);
        // Like the Mac: xray dials every profile it can (and does the routing when it can do it all),
        // sing-box keeps the tun and reaches it on a local SOCKS port. Its server addresses leave the
        // VPN (`route_exclude_address`), since a child process's sockets cannot be `protect`ed.
        self.runtime.engine = "sing-box".into();
        self.runtime.mobile_xray = xray_bin.trim().to_string();
        self.bypass.clear();
        let mut routed = false;
        if !self.runtime.mobile_xray.is_empty() && profiles.len() <= MAX_XRAY_FRONTS {
            let (children, owns_routing, stops) = self.front_xray(&mut profiles, &dir)?;
            routed = owns_routing;
            remember_xray(&dir, &children, &self.retiring.children);
            self.bridges.children.extend(children);
            self.bridges.stops.extend(stops);
        }
        // Sidecars (after xray, which never fronts them): each becomes a local SOCKS profile, and the
        // addresses its helper dials stay outside the VPN like xray's server.
        if profiles.iter().any(is_sidecar) {
            let work = dir.join("bridges");
            let tools_path = tools.clone().unwrap_or_default();
            let mut started: Vec<u32> = Vec::new();
            for profile in profiles.iter_mut().filter(|p| is_sidecar(p)) {
                let bypass = crate::sidecar::mobile_bypass(profile);
                match crate::sidecar::adapt_mobile(profile, &tools_path, &work, &settings) {
                    Ok((local, running)) => {
                        started.extend(running.children.iter().map(|c| c.id()));
                        self.bridges.children.extend(running.children);
                        self.bridges.stops.extend(running.stops);
                        self.bypass.extend(bypass);
                        *profile = local;
                    }
                    Err(err) => {
                        crate::sidecar::stop(&mut self.bridges);
                        return Err(err);
                    }
                }
            }
            if !started.is_empty() {
                let mut pids = std::fs::read_to_string(dir.join(XRAY_PIDS)).unwrap_or_default();
                for pid in started {
                    pids.push_str(&format!("\n{pid}"));
                }
                let _ = std::fs::write(dir.join(XRAY_PIDS), pids.trim());
            }
        }
        let built = if routed {
            crate::builder::build_pipe(&settings, &profiles, &self.routes, &self.rules, "tun")
        } else {
            build_config(&settings, &profiles, &self.routes, &self.rules, "tun")
        };
        let mut config = match built {
            Ok(config) => config,
            Err(err) => {
                crate::sidecar::stop(&mut self.bridges);
                return Err(err);
            }
        };
        crate::builder::exclude_tunnel_addresses(&mut config, &self.bypass);
        insert_site_rules(&mut config, site_rules);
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
            "engine": self.runtime.engine,
        }))
    }

    /// `tunnel_dropped {reason?}` → `{reconnect, try, max, delay_ms, smart, error}`. A platform whose
    /// tunnel runs outside the core (Android's libbox) reports that it stopped without a Disconnect,
    /// or that a reconnect try failed. With `auto_reconnect` on (default) the core keeps the Mac's
    /// streak: try at once, then after 5, 10, 20, 40, 60 s; a drop within 2 min of a reconnect
    /// continues the streak; after 5 tries `reconnect` is false and `runtime.error` says why.
    pub(super) fn tunnel_dropped(&mut self, reason: &str) -> Value {
        use super::{now, reconnect_delay, RECONNECTING, RECONNECT_MAX_TRIES, RECONNECT_STABLE_SECS};
        let was_up = self.runtime.connected;
        let reason: String = reason.trim().chars().take(300).collect();
        // A first Connect that failed is not a drop: nothing to retry.
        if !was_up && self.reconnect_tries == 0 {
            return json!({"reconnect": false, "try": 0, "max": RECONNECT_MAX_TRIES, "delay_ms": 0, "smart": false, "error": self.runtime.error});
        }
        crate::sidecar::stop(&mut self.bridges);
        self.runtime.connected = false;
        self.runtime.upload_speed = 0;
        self.runtime.download_speed = 0;
        if was_up {
            self.quality_session("", "drop");
            self.reconnect_smart = self.runtime.smart;
            if now().saturating_sub(self.reconnect_ok_at) > RECONNECT_STABLE_SECS {
                self.reconnect_tries = 0;
            }
        }
        let auto = self.settings["auto_reconnect"].as_bool().unwrap_or(true);
        if !auto || self.reconnect_tries >= RECONNECT_MAX_TRIES {
            self.reconnect_tries = 0;
            self.reconnect_ok_at = 0;
            self.runtime.phase = "error".into();
            self.runtime.error = if reason.is_empty() { "the tunnel stopped unexpectedly".into() } else { format!("the tunnel stopped unexpectedly: {reason}") };
            return json!({"reconnect": false, "try": 0, "max": RECONNECT_MAX_TRIES, "delay_ms": 0, "smart": self.reconnect_smart, "error": self.runtime.error});
        }
        self.reconnect_tries += 1;
        let tries = self.reconnect_tries;
        let delay = if tries <= 1 { 0 } else { reconnect_delay(tries - 1) * 1000 };
        self.runtime.phase = "reconnecting".into();
        self.runtime.error = if reason.is_empty() { format!("{RECONNECTING} ({tries}/{RECONNECT_MAX_TRIES})") } else { format!("{RECONNECTING} ({tries}/{RECONNECT_MAX_TRIES}): {reason}") };
        json!({"reconnect": true, "try": tries, "max": RECONNECT_MAX_TRIES, "delay_ms": delay, "smart": self.reconnect_smart, "error": self.runtime.error})
    }

    /// `tunnel_health` → `{helpers_alive, dead}`: whether every helper process the phone's tunnel
    /// runs (xray, DNSTT, MasterDNS, ping tunnel) is still up. libbox keeps running when one dies,
    /// but its traffic then goes nowhere, so the app treats a dead helper as a dropped tunnel.
    pub(super) fn tunnel_health(&mut self) -> Value {
        let mut dead = Vec::new();
        for child in self.bridges.children.iter_mut() {
            if let Ok(Some(status)) = child.try_wait() {
                dead.push(format!("helper {} exited ({status})", child.id()));
            }
        }
        json!({"helpers_alive": dead.is_empty(), "dead": dead.first().cloned().unwrap_or_default()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helper_sidecars_need_their_file() {
        for protocol in ["dnstt", "masterdns", "ping"] {
            assert!(!mobile_ready(&json!({"protocol": protocol}), None), "{protocol}");
        }
        let dir = std::env::temp_dir().join(format!("v2-mobile-ready-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (protocol, file) in [("dnstt", "libdnstt.so"), ("masterdns", "libmasterdns.so"), ("ping", "libpingtunnel.so")] {
            assert!(!mobile_ready(&json!({"protocol": protocol}), Some(&dir)), "{protocol} without its file");
            std::fs::write(dir.join(file), b"").unwrap();
            assert!(mobile_ready(&json!({"protocol": protocol}), Some(&dir)), "{protocol} with {file}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn libbox_and_bridge_protocols_are_mobile_ready() {
        for protocol in ["vless", "vmess", "trojan", "shadowsocks", "hysteria2", "tuic", "wireguard", "openvpn", "naive", "shadowsocksr"] {
            assert!(mobile_ready(&json!({"protocol": protocol}), None), "{protocol}");
        }
        assert!(!mobile_ready(&json!({"protocol": "subscription"}), None));
    }
}
