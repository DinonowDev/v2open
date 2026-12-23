mod backup;
mod clash;
mod geo;
mod groups;
mod share;
mod logs;
mod mobile;
mod offlock;
mod ping;
mod fragment;
mod quality;
mod scanner;
mod recover;
mod ports;
mod speed;
pub(crate) use offlock::Plan;
pub use speed::{run_speed_probe, speed_progress_value, speed_start_probe};
use backup::*;
use geo::*;
use groups::*;
use ping::*;
use share::profile_family;

use crate::builder::{build_config, build_pipe, exclude_tunnel_addresses, preset};
use crate::routing::{builtin_geo_assets, export_routes, geoip_download_url, geosite_download_url, matcher_text, normalize_rule, parse_routes};
use crate::parser::{build_link, parse_link, parse_text, parse_userinfo};
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone)]
struct Runtime {
    connected: bool,
    phase: String,
    error: String,
    upload_speed: u64,
    download_speed: u64,
    upload_total: u64,
    download_total: u64,
    core: String,
    profile_name: String,
    smart: bool,
    pid: u32,
    elevated: bool,
    ssid: String,
    net_kind: String,
    net_iface: String,
    seen_iface: String,
    blackhole: bool,
    connected_at: u64,
    net_at: u64,
    tunnel: String,
    engine: String,
    /// The app runs the tunnel itself (Android / iOS `mobile_config`): its own traffic is inside the VPN.
    mobile: bool,
    /// Android: the app's `libxray.so` (from its native library folder), run like the Mac's bundled xray.
    mobile_xray: String,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            connected: false,
            phase: "idle".into(),
            error: String::new(),
            upload_speed: 0,
            download_speed: 0,
            upload_total: 0,
            download_total: 0,
            core: String::new(),
            profile_name: String::new(),
            smart: false,
            pid: 0,
            elevated: false,
            ssid: String::new(),
            net_kind: String::new(),
            net_iface: String::new(),
            seen_iface: String::new(),
            blackhole: false,
            connected_at: 0,
            net_at: 0,
            tunnel: "admin".into(),
            engine: "sing-box".into(),
            mobile: false,
            mobile_xray: String::new(),
        }
    }
}

pub struct Core {
    path: PathBuf,
    /// Connection quality history per server (`quality.json`, see `app/quality.rs`).
    quality: quality::Store,
    singbox: PathBuf,
    bundled_singbox: PathBuf,
    rules: PathBuf,
    settings: Value,
    groups: Vec<Value>,
    routes: Vec<Value>,
    route_sets: Vec<Value>,
    backups: Vec<Value>,
    runtime: Runtime,
    child: Option<std::process::Child>,
    stop_traffic: Arc<Mutex<bool>>,
    /// The latest `/traffic` sample of this core's Clash API watcher (see [`Core::watch_traffic`]).
    /// In memory: it used to go through `$TMPDIR/v2open-traffic.json`, which Android apps cannot
    /// write (no `TMPDIR`, so `/data/local/tmp`), and which every core on the machine shared.
    traffic: Arc<Mutex<Option<TrafficSample>>>,
    bridges: crate::sidecar::Running,
    /// Phone: the helpers (xray, sidecars) of the tunnel a switch is replacing. They keep the old
    /// tunnel working while the new config is planned and started, and stop once the new one is
    /// up (`mark_connected`) or on any disconnect.
    retiring: crate::sidecar::Running,
    /// First local SOCKS port of the xray fronts. A switch alternates it, so the new xray can listen
    /// while the old one still serves the running tunnel.
    xray_port_base: u16,
    unlocked: HashSet<String>,
    hold_routes: bool,
    /// What our TUN start wrote to `core.hold` (see `platform::bash_supervised_script` and
    /// `desktop_os::ps_supervisor_script`); empty before the first TUN start. Android has no
    /// supervised TUN (its VpnService owns the tunnel).
    #[cfg_attr(target_os = "android", allow(dead_code))]
    hold_token: String,
    /// Auto-reconnect after the tunnel died by itself (see [`reconnect_delay`]): the tries so far
    /// in this streak, when the next one is due (0: none pending) and when one last worked.
    reconnect_tries: u32,
    reconnect_at: u64,
    reconnect_ok_at: u64,
    /// Whether the dropped tunnel was Smart Connect (a failed try's own disconnect clears `runtime.smart`).
    reconnect_smart: bool,
    /// A background scheduler job (geo/group auto update) is running outside the lock.
    scheduler_busy: bool,
    /// When the library was last written, and whether ping results still wait for a write
    /// (see [`Core::save_soon`]).
    last_save: std::cell::Cell<Option<Instant>>,
    save_pending: std::cell::Cell<bool>,
    direct_bridge: u16,
    bypass: Vec<String>,
    /// What the running sing-box config was built from, so `reload_routing` can rebuild it
    /// with new settings without restarting Xray/bridge sidecars.
    last_build: Option<LastBuild>,
    /// Listeners this connection moved because another program holds their port (`app/ports.rs`).
    moved_ports: Vec<ports::MovedPort>,
}

/// A `reload_routing` call's slow half, copied out of `Core` (see `offlock.rs`).
pub(crate) struct ReloadJob {
    singbox: PathBuf,
    dir: PathBuf,
    next: PathBuf,
    pid: u32,
    elevated: bool,
}

impl ReloadJob {
    /// Checks the new config, swaps it in and makes the running sing-box re-read it (SIGHUP):
    /// no reconnect and, in TUN mode, no admin prompt, because the root supervisor started with
    /// the tunnel sends the signal when `core.reload` appears.
    pub(crate) fn run(self) -> Result<(), String> {
        let check = crate::platform::cmd(&self.singbox).args(["check", "-c"]).arg(&self.next).output().map_err(|e| e.to_string())?;
        if !check.status.success() {
            let _ = fs::remove_file(&self.next);
            let err = logs::strip_ansi(&String::from_utf8_lossy(&check.stderr));
            return Err(err.lines().last().unwrap_or("invalid configuration").to_string());
        }
        fs::rename(&self.next, self.dir.join("config.json")).map_err(|e| e.to_string())?;
        // Windows has no SIGHUP (and the PowerShell TUN supervisor no reload flag): reconnect.
        #[cfg(target_os = "windows")]
        {
            let _ = (self.elevated, self.pid);
            Err("reload needs a reconnect".into())
        }
        #[cfg(not(target_os = "windows"))]
        {
            if self.elevated {
                // The supervisor (platform::bash_supervised_script) polls for this file every 0.5 s.
                // A tunnel started by an older build has no such loop: the flag stays and we ask for a reconnect.
                let flag = self.dir.join("core.reload");
                fs::write(&flag, b"1").map_err(|e| e.to_string())?;
                let deadline = Instant::now() + Duration::from_secs(3);
                while flag.exists() && Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(100));
                }
                if flag.exists() {
                    let _ = fs::remove_file(&flag);
                    return Err("reload needs a reconnect".into());
                }
            } else {
                let sent = crate::platform::cmd("kill").args(["-HUP", &self.pid.to_string()]).stderr(Stdio::null()).status();
                if !sent.map(|s| s.success()).unwrap_or(false) {
                    return Err("reload needs a reconnect".into());
                }
            }
            Ok(())
        }
    }
}

/// The inputs of the last sing-box config `prepare_files` wrote (sidecar-adapted profiles).
#[derive(Clone)]
struct LastBuild {
    profiles: Vec<Value>,
    warp_chain: Option<Value>,
    routed: bool,
    mode: String,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

static ID_SEQ: AtomicU64 = AtomicU64::new(0);

/// Unique per process + call, so concurrent package writes/reads never share a temp folder.
/// Whether `disconnect` still has to signal the recorded core pid: not when it is the child we
/// just killed and reaped, and not when it is already gone (avoids "kill: No such process").
fn needs_kill(pid: u32, reaped: Option<u32>, alive: impl Fn(u32) -> bool) -> bool {
    pid > 0 && reaped != Some(pid) && alive(pid)
}

/// `runtime.error` when the TUN core died because another V2Open copy sharing the data folder
/// (e.g. the installed app and a dev build) started its own tunnel in its place.
pub const TUNNEL_TAKEN_OVER: &str = "another V2Open copy took over the tunnel";

/// The sing-box pid the TUN supervisor wrote to `core.pid` (0 when missing or unreadable).
fn tunnel_pidfile_pid(dir: &Path) -> u32 {
    fs::read_to_string(dir.join("core.pid")).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

/// Whether this core may delete `core.hold` (which stops the TUN supervisor). The data folder can
/// be shared by two V2Open copies; deleting the hold of the other copy's live tunnel kills it.
/// Allowed when no live tunnel is recorded, or the recorded one is ours.
#[cfg_attr(target_os = "android", allow(dead_code))]
fn may_release_hold(own_pid: u32, file_pid: u32, alive: impl Fn(u32) -> bool) -> bool {
    file_pid == 0 || (own_pid > 0 && file_pid == own_pid) || !alive(file_pid)
}

/// [`may_release_hold`], or the hold holds our own start's token (`core.hold`'s content).
#[cfg_attr(target_os = "android", allow(dead_code))]
fn hold_releasable(content: &str, own_token: &str, own_pid: u32, file_pid: u32, alive: impl Fn(u32) -> bool) -> bool {
    (!own_token.is_empty() && content.trim() == own_token) || may_release_hold(own_pid, file_pid, alive)
}

/// Whether our dead TUN core was replaced by another copy's live one (see `TUNNEL_TAKEN_OVER`).
fn tunnel_taken_over(own_pid: u32, file_pid: u32, alive: impl Fn(u32) -> bool) -> bool {
    own_pid > 0 && file_pid > 0 && file_pid != own_pid && alive(file_pid)
}

/// `runtime.error` while a dropped tunnel is being restarted (followed by the try and the error).
pub const RECONNECTING: &str = "the tunnel stopped; reconnecting";
/// Tries before giving up with "the tunnel stopped unexpectedly".
pub(crate) const RECONNECT_MAX_TRIES: u32 = 5;
/// A tunnel that stayed up this long after a reconnect starts a new streak of tries.
pub(crate) const RECONNECT_STABLE_SECS: u64 = 120;

/// Seconds before try `tries + 1` after try `tries` failed: 5, 10, 20, 40, then 60.
pub(crate) fn reconnect_delay(tries: u32) -> u64 {
    (5u64 << tries.saturating_sub(1).min(4)).min(60)
}

/// The most useful line about why sing-box stopped, from `core.log`: the supervisor's own exit
/// note, a FATAL or a panic.
pub(crate) fn tunnel_exit_reason(log: &str) -> Option<String> {
    log.lines()
        .rev()
        .take(400)
        .find(|l| l.contains("v2open: sing-box exited") || l.contains("FATAL") || l.contains("panic:"))
        .map(|l| logs::strip_ansi(l.trim()).chars().take(300).collect())
}

/// A library profile for a parsed node, with a new id and no test results yet.
pub(crate) fn new_profile(mut data: Value) -> Value {
    if data["link"].as_str().unwrap_or("").is_empty() {
        data["link"] = json!(build_link(&data));
    }
    json!({
        "id": id(),
        "remark": data["remark"],
        "protocol": data["protocol"],
        "address": data["address"],
        "port": data["port"],
        "ping": -1,
        "download_bps": -1,
        "upload_bps": -1,
        "locked": false,
        "created_at": now(),
        "link": data["link"],
        "data": data
    })
}

/// One `/traffic` line from sing-box's Clash API: bytes per second, and the totals since connect.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct TrafficSample {
    up: u64,
    down: u64,
    upload_total: u64,
    download_total: u64,
}

/// Resident memory of this process from `/proc/self/statm` (0 where there is none, e.g. macOS).
fn self_rss_bytes() -> u64 {
    statm_rss_bytes(&fs::read_to_string("/proc/self/statm").unwrap_or_default())
}

/// The second field of `statm` is resident pages; Android and Linux use 4 KiB pages.
fn statm_rss_bytes(statm: &str) -> u64 {
    statm.split_whitespace().nth(1).and_then(|p| p.parse::<u64>().ok()).unwrap_or(0) * 4096
}

/// First local SOCKS port of the xray fronts; [`XRAY_PORT_ALT`] while a phone switch replaces them.
pub(crate) const XRAY_PORT_BASE: u16 = 18080;
pub(crate) const XRAY_PORT_ALT: u16 = 18180;

fn id() -> String {
    let seq = ID_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{:x}{:x}{:x}", now(), std::process::id(), seq)
}

fn cmd_text(bin: &str, args: &[&str]) -> String {
    crate::platform::cmd(bin)
        .args(args)
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn defaults() -> Value {
    json!({
        "language": "en",
        "loglevel": "none",
        "logging_enabled": true,
        "stop_on_sleep": true,
        "socks_enabled": true,
        "socks_port": 10808,
        "http_enabled": true,
        "http_port": 10807,
        "lan_sharing": false,
        "clash_port": 9097,
        "mux_enabled": false,
        "mux_concurrency": 8,
        "allow_insecure": false,
        "prefer_ipv6": false,
        "memory_limit_mb": 30,
        "mode": "tun",
        "apply_system_proxy": true,
        "mtu": 1500,
        "include_local": false,
        "enforce_routes": false,
        "fragment_enabled": false,
        "fragment_packets": "tlshello",
        "fragment_length": "100-200",
        "fragment_interval": "10-20",
        "xray_noise_enabled": false,
        "xray_noises": [{"type": "rand", "packet": "10-20", "delay": "10-16", "apply_to": "ip"}],
        "warp_chain": false,
        "warp_chain_id": "",
        "domain_strategy": "AsIs",
        "route_only": true,
        "apple_direct": false,
        "routing_enabled": true,
        "sniffing": true,
        "geo_files_source": "v2fly/domain-list-community",
        "geoip_source": "v2fly/geoip",
        "geo_assets": [],
        "remote_dns": "https://1.1.1.1/dns-query",
        "domestic_dns": "223.5.5.5",
        "query_strategy": "prefer_ipv4",
        "dns_cache": true,
        "dns_split": "none",
        "routing_preset": "global",
        "final": "proxy",
        "block_udp_443": true,
        "bypass_lan": true,
        "hosts": {},
        "per_app_mode": "off",
        "per_app_list": [],
        "per_app_text": "",
        "per_app_packages": [],
        "start_on_boot": false,
        "allow_automation": false,
        "per_app_paths": {},
        "per_app_domains": {},
        "fake_dns": false,
        "kill_switch": false,
        "auto_reconnect": true,
        "smart_use_history": true,
        "on_demand": false,
        "on_demand_text": "",
        "net_combiner": false,
        "icloud": false,
        "selected_id": "",
        "user_agent": "Mozilla/5.0",
        "send_hwid": false,
        "hwid": id(),
        "auto_update": false,
        "geo_auto_update": false,
        "geo_auto_interval_hours": 24,
        "geo_last_auto_update": 0,
        "sub_auto_update": false,
        "sub_auto_interval_hours": 24,
        "sub_last_auto_update": 0,
        "sub_last_error": "",
        "smart_connect": false,
        "smart_strategy": "winner",
        "smart_interval": "1m",
        "smart_tolerance": 50,
        "probe_url": "https://www.gstatic.com/generate_204",
        "probe_interval": "1m",
        "observatory_enabled": false,
        "burst_observatory": false,
        "speed_mode": "http",
        "persist_tunnel": false,
        "reconnect_after_wake": false,
        "use_xray_tun": false,
        "include_all_networks": false,
        "include_apns": false,
        "include_cellular_services": false,
        "xhttp_optimization": "none",
        "speed_concurrency": 2,
        "lan_iface": "",
        "dns_disable_fallback": false,
        "dns_disable_fallback_if_match": false,
        "glassy": false,
        "connect_button_size": "medium",
        "theme": "dark",
        "app_icon": "default",
        "legacy_slider": false,
        "fab_fixed": false,
        "fab_home_only": false,
        "menu_bar": true,
        "hide_dock_icon": false,
        "app_update_check": true,
        "notify_disconnect": true,
        "notify_errors": true,
        "notify_subscription": true,
        "remote_dns_id": "",
        "domestic_dns_id": "",
        "dns_items": [],
        "mtu_optimize": false,
        "mtu_optimize_on_connect": false,
        "mtu_save_log": false,
        "min_upload_mtu": 38,
        "max_upload_mtu": 150,
        "min_download_mtu": 100,
        "max_download_mtu": 500,
        "mtu_test_parallelism": 16,
        "mtu_test_retries": 2,
        "mtu_test_timeout": 2,
        "mtu_last_result": 0,
        "xray_balancer_enabled": false,
        "xray_balancer_tag": "balancer",
        "xray_balancer_strategy": "random",
        "xray_balancer_selector": ["proxy"],
        "xray_balancers": [],
        "xray_policy_level": 0,
        "xray_policy_uplink_only": 0,
        "xray_policy_downlink_only": 0,
        "xray_policy_stats_user_uplink": false,
        "xray_policy_stats_user_downlink": false,
        "show_announcements": true,
        "speed_endpoint": "https://www.gstatic.com/generate_204",
        "speed_timeout": 8,
        "sort_by": "default",
        "throughput_test": false,
        "throughput_duration": 10,
        "auto_connect_best": false,
        "singbox_engine": "bundled",
        "active_route_set_id": ""
    })
}

/// Creates (truncates) `path` as this user. A file left read-only for us (e.g. root-owned after
/// an elevated TUN run wrote to it) is removed first: the folder is ours, so unlinking works.
pub(crate) fn create_user_file(path: &Path) -> std::io::Result<File> {
    match File::create(path) {
        Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
            fs::remove_file(path)?;
            File::create(path)
        }
        other => other,
    }
}

/// Removes `path` when it exists but this user cannot write it (sing-box would fail to start).
pub(crate) fn drop_unwritable(path: &Path) {
    if path.exists() {
        if let Err(err) = fs::OpenOptions::new().append(true).open(path) {
            if err.kind() == std::io::ErrorKind::PermissionDenied {
                let _ = fs::remove_file(path);
            }
        }
    }
}

impl Core {
    pub fn open(data_dir: PathBuf, singbox: PathBuf, rules: PathBuf) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        crate::local_auth::init(&data_dir);
        let bundled_singbox = singbox.clone();
        install_rules(&rules);
        seed_geo_files(&data_dir, &singbox);
        let path = data_dir.join("library.json");
        let mut core = Self {
            quality: quality::Store::load(&data_dir),
            path,
            singbox: bundled_singbox.clone(),
            bundled_singbox,
            rules,
            settings: defaults(),
            groups: Vec::new(),
            routes: Vec::new(),
            route_sets: Vec::new(),
            backups: Vec::new(),
            runtime: Runtime::default(),
            child: None,
            stop_traffic: Arc::new(Mutex::new(false)),
            traffic: Arc::new(Mutex::new(None)),
            bridges: crate::sidecar::Running { children: Vec::new(), stops: Vec::new(), elevated: Vec::new(), holds: Vec::new() },
            retiring: crate::sidecar::Running::new(),
            xray_port_base: XRAY_PORT_BASE,
            unlocked: HashSet::new(),
            hold_routes: false,
            hold_token: String::new(),
            reconnect_tries: 0,
            reconnect_at: 0,
            reconnect_ok_at: 0,
            reconnect_smart: false,
            scheduler_busy: false,
            last_save: std::cell::Cell::new(None),
            save_pending: std::cell::Cell::new(false),
            direct_bridge: 0,
            bypass: Vec::new(),
            last_build: None,
            moved_ports: Vec::new(),
        };
        core.load();
        crate::migrate::migrate_settings(&mut core.settings);
        crate::dns_items::ensure_dns_items(&mut core.settings);
        crate::xray_balancers::ensure_balancers(&mut core.settings);
        core.refresh_singbox_binary();
        core.ensure_unique_profile_ids();
        if core.move_openvpn_out_of_local() {
            core.save();
        }
        core.forget_session_pings();
        if core.singbox.exists() {
            if let Ok(out) = crate::platform::cmd(&core.singbox).arg("version").output() {
                core.runtime.core = String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or("").trim().to_string();
            }
        }
        core
    }

    fn load(&mut self) {
        self.read_library();
        if self.settings["icloud"].as_bool().unwrap_or(false) {
            self.merge_icloud();
        }
        if self.groups.is_empty() {
            self.groups.push(json!({
                "id": id(), "name": "Local", "kind": "local", "url": "", "pinned": false,
                "expanded": true, "locked": false, "announcement": "", "expire": 0,
                "upload": 0, "download": 0, "total": 0, "updated_at": 0, "profiles": []
            }));
            self.save();
        }
        crate::migrate::migrate_settings(&mut self.settings);
        crate::dns_items::ensure_dns_items(&mut self.settings);
        crate::xray_balancers::ensure_balancers(&mut self.settings);
        if crate::engines::migrate_legacy_layout(&self.data_dir()) {
            let up = crate::engines::engines_dir(&self.data_dir()).join(crate::engines::SINGBOX_UPSTREAM);
            if up.is_file() && self.settings["singbox_engine"].as_str().unwrap_or("bundled") == "bundled" {
                self.settings["singbox_engine"] = json!("upstream");
                self.save();
            }
        }
        self.refresh_singbox_binary();
        self.ensure_route_sets();
        self.load_routes_from_active_set();
    }

    fn merge_icloud(&mut self) {
        let Some(cloud) = crate::platform::icloud_library() else { return };
        if !cloud_newer(&cloud, &self.path) {
            return;
        }
        let Ok(text) = fs::read_to_string(&cloud) else { return };
        let Ok(data) = serde_json::from_str::<Value>(&text) else { return };
        let local_groups = self.groups.clone();
        if let Some(settings) = data.get("settings") {
            let mut merged = defaults();
            if let (Some(dst), Some(src)) = (merged.as_object_mut(), settings.as_object()) {
                for (k, v) in src { dst.insert(k.clone(), v.clone()); }
            }
            self.settings = merged;
        }
        self.groups = data["groups"].as_array().cloned().unwrap_or_default();
        if data.get("routes").is_some() {
            self.routes = data["routes"].as_array().cloned().unwrap_or_default();
        }
        for group in local_groups {
            let id = group["id"].as_str().unwrap_or("").to_string();
            let profiles = group["profiles"].as_array().cloned().unwrap_or_default();
            if let Some(existing) = self.groups.iter_mut().find(|g| g["id"].as_str() == Some(id.as_str())) {
                let have: std::collections::HashSet<String> = existing["profiles"].as_array().map(|a| a.iter().filter_map(|p| p["link"].as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
                if let Some(arr) = existing["profiles"].as_array_mut() {
                    for profile in profiles {
                        let link = profile["link"].as_str().unwrap_or("");
                        if link.is_empty() || !have.contains(link) { arr.push(profile); }
                    }
                }
            } else {
                self.groups.push(group);
            }
        }
        self.save();
    }

    fn ensure_unique_profile_ids(&mut self) {
        let mut changed = false;
        for group in &mut self.groups {
            let gid = group["id"].as_str().unwrap_or("").to_string();
            let mut seen = HashSet::new();
            let Some(arr) = group["profiles"].as_array_mut() else { continue };
            for profile in arr.iter_mut() {
                let pid = profile["id"].as_str().unwrap_or("").to_string();
                let duplicate = pid.is_empty() || pid == gid || seen.contains(&pid);
                if duplicate {
                    let new_id = id();
                    profile["id"] = json!(new_id.clone());
                    if let Some(data) = profile.get_mut("data").and_then(|d| d.as_object_mut()) {
                        data.insert("id".to_string(), json!(new_id));
                    }
                    changed = true;
                }
                seen.insert(profile["id"].as_str().unwrap_or("").to_string());
            }
        }
        if changed {
            self.save();
        }
    }

    fn forget_session_pings(&mut self) {
        for group in &mut self.groups {
            let Some(arr) = group["profiles"].as_array_mut() else { continue };
            for profile in arr {
                profile["ping"] = json!(-1);
            }
        }
    }

    fn read_library(&mut self) {
        if let Ok(text) = fs::read_to_string(&self.path) {
            if let Ok(data) = serde_json::from_str::<Value>(&text) {
                if let Some(settings) = data.get("settings").cloned() {
                    let mut merged = defaults();
                    if let (Some(dst), Some(src)) = (merged.as_object_mut(), settings.as_object()) {
                        for (k, v) in src {
                            dst.insert(k.clone(), v.clone());
                        }
                    }
                    self.settings = merged;
                }
                self.groups = data["groups"].as_array().cloned().unwrap_or_default();
                self.routes = data["routes"].as_array().cloned().unwrap_or_default();
                self.route_sets = data["route_sets"].as_array().cloned().unwrap_or_default();
                self.backups = data["backups"].as_array().cloned().unwrap_or_default();
            }
        }
    }

    fn save(&self) {
        self.quality.flush();
        self.last_save.set(Some(Instant::now()));
        self.save_pending.set(false);
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let data = json!({
            "settings": self.settings,
            "groups": self.groups,
            "routes": self.routes,
            "route_sets": self.route_sets,
            "backups": self.backups
        });
        let _ = fs::write(&self.path, serde_json::to_string_pretty(&data).unwrap_or_else(|_| "{}".into()));
        if self.settings["icloud"].as_bool().unwrap_or(false) {
            if let Some(cloud) = crate::platform::icloud_library() {
                let _ = fs::copy(&self.path, &cloud);
                self.write_icloud_catalog(cloud.parent().unwrap_or(Path::new(".")));
            }
        }
    }

    /// Writes the library unless it was written in the last [`SAVE_DEBOUNCE`]; then the write
    /// waits for the next `state` / `runtime` poll. Ping results use it: "Ping all" over 200
    /// configs rewrote the whole library (backups included) 200 times.
    pub(super) fn save_soon(&self) {
        match self.last_save.get() {
            Some(at) if at.elapsed() < SAVE_DEBOUNCE => self.save_pending.set(true),
            _ => self.save(),
        }
    }

    /// The write [`Core::save_soon`] put off, once it is due.
    fn flush_pending_save(&self) {
        if self.save_pending.get() && self.last_save.get().map_or(true, |at| at.elapsed() >= SAVE_DEBOUNCE) {
            self.save();
        }
    }

    pub fn state(&mut self) -> Value {
        let runtime = self.runtime_json();
        json!({
            "settings": self.settings,
            "groups": self.public_groups(),
            "routes": self.public_routes(),
            "route_sets": self.public_route_sets(),
            "geo_assets": self.list_geo_assets(),
            "backups": self.backups.iter().map(|b| json!({"id": b["id"], "name": b["name"]})).collect::<Vec<_>>(),
            "runtime": runtime
        })
    }

    /// The `runtime` part of [`Core::state`] alone (speeds, phase, timer): what a poll while
    /// connected needs, without serializing every group, route and geo file each second.
    pub fn runtime_json(&mut self) -> Value {
        self.flush_pending_save();
        self.pull_traffic();
        self.refresh_net();
        json!({
            "connected": self.runtime.connected,
            "phase": self.runtime.phase,
            "error": self.runtime.error,
            "upload_speed": self.runtime.upload_speed,
            "download_speed": self.runtime.download_speed,
            "upload_total": self.runtime.upload_total,
            "download_total": self.runtime.download_total,
            "memory": self.runtime_memory_bytes(),
            "core": self.runtime.core,
            "profile_name": self.runtime.profile_name,
            "smart": self.runtime.smart,
            "ssid": self.runtime.ssid,
            "network": self.runtime.net_kind,
            "interface": self.runtime.net_iface,
            "kill_switch": self.runtime.blackhole,
            "tunnel": self.runtime.tunnel,
            "engine": self.runtime.engine,
            "connected_at": self.runtime.connected_at,
            "moved_ports": self.moved_ports_json(),
            "config_path": self.path.parent().unwrap_or(Path::new(".")).join("config.json"),
            "log_path": self.path.parent().unwrap_or(Path::new(".")).join("core.log")
        })
    }

    /// Run an RPC. Network-bound methods are split by `plan` so the FFI layer can drop the
    /// global lock while they wait; here the three steps simply run back to back.
    pub fn call(&mut self, method: &str, args: &Value) -> Result<Value, String> {
        match self.plan(method, args)? {
            Plan::Done(value) => Ok(value),
            Plan::Job(job) => {
                let done = job.run();
                self.finish(done)
            }
            Plan::Normal => self.dispatch(method, args),
        }
    }

    pub(crate) fn dispatch(&mut self, method: &str, args: &Value) -> Result<Value, String> {
        match method {
            "state" => Ok(self.state()),
            "runtime" => Ok(self.runtime_json()),
            // Several settings in one write (Settings → Reset appearance wrote the library 7 times).
            "set_many" => {
                let values = args["values"].as_object().ok_or("missing values")?;
                for (key, value) in values {
                    self.settings[key] = value.clone();
                }
                self.save();
                Ok(self.state())
            }
            "set" => {
                let key = args["key"].as_str().ok_or("missing key")?;
                self.settings[key] = args["value"].clone();
                self.save();
                Ok(self.state())
            }
            "import" => {
                let password = args["password"].as_str().unwrap_or("");
                let group = args["group_id"].as_str();
                let file_name = args["file_name"].as_str().unwrap_or("").trim().to_string();
                let before = self.group_profile_counts();
                let before_ids = self.profile_ids();
                let notice = if let Some(data) = args["data"].as_str().filter(|s| !s.is_empty()) {
                    let bytes = base64_bytes(data)?;
                    self.import_npv(&bytes, group, password)?
                } else {
                    let text = args["text"].as_str().unwrap_or("");
                    if crate::npv::is_npv_text(text) {
                        self.import_npv(text.as_bytes(), group, password)?
                    } else {
                        // A whole library replaces every config, setting and route. It can arrive
                        // from a link or another app (deep link, share), so the user confirms first.
                        if library_payload(text).is_some() && !args["replace"].as_bool().unwrap_or(false) {
                            return Err(LIBRARY_CONFIRM.into());
                        }
                        self.import_text(text, group)?;
                        String::new()
                    }
                };
                if !file_name.is_empty() {
                    let source = match args["data"].as_str().filter(|s| !s.is_empty()) {
                        Some(data) => json!({"name": file_name, "data": data}),
                        None => json!({"name": file_name, "text": args["text"].as_str().unwrap_or("")}),
                    };
                    // Mark first: remember_source_file saves, so the profiles' `source_file` reaches disk too.
                    self.mark_source_file(&before_ids, &file_name);
                    self.remember_source_file(&before, source);
                }
                let mut state = self.state();
                if let Some(obj) = state.as_object_mut() {
                    obj.insert("import_note".into(), json!(notice));
                    // A subscription over plain http can be changed by anyone on the network path.
                    obj.insert("insecure_url".into(), json!(has_plain_http_url(args["text"].as_str().unwrap_or(""))));
                }
                Ok(state)
            }
            "subscribe" => {
                self.subscribe(args["name"].as_str().unwrap_or("Group"), args["url"].as_str().unwrap_or(""))?;
                Ok(self.state())
            }
            "connect" => {
                self.reconnect_tries = 0;
                if let Err(err) = self.connect(
                    args["id"].as_str().unwrap_or(""),
                    args["smart"].as_bool().unwrap_or(false),
                    args["group_id"].as_str().unwrap_or(""),
                ) {
                    self.quality_session(args["id"].as_str().unwrap_or(""), "connect_fail");
                    self.runtime.error = err.clone();
                    self.runtime.phase = "error".into();
                    self.runtime.connected = false;
                    return Err(err);
                }
                self.quality_session(args["id"].as_str().unwrap_or(""), "connect");
                Ok(self.state())
            }
            "disconnect" => {
                self.reconnect_tries = 0;
                self.disconnect()?;
                Ok(self.state())
            }
            "select" => {
                self.settings["selected_id"] = json!(args["id"].as_str().unwrap_or(""));
                self.save();
                Ok(self.state())
            }
            "delete" => {
                let id = args["id"].as_str().unwrap_or("");
                for group in &mut self.groups {
                    if let Some(arr) = group["profiles"].as_array_mut() {
                        arr.retain(|p| p["id"].as_str() != Some(id));
                    }
                }
                if self.settings["selected_id"].as_str() == Some(id) {
                    self.settings["selected_id"] = json!("");
                }
                self.save();
                Ok(self.state())
            }
            "clear_group" => {
                let gid = args["id"].as_str().unwrap_or("");
                self.clear_group(gid)?;
                Ok(self.state())
            }
            "restore_group" => {
                let group = args.get("group").cloned().ok_or("missing group")?;
                self.restore_group(group)?;
                Ok(self.state())
            }
            "ping" => {
                let bench = args["throughput"].as_bool().unwrap_or(false);
                if let Some(group) = args["group_id"].as_str() {
                    let ids: Vec<String> = self.groups.iter().find(|g| g["id"].as_str() == Some(group)).and_then(|g| g["profiles"].as_array()).map(|a| a.iter().filter_map(|p| p["id"].as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
                    for id in ids {
                        self.measure_profile(&id, bench)?;
                    }
                } else if let Some(id) = args["id"].as_str() {
                    self.measure_profile(id, bench)?;
                } else {
                    let ids: Vec<String> = self
                        .groups
                        .iter()
                        .flat_map(|g| g["profiles"].as_array())
                        .flat_map(|a| a.iter().filter_map(|p| p["id"].as_str().map(|s| s.to_string())))
                        .collect();
                    for id in ids {
                        self.measure_profile(&id, bench)?;
                    }
                }
                Ok(self.state())
            }
            "pick_best" => {
                let id = self.pick_best_profile(true)?;
                self.settings["selected_id"] = json!(id);
                self.save();
                Ok(json!({"id": id}))
            }
            "preset" => {
                self.apply_preset(args["name"].as_str().unwrap_or("global"));
                Ok(self.state())
            }
            "save_route" => {
                let route = args.get("route").cloned().unwrap_or_else(|| args.clone());
                self.save_route(&route)?;
                Ok(self.state())
            }
            "delete_route" => {
                let id = args["id"].as_str().unwrap_or("");
                self.routes.retain(|r| r["id"].as_str() != Some(id));
                self.persist_active_routes();
                self.save();
                Ok(self.state())
            }
            "toggle_route" => {
                let id = args["id"].as_str().unwrap_or("");
                let enabled = args["enabled"].as_bool();
                if let Some(rule) = self.routes.iter_mut().find(|r| r["id"].as_str() == Some(id)) {
                    let next = enabled.unwrap_or(!rule["enabled"].as_bool().unwrap_or(true));
                    rule["enabled"] = json!(next);
                    self.persist_active_routes();
                    self.save();
                }
                Ok(self.state())
            }
            "reorder_routes" => {
                self.reorder_routes(&args["ids"])?;
                Ok(self.state())
            }
            "select_route_set" => {
                let id = args["id"].as_str().unwrap_or("");
                self.select_route_set(id)?;
                Ok(self.state())
            }
            "create_route_set" => {
                let name = args["name"].as_str().unwrap_or("Set");
                let created = self.create_route_set(name)?;
                Ok(json!({ "state": self.state(), "id": created["id"] }))
            }
            "duplicate_route_set" => {
                let id = args["id"].as_str().unwrap_or("");
                let created = self.duplicate_route_set(id)?;
                Ok(json!({ "state": self.state(), "id": created["id"] }))
            }
            "delete_route_set" => {
                let id = args["id"].as_str().unwrap_or("");
                self.delete_route_set(id)?;
                Ok(self.state())
            }
            "rename_route_set" => {
                let id = args["id"].as_str().unwrap_or("");
                let name = args["name"].as_str().unwrap_or("");
                self.rename_route_set(id, name)?;
                Ok(self.state())
            }
            "set_singbox_engine" => {
                let mode = args["mode"].as_str().unwrap_or("bundled");
                if mode != "bundled" && mode != "upstream" {
                    return Err("mode must be bundled or upstream".into());
                }
                self.settings["singbox_engine"] = json!(mode);
                self.refresh_singbox_binary();
                if self.singbox.exists() {
                    if let Ok(out) = crate::platform::cmd(&self.singbox).arg("version").output() {
                        self.runtime.core =
                            String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or("").trim().to_string();
                    }
                }
                self.save();
                Ok(crate::engines::status(&self.bundled_singbox, &self.data_dir(), &self.singbox_engine_mode()))
            }
            "import_routes" => {
                let text = args["text"].as_str().unwrap_or("");
                let rules = parse_routes(text)
                    .or_else(|_| crate::routing::parse_clash_rules(text))?;
                if rules.is_empty() {
                    return Err("routing json is invalid".into());
                }
                let merge = args["merge"].as_bool().unwrap_or(false);
                if merge {
                    for rule in rules {
                        let _ = self.save_route(&rule);
                    }
                } else {
                    self.routes = rules;
                    self.settings["block_udp_443"] = json!(false);
                    self.settings["bypass_lan"] = json!(false);
                }
                self.persist_active_routes();
                self.save();
                Ok(self.state())
            }
            "engines_status" => {
                Ok(crate::engines::status(
                    &self.bundled_singbox,
                    &self.data_dir(),
                    &self.singbox_engine_mode(),
                ))
            }
            "engines_update" => {
                let target = args["target"].as_str().unwrap_or("xray");
                let mode = self.singbox_engine_mode();
                let status = crate::engines::update(&self.bundled_singbox, &self.data_dir(), target, &mode)?;
                self.refresh_singbox_binary();
                if let Ok(out) = crate::platform::cmd(&self.singbox).arg("version").output() {
                    self.runtime.core = String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or("").trim().to_string();
                }
                Ok(status)
            }
            "export_routes" => Ok(json!({"text": export_routes(&self.routes)})),
            "add_geo_asset" => {
                self.add_geo_asset(args["name"].as_str().unwrap_or(""), args["url"].as_str().unwrap_or(""))?;
                Ok(self.state())
            }
            "update_geo_asset" => {
                self.update_geo_asset(args["name"].as_str().unwrap_or(""))?;
                Ok(self.state())
            }
            "delete_geo_asset" => {
                self.delete_geo_asset(args["name"].as_str().unwrap_or(""))?;
                Ok(self.state())
            }
            "update_all_geo_assets" => {
                self.update_all_geo_assets()?;
                Ok(self.state())
            }
            "import_geo_asset_file" => {
                self.import_geo_asset_file(
                    args["path"].as_str().unwrap_or(""),
                    args["name"].as_str().unwrap_or(""),
                )?;
                Ok(self.state())
            }
            "import_hosts" => {
                self.import_hosts(args["text"].as_str().unwrap_or(""))?;
                Ok(self.state())
            }
            "save_dns_item" => {
                crate::dns_items::save_dns_item(&mut self.settings, args)?;
                self.save();
                Ok(self.state())
            }
            "delete_dns_item" => {
                crate::dns_items::delete_dns_item(&mut self.settings, args["id"].as_str().unwrap_or(""))?;
                self.save();
                Ok(self.state())
            }
            "set_active_dns" => {
                crate::dns_items::set_active_dns(
                    &mut self.settings,
                    args["role"].as_str().unwrap_or("remote"),
                    args["id"].as_str().unwrap_or(""),
                )?;
                self.save();
                Ok(self.state())
            }
            "save_xray_advanced" => {
                for key in [
                    "xray_policy_level",
                    "xray_policy_uplink_only",
                    "xray_policy_downlink_only",
                    "xray_policy_stats_user_uplink",
                    "xray_policy_stats_user_downlink",
                    "observatory_enabled",
                    "burst_observatory",
                    "probe_url",
                    "probe_interval",
                    "smart_interval",
                    "smart_tolerance",
                    "xray_noise_enabled",
                    "xray_noises",
                ] {
                    if let Some(value) = args.get(key) {
                        self.settings[key] = value.clone();
                    }
                }
                self.save();
                Ok(self.state())
            }
            "save_xray_balancer" => {
                crate::xray_balancers::save_balancer(&mut self.settings, args)?;
                self.save();
                Ok(self.state())
            }
            "delete_xray_balancer" => {
                crate::xray_balancers::delete_balancer(&mut self.settings, args["id"].as_str().unwrap_or(""))?;
                self.save();
                Ok(self.state())
            }
            "save_profile" => {
                self.save_profile(&args["profile"])?;
                Ok(self.state())
            }
            "warp_create" => {
                let license = args["license"].as_str().unwrap_or("").trim();
                if !license.is_empty() && !crate::warp::valid_license(license) {
                    return Err("invalid WARP license key".into());
                }
                let mut data = crate::warp::blank(args["name"].as_str().unwrap_or(""), license, args["wow"].as_bool().unwrap_or(false));
                crate::warp::complete(&mut data)?;
                data["link"] = json!(build_link(&data));
                let gid = self.groups[self.local_group_index()]["id"].as_str().unwrap_or("").to_string();
                self.insert_profile(&gid, data);
                let new_id = self.groups.iter().find(|g| g["id"].as_str() == Some(gid.as_str()))
                    .and_then(|g| g["profiles"].as_array()).and_then(|a| a.last()).and_then(|p| p["id"].as_str()).unwrap_or("").to_string();
                let mut state = self.state();
                state["created_id"] = json!(new_id);
                Ok(state)
            }
            "warp_register" => {
                let id = args["id"].as_str().unwrap_or("").to_string();
                let profile = self.find_profile(&id).ok_or("profile not found")?;
                let mut data = node_data(&profile);
                if data["protocol"].as_str() != Some("warp") {
                    return Err("not a WARP profile".into());
                }
                for key in ["private_key", "local_address", "peer_public_key", "reserved", "warp_id", "warp_token", "account_type"] {
                    data[key] = json!("");
                }
                data["warp_outer"] = json!({});
                crate::warp::complete(&mut data)?;
                self.store_profile_data(&id, data);
                Ok(self.state())
            }
            "warp_license" => {
                let id = args["id"].as_str().unwrap_or("").to_string();
                let license = args["license"].as_str().unwrap_or("").trim().to_string();
                if !crate::warp::valid_license(&license) {
                    return Err("invalid WARP license key".into());
                }
                let profile = self.find_profile(&id).ok_or("profile not found")?;
                let mut data = node_data(&profile);
                if data["private_key"].as_str().unwrap_or("").is_empty() {
                    crate::warp::complete(&mut data)?;
                }
                crate::warp::apply_license(data["warp_id"].as_str().unwrap_or(""), data["warp_token"].as_str().unwrap_or(""), &license)?;
                data["license"] = json!(license);
                self.store_profile_data(&id, data);
                Ok(self.state())
            }
            "backup" => {
                let mut item = self.backup_item();
                item["id"] = json!(id());
                self.backups.insert(0, item);
                self.save();
                Ok(self.state())
            }
            // The current backup without keeping it: what `export_backup` writes, for the phone's cloud folder.
            "backup_payload" => Ok(self.backup_item()),
            // Restore a backup file (an exported item or a bare payload) without adding it to `backups`.
            "restore_file" => {
                let path = args["path"].as_str().unwrap_or("");
                if path.is_empty() {
                    return Err("path is required".into());
                }
                let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
                let data: Value = serde_json::from_str(&text).map_err(|_| "not a V2Open backup".to_string())?;
                let payload = if data.get("payload").is_some() { data["payload"].clone() } else { data };
                if !payload.is_object() || (payload.get("settings").is_none() && payload.get("groups").is_none()) {
                    return Err("not a V2Open backup".into());
                }
                self.restore_payload(&payload);
                self.save();
                Ok(self.state())
            }
            "restore" => {
                let bid = args["id"].as_str().unwrap_or("");
                if let Some(item) = self.backups.iter().find(|b| b["id"].as_str() == Some(bid)).cloned() {
                    self.restore_payload(&item["payload"]);
                }
                Ok(self.state())
            }
            "reset" => {
                let hwid = self.settings["hwid"].clone();
                self.settings = defaults();
                self.settings["hwid"] = hwid;
                self.routes.clear();
                self.save();
                Ok(self.state())
            }
            "erase" => {
                self.groups = vec![json!({"id": id(), "name":"Local","kind":"local","url":"","pinned":false,"expanded":true,"locked":false,"announcement":"","expire":0,"upload":0,"download":0,"total":0,"updated_at":0,"profiles":[]})];
                self.settings["selected_id"] = json!("");
                self.quality.clear();
                self.save();
                Ok(self.state())
            }
            "logs" => {
                let kind = args["kind"].as_str().unwrap_or("error");
                if kind == "sidecar" {
                    Ok(self.sidecar_logs_payload())
                } else {
                    Ok(self.logs_payload(kind))
                }
            }
            "clear_logs" => {
                let dir = self.path.parent().unwrap_or(Path::new("."));
                for name in ["core.log", "error.log", "access.log", "dns.log", "tunnel.log"] {
                    let _ = fs::write(dir.join(name), "");
                }
                Ok(json!({"ok": true}))
            }
            "sidecar_logs" => Ok(self.sidecar_logs_payload()),
            "delete_backup" => {
                let id = args["id"].as_str().unwrap_or("");
                self.backups.retain(|b| b["id"].as_str() != Some(id));
                self.save();
                Ok(self.state())
            }
            "rename_backup" => {
                let id = args["id"].as_str().unwrap_or("");
                let name = args["name"].as_str().unwrap_or("").trim();
                if name.is_empty() {
                    return Err("backup name is required".into());
                }
                if let Some(item) = self.backups.iter_mut().find(|b| b["id"].as_str() == Some(id)) {
                    item["name"] = json!(name);
                    self.save();
                }
                Ok(self.state())
            }
            "export_backup" => {
                let id = args["id"].as_str().unwrap_or("");
                let path = args["path"].as_str().unwrap_or("");
                if path.is_empty() {
                    return Err("path is required".into());
                }
                let item = self.backups.iter().find(|b| b["id"].as_str() == Some(id)).ok_or("backup not found")?;
                fs::write(path, serde_json::to_string_pretty(item).unwrap_or_else(|_| "{}".into())).map_err(|e| e.to_string())?;
                Ok(json!({"path": path}))
            }
            "import_backup" => {
                let path = args["path"].as_str().unwrap_or("");
                let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
                let data: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                if data.get("payload").is_some() {
                    let mut item = data;
                    if item["id"].as_str().unwrap_or("").is_empty() {
                        item["id"] = json!(id());
                    }
                    if item["name"].as_str().unwrap_or("").is_empty() {
                        item["name"] = json!(now().to_string());
                    }
                    self.backups.insert(0, item);
                } else {
                    self.restore_payload(&data);
                    self.backups.insert(0, json!({"id": id(), "name": now().to_string(), "payload": data}));
                }
                self.save();
                Ok(self.state())
            }
            "export_package" => {
                let path = args["path"].as_str().unwrap_or("");
                let password = args["password"].as_str().unwrap_or("");
                if path.is_empty() {
                    return Err("path is required".into());
                }
                let payload = self.package_catalog_with(args);
                write_v2box_zip(path, password, &payload)?;
                Ok(json!({"path": path, "format": "v2box", "files": payload["catalog"].as_object().map(|o| o.len()).unwrap_or(0), "password": !password.is_empty()}))
            }
            "export_group" => {
                let gid = args["id"].as_str().unwrap_or("");
                let path = args["path"].as_str().unwrap_or("");
                let group = self.groups.iter().find(|g| g["id"].as_str() == Some(gid)).ok_or("group not found")?;
                let links: Vec<String> = group["profiles"].as_array().cloned().unwrap_or_default().iter().filter_map(|p| {
                    let link = p["link"].as_str().unwrap_or("").trim();
                    if link.is_empty() { None } else { Some(link.to_string()) }
                }).collect();
                let text = links.join("\n");
                if !path.is_empty() {
                    fs::write(path, &text).map_err(|e| e.to_string())?;
                }
                Ok(json!({"text": text, "count": links.len(), "path": path}))
            }
            "group_share" => {
                let gid = args["id"].as_str().unwrap_or("");
                self.group_share(gid)
            }
            "export_ovpn" => {
                let id = args["id"].as_str().unwrap_or("");
                self.export_ovpn(id, args["path"].as_str().unwrap_or(""))
            }
            "save_profile_file" => {
                let id = args["id"].as_str().unwrap_or("");
                self.save_profile_file(id, args["path"].as_str().unwrap_or(""))
            }
            "save_group_file" => {
                let gid = args["id"].as_str().unwrap_or("");
                let index = args["index"].as_u64().unwrap_or(0) as usize;
                let path = args["path"].as_str().unwrap_or("");
                self.save_group_file(gid, index, path)
            }
            "pin_group" => {
                let gid = args["id"].as_str().unwrap_or("");
                let pinned = args["pinned"].as_bool().unwrap_or(true);
                if let Some(group) = self.groups.iter_mut().find(|g| g["id"].as_str() == Some(gid)) {
                    group["pinned"] = json!(pinned);
                    self.save();
                }
                Ok(self.state())
            }
            "rename_group" => {
                let gid = args["id"].as_str().unwrap_or("");
                let name = args["name"].as_str().unwrap_or("");
                self.rename_group(gid, name)?;
                Ok(self.state())
            }
            "profile_json" => {
                let id = args["id"].as_str().unwrap_or("");
                let profile = self.find_profile(if id.is_empty() { self.settings["selected_id"].as_str().unwrap_or("") } else { id }).ok_or("no profile")?;
                let data = node_data(&profile);
                let xray = serde_json::to_string_pretty(&crate::xray::document(&self.settings, &data, &self.routes)).unwrap_or_else(|_| "{}".into());
                let sing = serde_json::to_string_pretty(&crate::builder::build_config(&self.settings, &[data.clone()], &self.routes, &self.rules, "proxy").unwrap_or(json!({}))).unwrap_or_else(|_| "{}".into());
                Ok(json!({"xray": xray, "singbox": sing, "link": data["link"]}))
            }
            "import_package" => {
                let path = args["path"].as_str().unwrap_or("");
                let password = args["password"].as_str().unwrap_or("");
                let allow_foreign = args["allow_foreign"].as_bool().unwrap_or(false);
                let bytes = fs::read(path).map_err(|e| e.to_string())?;
                let data: Value = if bytes.starts_with(b"V2OPEN1") {
                    let plain = crate::vault::open(password, &bytes)?;
                    serde_json::from_slice(&plain).map_err(|e| e.to_string())?
                } else if bytes.starts_with(b"PK") {
                    match unzip_library(password, &bytes).or_else(|_| unzip_library("", &bytes))? {
                        ZipPayload::Json(plain) => serde_json::from_slice(&plain).or_else(|_| serde_json::from_str(&String::from_utf8_lossy(&plain))).map_err(|e| e.to_string())?,
                        ZipPayload::Links(text) => {
                            self.import_text(&text, None)?;
                            let mut st = self.state();
                            if let Some(obj) = st.as_object_mut() {
                                obj.insert("import_note".into(), json!(""));
                            }
                            return Ok(st);
                        }
                    }
                } else {
                    serde_json::from_slice(&bytes).or_else(|_| {
                        serde_json::from_str(&String::from_utf8_lossy(&bytes))
                    }).map_err(|e| e.to_string())?
                };
                let payload = if data.get("catalog").is_some() {
                    self.flatten_catalog(&data)
                } else if data.get("payload").is_some() {
                    data["payload"].clone()
                } else {
                    data
                };
                let foreign = payload["device_id"].as_str().or_else(|| payload["meta"]["device_id"].as_str()).unwrap_or("");
                let mine = self.settings["hwid"].as_str().unwrap_or("");
                if !foreign.is_empty() && !mine.is_empty() && foreign != mine && !allow_foreign {
                    return Err("this backup belongs to another device".into());
                }
                let allowed = payload["allowed_ids"].as_array().or_else(|| payload["meta"]["allowed_ids"].as_array());
                if let Some(ids) = allowed {
                    let listed: Vec<String> = ids.iter().filter_map(|v| v.as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()).collect();
                    if !listed.is_empty() && !listed.iter().any(|id| id == mine) && !allow_foreign {
                        return Err("this backup is locked to other device ids".into());
                    }
                }
                let expires = payload["expires_at"].as_u64().or_else(|| payload["meta"]["expires_at"].as_u64()).unwrap_or(0);
                if expires > 0 && now() > expires {
                    return Err("this backup has expired".into());
                }
                let note = payload["note"].as_str().or_else(|| payload["meta"]["note"].as_str()).unwrap_or("").trim().to_string();
                self.restore_payload(&payload);
                let mut st = self.state();
                if let Some(obj) = st.as_object_mut() {
                    obj.insert("import_note".into(), json!(note));
                }
                Ok(st)
            }
            "share_locked" => {
                let path = args["path"].as_str().unwrap_or("");
                let password = args["password"].as_str().unwrap_or("");
                let id = args["id"].as_str().unwrap_or("");
                let gid = args["group_id"].as_str().unwrap_or("");
                let mut catalog = self.package_catalog_with(args);
                if !id.is_empty() || !gid.is_empty() {
                    let groups: Vec<Value> = self.groups.iter().filter_map(|group| {
                        if !gid.is_empty() && group["id"].as_str() != Some(gid) {
                            return None;
                        }
                        let mut group = group.clone();
                        if !id.is_empty() {
                            let profiles: Vec<Value> = group["profiles"]
                                .as_array()
                                .cloned()
                                .unwrap_or_default()
                                .into_iter()
                                .filter(|p| p["id"].as_str() == Some(id))
                                .collect();
                            if profiles.is_empty() {
                                return None;
                            }
                            group["profiles"] = json!(profiles);
                        }
                        Some(group)
                    }).collect();
                    catalog["groups"] = json!(groups.clone());
                    catalog["catalog"]["groups.json"] = json!(groups);
                }
                let text = share_locked_text(&catalog);
                if path.is_empty() {
                    return Ok(json!({"text": text, "format": "v2box", "password": !password.is_empty()}));
                }
                write_v2box_zip(path, password, &catalog)?;
                Ok(json!({"path": path, "format": "v2box", "text": text, "password": !password.is_empty()}))
            }
            "update_group" => {
                let id = args["id"].as_str().unwrap_or("");
                if id.is_empty() {
                    self.refresh_remote_groups()?;
                } else {
                    self.update_group(id)?;
                }
                Ok(self.state())
            }
            "set_group_url" => {
                self.set_group_url(args["id"].as_str().unwrap_or(""), args["url"].as_str().unwrap_or(""))?;
                Ok(self.state())
            }
            "prepare" => self.prepare(
                args["id"].as_str().unwrap_or(""),
                args["smart"].as_bool().unwrap_or(false),
                args["group_id"].as_str().unwrap_or(""),
                args["keep_alive"].as_bool().unwrap_or(false),
            ),
            "diagnostics" => self.diagnostics(&args),
            // Clash API calls run outside the core lock (`offlock.rs`); `call` never reaches here for them.
            "clash_status" | "clash_select" | "clash_close" | "clash_delay" => self.clash_call(method, args)?.run(),
            "about" => self.about_info(),
            "demand_action" => Ok(self.demand_decision(args["kind"].as_str().unwrap_or(""), args["ssid"].as_str().unwrap_or(""))),
            "mobile_config" => self.mobile_config(
                args["id"].as_str().unwrap_or(""),
                args["smart"].as_bool().unwrap_or(false),
                args["group_id"].as_str().unwrap_or(""),
                args["xray_bin"].as_str().unwrap_or(""),
                args["tools_dir"].as_str().unwrap_or(""),
            ),
            "recover" => Ok(self.recover_after_crash()),
            "mark_connected" => {
                self.runtime.connected = true;
                self.runtime.phase = "connected".into();
                self.runtime.connected_at = now();
                self.runtime.tunnel = "system".into();
                self.runtime.error.clear();
                // A reconnect try worked: a drop within RECONNECT_STABLE_SECS continues the streak.
                if self.reconnect_tries > 0 {
                    self.reconnect_ok_at = now();
                }
                let id = args["id"].as_str().unwrap_or("");
                self.quality_session(id, "connect");
                if id.is_empty() && self.runtime.smart {
                    self.runtime.profile_name = "Smart".into();
                } else if let Some(profile) = self.find_profile(if id.is_empty() { self.settings["selected_id"].as_str().unwrap_or("") } else { id }) {
                    self.runtime.profile_name = profile["remark"].as_str().unwrap_or("").to_string();
                }
                self.watch_traffic();
                // A switch on the phone: the new tunnel runs, so the old one's helpers can go.
                crate::sidecar::stop(&mut self.retiring);
                Ok(self.state())
            }
            "tunnel_dropped" => Ok(self.tunnel_dropped(args["reason"].as_str().unwrap_or(""))),
            "tunnel_health" => Ok(self.tunnel_health()),
            "quality" => self.quality_info(args["id"].as_str().unwrap_or("")),
            // Split in `offlock.rs` (the probes run without the lock); this path is for completeness.
            "scan_clean_ips" => Ok(self.scan_plan(&args)?.run()),
            "find_fragment" => Ok(self.fragment_plan(&args)?.run()),
            "fragment_apply" => {
                self.fragment_apply(&args)?;
                Ok(self.state())
            }
            "clean_ip_apply" => {
                self.clean_ip_apply(args["id"].as_str().unwrap_or(""), args["ip"].as_str().unwrap_or(""))?;
                Ok(self.state())
            }
            "quality_reset" => {
                self.quality.clear();
                Ok(json!({}))
            }
            "processes" => Ok(json!({"names": process_names()})),
            "tick" => {
                self.tick()?;
                Ok(self.state())
            }
            // Just the speeds and totals, for the Android VPN notification (every 2 s while connected).
            "traffic" => {
                self.pull_traffic();
                Ok(json!({
                    "connected": self.runtime.connected,
                    "upload_speed": self.runtime.upload_speed,
                    "download_speed": self.runtime.download_speed,
                    "upload_total": self.runtime.upload_total,
                    "download_total": self.runtime.download_total,
                }))
            }
            "speed" => self.speed_test(),
            "xray_json" => {
                let id = args["id"].as_str().unwrap_or("");
                let profile = self.find_profile(if id.is_empty() { self.settings["selected_id"].as_str().unwrap_or("") } else { id }).ok_or("no profile")?;
                Ok(json!({"text": serde_json::to_string_pretty(&crate::xray::document(&self.settings, &node_data(&profile), &self.routes)).unwrap_or_else(|_| "{}".into())}))
            }
            "seal" => {
                let password = args["password"].as_str().unwrap_or("");
                let payload = serde_json::to_vec(&json!({"settings": self.settings, "groups": self.groups, "routes": self.routes})).map_err(|e| e.to_string())?;
                let bytes = crate::vault::seal(password, &payload)?;
                if let Some(path) = args["path"].as_str().filter(|p| !p.is_empty()) {
                    fs::write(path, &bytes).map_err(|e| e.to_string())?;
                }
                Ok(json!({"path": args["path"], "bytes": bytes.len()}))
            }
            "unseal" => {
                let password = args["password"].as_str().unwrap_or("");
                let bytes = if let Some(path) = args["path"].as_str().filter(|p| !p.is_empty()) {
                    fs::read(path).map_err(|e| e.to_string())?
                } else {
                    base64_bytes(args["text"].as_str().unwrap_or(""))?
                };
                if bytes.starts_with(b"V2OPEN1") {
                    let plain = crate::vault::open(password, &bytes)?;
                    let data: Value = serde_json::from_slice(&plain).map_err(|_| "locked file did not contain a library".to_string())?;
                    self.restore_payload(&data);
                } else if bytes.starts_with(b"PK") {
                    match unzip_library(password, &bytes)? {
                        ZipPayload::Json(plain) => {
                let data: Value = serde_json::from_slice(&plain).map_err(|_| "locked file did not contain a library".to_string())?;
                self.restore_payload(&data);
                        }
                        ZipPayload::Links(text) => {
                            self.import_text(&text, None)?;
                        }
                    }
                } else {
                    return Err("the file is not a locked V2Open backup".into());
                }
                Ok(self.state())
            }
            "lock_group" => {
                let id = args["id"].as_str().unwrap_or("").to_string();
                let password = args["password"].as_str().unwrap_or("");
                if password.len() < 4 {
                    return Err("password is too short".into());
                }
                if let Some(group) = self.groups.iter_mut().find(|g| g["id"].as_str() == Some(id.as_str())) {
                    group["locked"] = json!(true);
                    group["lock_hash"] = json!(crate::vault::lock_hash(password));
                }
                self.unlocked.remove(&id);
                self.save();
                Ok(self.state())
            }
            "unlock_group" => {
                let id = args["id"].as_str().unwrap_or("");
                let password = args["password"].as_str().unwrap_or("");
                let hash = self.groups.iter().find(|g| g["id"].as_str() == Some(id)).and_then(|g| g["lock_hash"].as_str()).unwrap_or("").to_string();
                if !crate::vault::lock_matches(password, &hash) {
                    return Err("wrong password".into());
                }
                self.unlocked.insert(id.to_string());
                Ok(self.state())
            }
            other => Err(format!("unknown {other}")),
        }
    }

    fn import_npv(&mut self, bytes: &[u8], group_id: Option<&str>, password: &str) -> Result<String, String> {
        let mut opened = crate::npv::open_bytes(bytes, password)?;
        for node in opened.nodes.iter_mut() {
            node["origin"] = json!("npv");
        }
        if opened
            .nodes
            .iter()
            .any(|n| n["protocol"].as_str() == Some("subscription"))
        {
            self.store_nodes(opened.nodes, group_id)?;
            return Ok(opened.notice);
        }
        if group_id.is_none() {
            if let Some(url) = opened.subscription_url.as_ref().filter(|u| !u.is_empty()) {
                let name = crate::parser::subscribe_name_from_url(url);
                self.subscribe(&name, url)?;
                return Ok(opened.notice);
            }
        }
        let gid = group_id
            .map(|s| s.to_string())
            .unwrap_or_else(|| self.groups[self.local_group_index()]["id"].as_str().unwrap_or("").to_string());
        self.store_nodes(opened.nodes, Some(&gid))?;
        if let Some(url) = opened.subscription_url.filter(|u| !u.is_empty()) {
            let empty = self
                .groups
                .iter()
                .find(|g| g["id"].as_str() == Some(gid.as_str()))
                .and_then(|g| g["url"].as_str())
                .unwrap_or("")
                .trim()
                .is_empty();
            if empty {
                let _ = self.set_group_url(&gid, &url);
            }
        }
        Ok(opened.notice)
    }

    fn import_text(&mut self, text: &str, group_id: Option<&str>) -> Result<(), String> {
        let trimmed = text.trim();
        if let Some((payload, name)) = crate::parser::parse_hiddify_deeplink(trimmed) {
            return self.import_hiddify_payload(&payload, &name, group_id);
        }
        if let Some((url, name)) = crate::parser::parse_clash_deeplink(trimmed) {
            if let Some(gid) = group_id {
                return self.set_group_url(gid, &url).map(|_| ());
            }
            return self.subscribe(&name, &url);
        }
        if let Some(url) = crate::parser::parse_sub_scheme(trimmed) {
            if let Some(gid) = group_id {
                return self.set_group_url(gid, &url).map(|_| ());
            }
            let name = crate::parser::subscribe_name_from_url(&url);
            return self.subscribe(&name, &url);
        }
        if trimmed.starts_with("v2box://") || trimmed.starts_with("v2open://") {
            if let Ok(node) = parse_link(trimmed) {
                if node["protocol"].as_str() == Some("subscription") {
                    let url = node["address"].as_str().unwrap_or("");
                    if !url.is_empty() {
                        return self.subscribe(node["remark"].as_str().unwrap_or("Group"), url);
                    }
                }
            }
        }
        if let Some(url) = crate::parser::extract_subscription_url(trimmed) {
            if let Some(gid) = group_id {
                return self.set_group_url(gid, &url).map(|_| ());
            }
            let name = crate::parser::subscribe_name_from_url(&url);
            return self.subscribe(&name, &url);
        }
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            let url = trimmed.lines().next().unwrap_or(trimmed).trim();
            // `http://user:pass@host:port` (no path) is an HTTP proxy's share link, not a
            // subscription: it was fetched as one and failed with a connection error.
            if !crate::parser::looks_like_subscription_url(url) && parse_link(url).is_ok() {
                return self.import_nodes(trimmed, group_id);
            }
            let name = crate::parser::subscribe_name_from_url(url);
            return self.subscribe(&name, url);
        }
        if let Some(payload) = library_payload(trimmed) {
            let inner = payload.get("payload").unwrap_or(&payload);
            self.restore_payload(inner);
            return Ok(());
        }
        self.import_nodes(trimmed, group_id)
    }

    fn import_hiddify_payload(&mut self, payload: &str, name: &str, group_id: Option<&str>) -> Result<(), String> {
        let payload = payload.trim();
        if payload.starts_with("http://") || payload.starts_with("https://") {
            if let Some(gid) = group_id {
                return self.set_group_url(gid, payload).map(|_| ());
            }
            let title = if name.trim().is_empty() {
                crate::parser::subscribe_name_from_url(payload)
            } else {
                name.trim().to_string()
            };
            return self.subscribe(&title, payload);
        }
        if let Ok(node) = parse_link(payload) {
            if node["protocol"].as_str() == Some("subscription") {
                let url = node["address"].as_str().unwrap_or("");
                if !url.is_empty() {
                    return self.subscribe(name, url);
                }
            }
            self.store_nodes(vec![node], group_id)?;
            return Ok(());
        }
        self.import_nodes(payload, group_id)
    }

    fn import_nodes(&mut self, text: &str, group_id: Option<&str>) -> Result<(), String> {
        if crate::npv::is_npv_text(text) {
            self.import_npv(text.as_bytes(), group_id, "")?;
            return Ok(());
        }
        let nodes = parse_text(text);
        self.store_nodes(nodes, group_id)
    }

    fn store_nodes(&mut self, nodes: Vec<Value>, group_id: Option<&str>) -> Result<(), String> {
        if nodes.is_empty() {
            return Err("could not read that config".into());
        }
        let gid = group_id.map(|s| s.to_string()).unwrap_or_else(|| self.groups[self.local_group_index()]["id"].as_str().unwrap_or("").to_string());
        for node in nodes {
            if node["protocol"].as_str() == Some("subscription") {
                let url = node["address"].as_str().unwrap_or("");
                if !url.is_empty() {
                    self.subscribe(node["remark"].as_str().unwrap_or("Group"), url)?;
                }
            } else if group_id.is_none() && node["protocol"].as_str() == Some("openvpn") {
                let ovpn = self.openvpn_group_id();
                self.insert_profile(&ovpn, node);
            } else {
                self.insert_profile(&gid, node);
            }
        }
        Ok(())
    }

    fn insert_profile(&mut self, group_id: &str, data: Value) {
        let profile = new_profile(data);
        let link = profile["link"].as_str().unwrap_or("").to_string();
        if let Some(group) = self.groups.iter_mut().find(|g| g["id"].as_str() == Some(group_id)) {
            let profiles = group["profiles"].as_array_mut().unwrap();
            if !link.is_empty() && profiles.iter().any(|p| p["link"].as_str() == Some(link.as_str())) {
                return;
            }
            profiles.push(profile);
        }
        self.save();
    }

    fn public_routes(&self) -> Vec<Value> {
        self.routes
            .iter()
            .map(|rule| {
                let mut item = rule.clone();
                item["match"] = json!(matcher_text(rule));
                item
            })
            .collect()
    }

    fn apply_preset(&mut self, name: &str) {
        let bundle = preset(name);
        self.routes = bundle["rules"].as_array().cloned().unwrap_or_default();
        self.settings["routing_preset"] = json!(name);
        self.settings["final"] = bundle["final"].clone();
        self.settings["block_udp_443"] = bundle["block_udp_443"].clone();
        self.settings["dns_split"] = bundle["dns_split"].clone();
        if let Some(lan) = bundle.get("bypass_lan") {
            self.settings["bypass_lan"] = lan.clone();
        }
        self.persist_active_routes();
        self.save();
    }

    fn save_route(&mut self, raw: &Value) -> Result<(), String> {
        let Some(mut rule) = normalize_rule(raw.clone(), raw["id"].as_str().map(|s| s.to_string())) else {
            return Err("invalid route".into());
        };
        if rule["id"].as_str().unwrap_or("").is_empty() {
            rule["id"] = json!(id());
        }
        let rid = rule["id"].as_str().unwrap_or("").to_string();
        if let Some(existing) = self.routes.iter_mut().find(|item| item["id"].as_str() == Some(rid.as_str())) {
            *existing = rule;
        } else {
            self.routes.push(rule);
        }
        self.persist_active_routes();
        self.save();
        Ok(())
    }

    fn reorder_routes(&mut self, ids: &Value) -> Result<(), String> {
        let order: Vec<String> = ids
            .as_array()
            .ok_or("missing ids")?
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect();
        let mut next = Vec::new();
        for id in &order {
            if let Some(rule) = self.routes.iter().find(|r| r["id"].as_str() == Some(id.as_str())) {
                next.push(rule.clone());
            }
        }
        for rule in &self.routes {
            let id = rule["id"].as_str().unwrap_or("");
            if !order.iter().any(|item| item == id) {
                next.push(rule.clone());
            }
        }
        self.routes = next;
        self.persist_active_routes();
        self.save();
        Ok(())
    }

    fn singbox_engine_mode(&self) -> String {
        match self.settings["singbox_engine"].as_str().unwrap_or("bundled") {
            "upstream" => "upstream".into(),
            _ => "bundled".into(),
        }
    }

    fn refresh_singbox_binary(&mut self) {
        let mode = self.singbox_engine_mode();
        self.singbox = crate::engines::resolve_singbox(&self.bundled_singbox, &self.data_dir(), &mode);
    }

    fn ensure_route_sets(&mut self) {
        if self.route_sets.is_empty() {
            let sid = id();
            self.route_sets.push(json!({
                "id": sid,
                "name": "Default",
                "routes": self.routes,
                "updated_at": now()
            }));
            if self.settings["active_route_set_id"].as_str().unwrap_or("").is_empty() {
                self.settings["active_route_set_id"] = json!(sid);
            }
            return;
        }
        if self.settings["active_route_set_id"].as_str().unwrap_or("").is_empty() {
            if let Some(first) = self.route_sets.first() {
                if let Some(sid) = first["id"].as_str() {
                    self.settings["active_route_set_id"] = json!(sid);
                }
            }
        }
        if !self
            .route_sets
            .iter()
            .any(|s| s["id"].as_str() == self.settings["active_route_set_id"].as_str())
        {
            if let Some(first) = self.route_sets.first() {
                if let Some(sid) = first["id"].as_str() {
                    self.settings["active_route_set_id"] = json!(sid);
                }
            }
        }
    }

    fn load_routes_from_active_set(&mut self) {
        let active = self.settings["active_route_set_id"].as_str().unwrap_or("");
        if let Some(set) = self.route_sets.iter().find(|s| s["id"].as_str() == Some(active)) {
            self.routes = set["routes"].as_array().cloned().unwrap_or_default();
        }
    }

    fn active_route_set_index(&self) -> Option<usize> {
        let active = self.settings["active_route_set_id"].as_str().unwrap_or("");
        self.route_sets.iter().position(|s| s["id"].as_str() == Some(active))
    }

    /// `{name, payload}` of the current settings, groups and routes: a backup item without its id.
    fn backup_item(&mut self) -> Value {
        self.persist_active_routes();
        json!({
            "name": now().to_string(),
            "payload": {
                "settings": self.settings,
                "groups": self.groups,
                "routes": self.routes,
                "route_sets": self.route_sets
            }
        })
    }

    fn persist_active_routes(&mut self) {
        let routes = self.routes.clone();
        if let Some(idx) = self.active_route_set_index() {
            self.route_sets[idx]["routes"] = json!(routes);
            self.route_sets[idx]["updated_at"] = json!(now());
        }
        self.routes = routes;
    }

    fn select_route_set(&mut self, set_id: &str) -> Result<(), String> {
        if set_id.is_empty() {
            return Err("missing route set id".into());
        }
        let routes = self
            .route_sets
            .iter()
            .find(|s| s["id"].as_str() == Some(set_id))
            .ok_or_else(|| "route set not found".to_string())?["routes"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        self.settings["active_route_set_id"] = json!(set_id);
        self.routes = routes;
        self.save();
        Ok(())
    }

    fn create_route_set(&mut self, name: &str) -> Result<Value, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("name required".into());
        }
        let sid = id();
        self.route_sets.push(json!({
            "id": sid,
            "name": name,
            "routes": self.routes,
            "updated_at": now()
        }));
        self.save();
        Ok(json!({ "id": sid }))
    }

    fn duplicate_route_set(&mut self, set_id: &str) -> Result<Value, String> {
        let set = self
            .route_sets
            .iter()
            .find(|s| s["id"].as_str() == Some(set_id))
            .ok_or_else(|| "route set not found".to_string())?
            .clone();
        let sid = id();
        let mut copy = set;
        copy["id"] = json!(sid);
        let base = copy["name"].as_str().unwrap_or("Set");
        copy["name"] = json!(format!("{base} copy"));
        copy["updated_at"] = json!(now());
        self.route_sets.push(copy);
        self.save();
        Ok(json!({ "id": sid }))
    }

    fn delete_route_set(&mut self, set_id: &str) -> Result<(), String> {
        if self.route_sets.len() <= 1 {
            return Err("cannot delete the last route set".into());
        }
        let active = self.settings["active_route_set_id"].as_str().unwrap_or("");
        let was_active = active == set_id;
        self.route_sets.retain(|s| s["id"].as_str() != Some(set_id));
        if was_active {
            if let Some(first) = self.route_sets.first() {
                if let Some(sid) = first["id"].as_str() {
                    self.settings["active_route_set_id"] = json!(sid);
                    self.routes = first["routes"].as_array().cloned().unwrap_or_default();
                }
            }
        }
        self.save();
        Ok(())
    }

    fn rename_route_set(&mut self, set_id: &str, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("name required".into());
        }
        let Some(set) = self.route_sets.iter_mut().find(|s| s["id"].as_str() == Some(set_id)) else {
            return Err("route set not found".into());
        };
        set["name"] = json!(name);
        set["updated_at"] = json!(now());
        self.save();
        Ok(())
    }

    fn public_route_sets(&self) -> Vec<Value> {
        self.route_sets
            .iter()
            .map(|set| {
                json!({
                    "id": set["id"],
                    "name": set["name"],
                    "updated_at": set["updated_at"],
                    "rule_count": set["routes"].as_array().map(|a| a.len()).unwrap_or(0)
                })
            })
            .collect()
    }

    /// The xray executable: the phone app's `libxray.so` when it passed one, else the Mac's bundled one.
    fn xray_bin(&self) -> Result<PathBuf, String> {
        if !self.runtime.mobile_xray.is_empty() {
            let path = PathBuf::from(&self.runtime.mobile_xray);
            return if path.is_file() { Ok(path) } else { Err("xray core was not found".into()) };
        }
        xray_binary(&self.singbox)
    }

    fn data_dir(&self) -> PathBuf {
        self.path.parent().unwrap_or(Path::new(".")).to_path_buf()
    }

    fn import_hosts(&mut self, text: &str) -> Result<(), String> {
        let mut hosts = serde_json::Map::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split_whitespace();
            let Some(domain) = parts.next() else { continue };
            let ip = parts.collect::<Vec<_>>().join(" ");
            if ip.is_empty() {
                continue;
            }
            hosts.insert(domain.to_string(), json!(ip));
        }
        self.settings["hosts"] = json!(hosts);
        self.save();
        Ok(())
    }

    fn store_profile_data(&mut self, id: &str, mut data: Value) {
        data["link"] = json!(build_link(&data));
        for group in &mut self.groups {
            if let Some(arr) = group["profiles"].as_array_mut() {
                for item in arr.iter_mut().filter(|item| item["id"].as_str() == Some(id)) {
                    item["link"] = data["link"].clone();
                    item["address"] = data["address"].clone();
                    item["port"] = data["port"].clone();
                    item["data"] = data.clone();
                }
            }
        }
        self.save();
    }

    fn ensure_warp(&mut self, profiles: &mut [Value]) -> Result<(), String> {
        for profile in profiles.iter_mut() {
            if self.ensure_warp_profile(profile)? {
                if let Some(id) = profile["id"].as_str().filter(|s| !s.is_empty()) {
                    self.store_profile_data(id, profile.clone());
                }
            }
        }
        Ok(())
    }

    fn ensure_warp_profile(&mut self, profile: &mut Value) -> Result<bool, String> {
        if profile["protocol"].as_str() == Some("chain") {
            let hops = profile["chain"].as_array().cloned().unwrap_or_default();
            let mut updated = Vec::new();
            let mut changed = false;
            for hop in hops {
                let mut node = if let Some(link) = hop.as_str() {
                    parse_link(link)?
                } else if hop["protocol"].as_str().unwrap_or("").is_empty() {
                    if let Some(link) = hop["link"].as_str() {
                        parse_link(link)?
                    } else {
                        hop
                    }
                } else {
                    hop
                };
                changed |= self.ensure_warp_profile(&mut node)?;
                updated.push(node);
            }
            if changed {
                profile["chain"] = json!(updated);
            }
            return Ok(changed);
        }
        if !crate::warp::needs_registration(profile) {
            return Ok(false);
        }
        crate::warp::complete(profile).map_err(|e| format!("WARP registration failed: {e}"))?;
        Ok(true)
    }

    fn warp_chain_active(&self) -> bool {
        self.warp_chain_profile().is_some()
    }

    fn warp_chain_profile(&self) -> Option<Value> {
        if !self.settings["warp_chain"].as_bool().unwrap_or(false) {
            return None;
        }
        let id = self.settings["warp_chain_id"].as_str().unwrap_or("");
        let profile = self.find_profile(id)?;
        let data = node_data(&profile);
        (data["protocol"].as_str() == Some("warp")).then_some(data)
    }

    fn save_profile(&mut self, profile: &Value) -> Result<(), String> {
        let mut data = profile.clone();
        if data["protocol"].as_str() == Some("warp") {
            if let Some(existing) = data["id"].as_str().and_then(|id| self.find_profile(id)) {
                let stored = node_data(&existing);
                for (key, value) in stored.as_object().into_iter().flatten() {
                    if data.get(key).map(|v| v.is_null()).unwrap_or(true) {
                        data[key] = value.clone();
                    }
                }
            }
        }
        data["link"] = json!(build_link(&data));
        let remark = data["remark"].as_str().unwrap_or("").trim().to_string();
        let own_id = data["id"].as_str().unwrap_or("");
        if !remark.is_empty() {
            for group in &self.groups {
                for item in group["profiles"].as_array().cloned().unwrap_or_default() {
                    if item["id"].as_str() != Some(own_id) && item["remark"].as_str() == Some(remark.as_str()) {
                        return Err("remark already exists".into());
                    }
                }
            }
        }
        if let Some(existing) = data["id"].as_str().filter(|s| !s.is_empty()) {
            for group in &mut self.groups {
                if let Some(arr) = group["profiles"].as_array_mut() {
                    for item in arr.iter_mut() {
                        if item["id"].as_str() == Some(existing) {
                            item["remark"] = data["remark"].clone();
                            item["protocol"] = data["protocol"].clone();
                            item["address"] = data["address"].clone();
                            item["port"] = data["port"].clone();
                            item["link"] = data["link"].clone();
                            item["data"] = data.clone();
                        }
                    }
                }
            }
            self.save();
        } else {
            let gid = self.groups[self.local_group_index()]["id"].as_str().unwrap_or("").to_string();
            self.insert_profile(&gid, data);
        }
        Ok(())
    }

    fn profiles_for(&self, id: &str, smart: bool, group_id: &str) -> Vec<Value> {
        let selected = if id.is_empty() { self.settings["selected_id"].as_str().unwrap_or("") } else { id };
        let group_id = if group_id.is_empty() {
            self.settings["smart_group_id"].as_str().unwrap_or("")
        } else {
            group_id
        };
        if smart {
            let pool = if !group_id.is_empty() {
                self.groups.iter().find(|g| g["id"].as_str() == Some(group_id)).and_then(|g| g["profiles"].as_array()).cloned().unwrap_or_default()
            } else if !selected.is_empty() {
                self.groups.iter().find(|g| g["profiles"].as_array().unwrap_or(&Vec::new()).iter().any(|p| p["id"].as_str() == Some(selected))).and_then(|g| g["profiles"].as_array()).cloned().unwrap_or_default()
            } else {
                self.groups.iter().flat_map(|g| g["profiles"].as_array().cloned().unwrap_or_default()).collect()
            };
            return pool.into_iter().filter_map(|p| {
                let data = node_data(&p);
                let protocol = data["protocol"].as_str().unwrap_or("");
                if protocol == "subscription" { None } else { Some(data) }
            }).collect();
        }
        let one = self.find_profile(selected).or_else(|| self.groups.iter().flat_map(|g| g["profiles"].as_array().cloned().unwrap_or_default()).next());
        one.map(|p| vec![node_data(&p)]).unwrap_or_default()
    }

    fn race_profiles(&mut self, profiles: &mut Vec<Value>) {
        let prefer_ipv6 = self.settings["prefer_ipv6"].as_bool().unwrap_or(false);
        let targets: Vec<(String, String, u16)> = profiles
            .iter()
            .enumerate()
            .filter_map(|(index, profile)| {
                let host = profile["address"].as_str().unwrap_or("").trim().to_string();
                if host.is_empty() {
                    return None;
                }
                let port = profile["port"].as_u64().unwrap_or(443).clamp(1, 65535) as u16;
                Some((index.to_string(), host, port))
            })
            .collect();
        if targets.is_empty() {
            return;
        }
        let results = ping_race(&targets, prefer_ipv6);
        for (index_text, ms) in &results {
            let Ok(index) = index_text.parse::<usize>() else { continue };
            if let Some(profile) = profiles.get_mut(index) {
                profile["ping"] = json!(ms);
                if let Some(id) = profile["id"].as_str().map(|s| s.to_string()) {
                    self.set_ping(&id, *ms);
                }
            }
        }
        // Live pings weighed with each server's history (`smart_use_history`, app/quality.rs).
        profiles.sort_by(|a, b| Self::cmp_asc_metric(self.ranked_ping(a), self.ranked_ping(b)));
        if profiles.iter().any(|p| p["ping"].as_i64().unwrap_or(-1) > 0) {
            profiles.retain(|p| p["ping"].as_i64().unwrap_or(-1) > 0);
        }
        let strategy = self.settings["smart_strategy"].as_str().unwrap_or("winner");
        if strategy != "urltest" && !profiles.is_empty() {
            profiles.truncate(1);
        } else if strategy == "urltest" {
            profiles.truncate(8);
        }
    }

    fn find_profile(&self, id: &str) -> Option<Value> {
        for group in &self.groups {
            if let Some(arr) = group["profiles"].as_array() {
                if let Some(p) = arr.iter().find(|p| p["id"].as_str() == Some(id)) {
                    return Some(p.clone());
                }
            }
        }
        None
    }

    fn prepare(&mut self, id: &str, smart: bool, group_id: &str, keep_alive: bool) -> Result<Value, String> {
        let cfg = self.prepare_files(id, smart, "proxy", true, group_id, keep_alive)?;
        let use_xray = self.settings["use_xray_tun"].as_bool().unwrap_or(false);
        // Only when the extension will run this sing-box config, and not over a running tunnel.
        #[cfg(not(target_os = "android"))]
        if !keep_alive && !use_xray && self.direct_bridge == 0 {
            if let Err(err) = self.avoid_foreign_ports(&cfg) {
                crate::sidecar::stop(&mut self.bridges);
                return Err(err);
            }
        }
        let dns = self.settings["remote_dns"].as_str().unwrap_or("1.1.1.1");
        let host = dns.trim_start_matches("https://").trim_start_matches("tls://").split('/').next().unwrap_or(dns).split(':').next().unwrap_or(dns);
        let xray = cfg.with_file_name("xray.json");
        Ok(json!({
            "path": if use_xray { xray.display().to_string() } else { cfg.display().to_string() },
            "sing_path": cfg.display().to_string(),
            "xray_path": xray.display().to_string(),
            "engine": if use_xray { "xray" } else { "sing-box" },
            "socks_port": if self.direct_bridge > 0 {
                self.direct_bridge as u64
            } else if use_xray {
                10809
            } else {
                self.engine_port("socks_port") as u64
            },
            "tun_type": if use_xray { "gvisor" } else { "system" },
            "launch_core": self.direct_bridge == 0,
            "mtu": self.settings["mtu"].as_u64().unwrap_or(1500),
            "include_local": self.settings["include_local"].as_bool().unwrap_or(false),
            "include_all_networks": self.settings["include_all_networks"].as_bool().unwrap_or(false),
            "include_apns": self.settings["include_apns"].as_bool().unwrap_or(false),
            "include_cellular_services": self.settings["include_cellular_services"].as_bool().unwrap_or(false),
            "use_xray_tun": use_xray,
            "kill_switch": self.settings["kill_switch"].as_bool().unwrap_or(false),
            "dns": host,
            "on_demand": self.settings["on_demand"].as_bool().unwrap_or(false),
            "on_demand_text": self.settings["on_demand_text"].as_str().unwrap_or(""),
            "combiner": self.settings["net_combiner"].as_bool().unwrap_or(false),
            "persist": self.settings["persist_tunnel"].as_bool().unwrap_or(false),
            "singbox_bin": self.singbox.display().to_string(),
            "xray_bin": crate::engines::resolve_xray(&self.singbox, &self.data_dir()).display().to_string()
        }))
    }

    fn prepare_files(&mut self, id: &str, smart: bool, mode: &str, touch_selection: bool, group_id: &str, keep_alive: bool) -> Result<PathBuf, String> {
        let mut profiles = self.profiles_for(id, smart, group_id);
        if profiles.is_empty() {
            return Err("no profile".into());
        }
        if self.settings["warp_chain"].as_bool().unwrap_or(false) {
            let chain_id = self.settings["warp_chain_id"].as_str().unwrap_or("").trim();
            if chain_id.is_empty() {
                return Err("WARP chain is enabled but no WARP profile is selected".into());
            }
            let chain_profile = self.warp_chain_profile().ok_or_else(|| {
                "WARP chain is enabled but the selected WARP profile is missing or invalid".to_string()
            })?;
            if profiles.iter().any(|p| p["id"] == chain_profile["id"]) {
                return Err("WARP chain cannot use the same profile you are connecting to".into());
            }
        }
        let mut chain = self.warp_chain_profile();
        self.ensure_warp(&mut profiles)?;
        if let Some(mut link) = chain.take() {
            self.ensure_warp(std::slice::from_mut(&mut link))?;
            chain = Some(link);
        }
        if smart {
            self.race_profiles(&mut profiles);
        }
        if profiles.len() > 1 {
            // Each OpenVPN profile is its own root client; Smart keeps at most one, and only when nothing else is left.
            if profiles.iter().any(|p| p["protocol"].as_str() != Some("openvpn")) {
                profiles.retain(|p| p["protocol"].as_str() != Some("openvpn"));
            } else {
                profiles.truncate(1);
            }
        }
        if !group_id.is_empty() {
            self.settings["smart_group_id"] = json!(group_id);
        }
        if !keep_alive {
        self.disconnect()?;
        }
        let dir = self.path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let _ = fs::create_dir_all(&dir);
        let (extras, routed, stops) = self.front_xray(&mut profiles, &dir)?;
        for profile in profiles.iter_mut().filter(|p| p["protocol"].as_str() == Some("openvpn")) {
            let ips = crate::sidecar::openvpn_dial(profile);
            self.bypass.extend(ips);
        }
        for profile in profiles.iter().filter(|p| p["protocol"].as_str() == Some("naive")) {
            let host = profile["address"].as_str().unwrap_or("").to_string();
            let port = profile["port"].as_u64().unwrap_or(443).min(65535) as u16;
            self.bypass.extend(crate::xray::dial_addresses(&host, port));
        }
        let (profiles, mut running) = crate::sidecar::adapt_all(&profiles, &self.singbox, &dir.join("bridges"), &self.settings)?;
        running.children.extend(extras);
        running.stops.extend(stops);
        self.bridges = running;
        let last = LastBuild { profiles: profiles.clone(), warp_chain: chain, routed, mode: mode.to_string() };
        let config = match self.build_singbox(&last) {
            Ok(config) => config,
            Err(err) => {
                crate::sidecar::stop(&mut self.bridges);
                return Err(err);
            }
        };
        self.last_build = Some(last);
        let cfg = dir.join("config.json");
        fs::write(&cfg, serde_json::to_string_pretty(&config).unwrap_or_else(|_| "{}".into())).map_err(|e| e.to_string())?;
        if let Some(profile) = profiles.first() {
            let mut xray = crate::xray::document(&self.settings, profile, &self.routes);
            let logging = self.settings["logging_enabled"].as_bool().unwrap_or(true);
            xray["log"] = if logging {
                json!({
                    "loglevel": self.settings["loglevel"].as_str().unwrap_or("warning"),
                    "access": dir.join("access.log").display().to_string(),
                    "error": dir.join("error.log").display().to_string(),
                    "dnsLog": true
                })
            } else {
                json!({"loglevel": "none"})
            };
            let _ = fs::write(dir.join("xray.json"), serde_json::to_string_pretty(&xray).unwrap_or_else(|_| "{}".into()));
            for name in ["geoip.dat", "geosite.dat"] {
                if let Some(src) = bundled_geo(name, &self.singbox) {
                    let dest = dir.join(name);
                    if !dest.exists() {
                        let _ = fs::copy(src, dest);
                    }
                }
            }
            let _ = fs::OpenOptions::new().create(true).append(true).open(dir.join("access.log"));
            let _ = fs::OpenOptions::new().create(true).append(true).open(dir.join("error.log"));
            let _ = fs::OpenOptions::new().create(true).append(true).open(dir.join("dns.log"));
        }
        if !self.singbox.exists() {
            return Err("sing-box core was not found".into());
        }
        let check = crate::platform::cmd(&self.singbox).args(["check", "-c"]).arg(&cfg).output().map_err(|e| e.to_string())?;
        if !check.status.success() {
            let err = logs::strip_ansi(&String::from_utf8_lossy(&check.stderr));
            crate::sidecar::stop(&mut self.bridges);
            return Err(err.lines().last().unwrap_or("invalid configuration").to_string());
        }
        self.runtime.smart = profiles.len() > 1;
        self.runtime.profile_name = if self.runtime.smart {
            "Smart".into()
        } else {
            profiles[0]["remark"].as_str().unwrap_or("").into()
        };
        self.direct_bridge = if routed && profiles.len() == 1 {
            profiles[0]["port"].as_u64().unwrap_or(0) as u16
        } else {
            0
        };
        if touch_selection && !smart && !id.is_empty() {
            self.settings["selected_id"] = json!(id);
            self.save();
        }
        Ok(cfg)
    }

    fn front_xray(&mut self, profiles: &mut Vec<Value>, dir: &Path) -> Result<(Vec<std::process::Child>, bool, Vec<Arc<AtomicBool>>), String> {
        let binds = self.combiner_binds();
        let owns_routing = !profiles.is_empty() && profiles.iter().all(xray_capable) && !self.warp_chain_active();
        let settings = self.settings.clone();
        let routes = self.routes.clone();
        let mut children = Vec::new();
        let mut extras = Vec::new();
        let mut race_stops = Vec::new();
        let mut complete = owns_routing;
        self.bypass.clear();
        for (index, profile) in profiles.iter_mut().enumerate() {
            if !xray_capable(profile) {
                continue;
            }
            let mut origin = profile.clone();
            let host = origin["address"].as_str().unwrap_or("").to_string();
            let port = origin["port"].as_u64().unwrap_or(443).min(65535) as u16;
            self.bypass.extend(crate::xray::dial_addresses(&host, port));
            crate::xray::pin_reachable_address(&mut origin);
            if let Some(pinned) = origin["address"].as_str() {
                self.bypass.extend(crate::xray::dial_addresses(pinned, port));
            }
            let mut ports = Vec::new();
            for (bind_index, bind) in binds.iter().enumerate() {
                let port = self.xray_port_base + (index * 4 + bind_index) as u16;
                let bin = self.xray_bin()?;
                let cfg = dir.join(format!("xray-{index}-{bind_index}.json"));
                let rendered = if owns_routing {
                    crate::xray::routed_socks(&settings, &origin, &routes, port, bind.as_deref())
                } else {
                    crate::xray::local_socks(&settings, &origin, port, bind.as_deref())
                };
                fs::write(&cfg, serde_json::to_string(&rendered).unwrap_or_else(|_| "{}".into())).map_err(|e| e.to_string())?;
                let check = xray_cmd(&bin, &self.data_dir()).args(["run", "-test", "-c"]).arg(&cfg).output().map_err(|e| e.to_string())?;
                if !check.status.success() {
                    complete = false;
                    break;
                }
                let log = File::create(dir.join(format!("xray-{index}-{bind_index}.log"))).map_err(|e| e.to_string())?;
                let err = log.try_clone().map_err(|e| e.to_string())?;
                children.push(xray_cmd(&bin, &self.data_dir()).args(["run", "-c"]).arg(&cfg).stdout(Stdio::from(log)).stderr(Stdio::from(err)).spawn().map_err(|e| e.to_string())?);
                ports.push(port);
            }
            if ports.is_empty() {
                complete = false;
            }
            if ports.len() > 1 {
                match crate::sidecar::race(&ports) {
                    Ok((port, stop)) => {
                        *profile = socks_profile(&origin, port);
                        race_stops.push(stop);
                    }
                    Err(_) => {
                        if let Some(port) = ports.first() { *profile = socks_profile(&origin, *port); }
                        for port in ports.into_iter().skip(1) { extras.push(socks_profile(&origin, port)); }
                    }
                }
            } else if let Some(port) = ports.first() {
                *profile = socks_profile(&origin, *port);
            }
        }
        profiles.extend(extras);
        let started = !children.is_empty();
        if started {
            self.runtime.engine = "xray".into();
        }
        Ok((children, complete && started, race_stops))
    }

    fn combiner_binds(&self) -> Vec<Option<String>> {
        if !self.settings["net_combiner"].as_bool().unwrap_or(false) {
            return vec![None];
        }
        let status = crate::platform::status();
        let mut binds = Vec::new();
        if !status.wifi_iface.is_empty() { binds.push(Some(status.wifi_iface)); }
        if !status.cell_iface.is_empty() { binds.push(Some(status.cell_iface)); }
        if binds.len() < 2 { vec![None] } else { binds }
    }

    fn connect(&mut self, id: &str, smart: bool, group_id: &str) -> Result<(), String> {
        let mode = self.settings["mode"].as_str().unwrap_or("tun").to_string();
        let cfg = self.prepare_files(id, smart, &mode, true, group_id, false)?;
        self.runtime.phase = "connecting".into();
        self.runtime.error.clear();
        // An armed kill switch also blocks sing-box's own connection to the server (blackhole
        // routes on Linux and macOS, a firewall block rule on Windows): lift it for the attempt
        // and put it back if the attempt fails.
        let blocked = self.runtime.blackhole;
        if blocked {
            self.clear_blackhole();
        }
        let rearm = |core: &mut Self| {
            if blocked {
                core.arm_blackhole();
            }
        };
        // The previous engine may still hold the SOCKS / HTTP / Clash ports for a moment (or a
        // leftover or another app for good): sing-box would die with a bind error. A port another
        // app keeps is swapped for a free one in `cfg`.
        #[cfg(not(target_os = "android"))]
        if let Err(err) = self.free_engine_ports(&cfg) {
            crate::sidecar::stop(&mut self.bridges);
            rearm(self);
            return Err(err);
        }
        if mode == "tun" {
            self.disable_proxy();
            if let Err(err) = self.start_tun(&cfg) {
                crate::sidecar::stop(&mut self.bridges);
                rearm(self);
                return Err(logs::strip_ansi(&err));
            }
            self.runtime.elevated = true;
        } else if let Err(err) = self.start_user(&cfg) {
            crate::sidecar::stop(&mut self.bridges);
            rearm(self);
            return Err(logs::strip_ansi(&err));
        } else {
            self.runtime.elevated = false;
            if self.settings["apply_system_proxy"].as_bool().unwrap_or(true) {
                self.enable_proxy();
            }
        }
        self.runtime.connected = true;
        self.runtime.phase = "connected".into();
        self.runtime.connected_at = now();
        self.runtime.tunnel = if mode == "tun" { "admin".into() } else { "proxy".into() };
        self.runtime.upload_total = 0;
        self.runtime.download_total = 0;
        if !smart && !id.is_empty() {
            self.settings["selected_id"] = json!(id);
            self.save();
        }
        self.watch_traffic();
        Ok(())
    }

    /// The sing-box config for `last`'s profiles with the current settings, routes and rule sets.
    fn build_singbox(&self, last: &LastBuild) -> Result<Value, String> {
        let mut build_settings = self.settings.clone();
        for moved in &self.moved_ports {
            build_settings[moved.key] = json!(moved.to);
        }
        if let Some(link) = &last.warp_chain {
            build_settings["_warp_chain"] = link.clone();
        }
        // Windows / Linux ship no openvpn binary: OpenVPN runs inside sing-box (the extended
        // build's `openvpn-client` endpoint), like on Android.
        if crate::sidecar::openvpn_in_singbox(std::env::consts::OS) {
            build_settings["_openvpn_endpoint"] = json!(true);
        }
        // The system resolver (Shecan, the router, …): excluded apps keep using it for their own DNS.
        #[cfg(target_os = "macos")]
        {
            build_settings["_system_dns"] = json!(crate::diagnostics::parse_dns_nameservers(&cmd_text("scutil", &["--dns"])));
        }
        // Browser site rules also cover their service's other domains (chatgpt.com → openai.com, …).
        if build_settings["per_app_domains"].as_object().map_or(false, |m| !m.is_empty()) {
            if let Some(groups) = self.geosite_groups() {
                build_settings["per_app_domains"] = crate::builder::with_related_sites(&build_settings["per_app_domains"], &groups);
            }
        }
        let mut config = if last.routed {
            build_pipe(&build_settings, &last.profiles, &self.routes, &self.rules, &last.mode)
        } else {
            build_config(&build_settings, &last.profiles, &self.routes, &self.rules, &last.mode)
        }?;
        if last.mode == "tun" {
            exclude_tunnel_addresses(&mut config, &self.bypass);
        }
        Ok(config)
    }

    /// The service groups of `geosite.dat`: the updated copy in `geo/`, then the support folder,
    /// then the one bundled with the app. `None` when none can be read.
    fn geosite_groups(&self) -> Option<Vec<crate::geosite::Group>> {
        let dir = self.path.parent().unwrap_or(Path::new("."));
        [Some(self.geo_dir().join("geosite.dat")), Some(dir.join("geosite.dat")), bundled_geo("geosite.dat", &self.singbox)]
            .into_iter()
            .flatten()
            .filter_map(|path| fs::read(path).ok())
            .find_map(|bytes| crate::geosite::parse(&bytes).filter(|groups| !groups.is_empty()))
    }

    /// `reload_routing`, under the lock: rebuild the sing-box config for the running connection
    /// with the current settings and write it next to `config.json`. The slow part (sing-box check,
    /// signalling and waiting for the reload) runs without the lock: [`ReloadJob::run`].
    /// Errors with "reload needs a reconnect" when only a reconnect can apply the change
    /// (Packet Tunnel extension, or no config built by this core).
    pub(crate) fn reload_plan(&mut self) -> Result<ReloadJob, String> {
        if !self.runtime.connected {
            return Err("not connected".into());
        }
        let last = match (&self.last_build, self.runtime.tunnel.as_str()) {
            (Some(last), "admin" | "proxy") if self.runtime.pid > 0 => last.clone(),
            _ => return Err("reload needs a reconnect".into()),
        };
        let config = self.build_singbox(&last)?;
        let dir = self.path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let next = dir.join("config.next.json");
        fs::write(&next, serde_json::to_string_pretty(&config).unwrap_or_else(|_| "{}".into())).map_err(|e| e.to_string())?;
        Ok(ReloadJob { singbox: self.singbox.clone(), dir, next, pid: self.runtime.pid, elevated: self.runtime.elevated })
    }

    fn start_user(&mut self, cfg: &Path) -> Result<(), String> {
        let dir = self.path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let log_path = dir.join("core.log");
        let log = create_user_file(&log_path).map_err(|e| e.to_string())?;
        // A root TUN run may have left its FakeIP cache behind: the user's sing-box cannot open it.
        drop_unwritable(&dir.join("rulesets").join("fakeip.cache"));
        let err = log.try_clone().map_err(|e| e.to_string())?;
        let child = crate::platform::quiet(&mut Command::new(&self.singbox))
            .args(["run", "-c"])
            .arg(cfg)
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(err))
            .spawn()
            .map_err(|e| e.to_string())?;
        self.runtime.pid = child.id();
        self.child = Some(child);
        thread::sleep(std::time::Duration::from_millis(400));
        if let Some(child) = self.child.as_mut() {
            if let Ok(Some(_)) = child.try_wait() {
                let text = fs::read_to_string(&log_path).unwrap_or_default();
                return Err(text.lines().last().unwrap_or("core exited").to_string());
            }
        }
        Ok(())
    }

    #[cfg_attr(target_os = "android", allow(unused_variables))]
    fn start_tun(&mut self, cfg: &Path) -> Result<(), String> {
        let dir = self.path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let log = dir.join("core.log");
        let pidfile = dir.join("core.pid");
        // Create the log as the user: the root supervisor's `>>` would otherwise make it
        // root-owned, and a later proxy-mode connect could not open it.
        #[cfg(not(target_os = "android"))]
        let _ = create_user_file(&log);
        #[cfg(target_os = "macos")]
        {
            let script = dir.join("tun.sh");
            let hold = dir.join("core.hold");
            let cfg_s = cfg.display().to_string();
            // Our own token: an older supervisor still stopping leaves this start's files alone.
            self.hold_token = id();
            fs::write(&hold, self.hold_token.as_bytes()).map_err(|e| e.to_string())?;
            let body = crate::platform::bash_supervised_script(&self.singbox, &["run", "-c", &cfg_s], &log, &pidfile, std::process::id(), &hold, &self.hold_token);
            fs::write(&script, body).map_err(|e| e.to_string())?;
            let _ = crate::platform::cmd("chmod").args(["+x"]).arg(&script).status();
            // One admin prompt per run: later starts, stops and kill-switch changes reuse it.
            let result = crate::elevate::run(&format!("bash {}", crate::platform::sh_path(&script)));
            let failed = match result {
                Err(err) if err == crate::elevate::DENIED => Some("VPN permission was denied".to_string()),
                Err(err) => Some(err),
                // sing-box did not come up: the reason is the last line of its log.
                Ok(out) if !out.success() => {
                    let detail = fs::read_to_string(&log).unwrap_or_default();
                    let last = detail.lines().rev().find(|l| !l.trim().is_empty()).map(str::to_string);
                    Some(last.unwrap_or_else(|| if out.stderr.trim().is_empty() { "tunnel did not start".into() } else { out.stderr.trim().to_string() }))
                }
                Ok(_) => None,
            };
            if let Some(err) = failed {
                self.release_hold();
                return Err(err);
            }
            self.runtime.pid = fs::read_to_string(&pidfile).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
            if self.runtime.pid == 0 || !crate::platform::alive(self.runtime.pid) {
                self.release_hold();
                let detail = fs::read_to_string(&log).unwrap_or_default();
                let last = detail.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("tunnel did not start");
                return Err(last.to_string());
            }
        }
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        {
            // Same hold/token handshake as the Mac: the elevated supervisor (UAC PowerShell on
            // Windows, pkexec bash on Linux) stops sing-box once the hold is no longer ours.
            let hold = dir.join("core.hold");
            self.hold_token = id();
            fs::write(&hold, self.hold_token.as_bytes()).map_err(|e| e.to_string())?;
            match crate::desktop_os::start_tun(&self.singbox, cfg, &log, &pidfile, &hold, &self.hold_token) {
                Ok(pid) => self.runtime.pid = pid,
                Err(err) => {
                    self.release_hold();
                    return Err(err);
                }
            }
        }
        Ok(())
    }

    /// Deletes `core.hold` unless it belongs to another V2Open copy's live tunnel (`may_release_hold`).
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    fn release_hold(&self) {
        let dir = self.path.parent().unwrap_or(Path::new("."));
        let hold = dir.join("core.hold");
        let content = fs::read_to_string(&hold).unwrap_or_default();
        if hold_releasable(&content, &self.hold_token, self.runtime.pid, tunnel_pidfile_pid(dir), crate::platform::alive) {
            let _ = fs::remove_file(hold);
        }
    }

    fn disconnect(&mut self) -> Result<(), String> {
        // Any disconnect (user, On Demand, a reconnect's own restart) ends a pending retry.
        self.reconnect_at = 0;
        *self.stop_traffic.lock().unwrap() = true;
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        self.release_hold();
        crate::sidecar::stop(&mut self.bridges);
        crate::sidecar::stop(&mut self.retiring);
        let mut reaped = None;
        if let Some(mut child) = self.child.take() {
            reaped = Some(child.id());
            let _ = child.kill();
            let _ = child.wait();
        }
        if self.runtime.elevated && self.runtime.pid > 0 {
            #[cfg(any(target_os = "windows", target_os = "linux"))]
            {
                self.release_hold();
                crate::desktop_os::stop_tun(self.runtime.pid);
            }
            #[cfg(target_os = "macos")]
            {
                self.release_hold();
                let pid = self.runtime.pid;
                let deadline = Instant::now() + Duration::from_secs(3);
                while crate::platform::alive(pid) && Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(100));
                }
                if crate::platform::alive(pid) {
                    let _ = crate::elevate::run(&format!("kill {pid}"));
                }
            }
        } else if needs_kill(self.runtime.pid, reaped, crate::platform::alive) {
            crate::platform::kill_pid(self.runtime.pid);
        }
        self.runtime.pid = 0;
        self.runtime.elevated = false;
        self.disable_proxy();
        *self.traffic.lock().unwrap() = None;
        self.runtime.connected = false;
        self.runtime.phase = "idle".into();
        self.runtime.smart = false;
        self.runtime.upload_speed = 0;
        self.runtime.download_speed = 0;
        self.bypass.clear();
        self.moved_ports.clear();
        if !self.hold_routes {
            self.clear_blackhole();
        }
        Ok(())
    }

    fn watch_traffic(&mut self) {
        // A reconnect or reload without a disconnect: stop the previous watcher, then give the
        // new one its own flag (re-arming the shared one used to leave the old one running too).
        *self.stop_traffic.lock().unwrap() = true;
        self.stop_traffic = Arc::new(Mutex::new(false));
        *self.traffic.lock().unwrap() = None;
        let port = self.engine_port("clash_port");
        let flag = self.stop_traffic.clone();
        let sink = self.traffic.clone();
        thread::spawn(move || {
            let mut stream = None;
            for _ in 0..40 {
                if *flag.lock().unwrap() {
                    return;
                }
                if let Ok(s) = TcpStream::connect(("127.0.0.1", port)) {
                    stream = Some(s);
                    break;
                }
                thread::sleep(Duration::from_millis(250));
            }
            let Ok(mut stream) = stream.ok_or(()) else { return };
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let request = format!("GET /traffic HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {}\r\nConnection: keep-alive\r\n\r\n", crate::local_auth::secret());
            let _ = stream.write_all(request.as_bytes());
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            let mut upload_total: u64 = 0;
            let mut download_total: u64 = 0;
            while !*flag.lock().unwrap() {
                line.clear();
                if reader.read_line(&mut line).ok().unwrap_or(0) == 0 {
                    break;
                }
                let trimmed = line.trim();
                let Some(start) = trimmed.find('{') else { continue };
                if let Ok(value) = serde_json::from_str::<Value>(&trimmed[start..]) {
                    let up = value["up"].as_u64().unwrap_or(0);
                    let down = value["down"].as_u64().unwrap_or(0);
                    upload_total = upload_total.saturating_add(up);
                    download_total = download_total.saturating_add(down);
                    let mut slot = sink.lock().unwrap();
                    if *flag.lock().unwrap() {
                        break;
                    }
                    *slot = Some(TrafficSample { up, down, upload_total, download_total });
                }
            }
        });
    }

    fn pull_traffic(&mut self) {
        if !self.runtime.connected {
            return;
        }
        let sample = *self.traffic.lock().unwrap();
        if let Some(sample) = sample {
            self.runtime.upload_speed = sample.up;
            self.runtime.download_speed = sample.down;
            self.runtime.upload_total = sample.upload_total;
            self.runtime.download_total = sample.download_total;
        }
    }

    fn runtime_memory_bytes(&self) -> u64 {
        if self.runtime.pid > 0 {
            return crate::platform::process_rss_bytes(self.runtime.pid);
        }
        // The phone runs sing-box (libbox) inside the app: its memory is the app process's own.
        if self.runtime.connected && self.runtime.mobile {
            return self_rss_bytes();
        }
        0
    }

    #[cfg_attr(target_os = "android", allow(unused_variables))]
    fn enable_proxy(&self) {
        let host = "127.0.0.1";
        // After a crash `recover` checks these ports, not the settings: this connection may have moved.
        let used = json!([self.engine_port("socks_port"), self.engine_port("http_port")]);
        let _ = fs::write(self.support_dir().join(ports::PROXY_PORTS), used.to_string());
        let socks = self.engine_port("socks_port").to_string();
        let http = self.engine_port("http_port").to_string();
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        crate::desktop_os::enable_system_proxy(&self.support_dir(), host, &socks, &http, self.settings["socks_enabled"].as_bool().unwrap_or(true), self.settings["http_enabled"].as_bool().unwrap_or(true));
        #[cfg(target_os = "macos")]
        {
            if let Ok(out) = crate::platform::cmd("networksetup").arg("-listallnetworkservices").output() {
                let services: Vec<String> = String::from_utf8_lossy(&out.stdout).lines().skip(1).filter(|l| !l.is_empty() && !l.starts_with('*') && !l.starts_with("An asterisk")).map(|s| s.to_string()).collect();
                let backup_path = self.path.parent().unwrap_or(Path::new(".")).join("proxy-backup.json");
                if !backup_path.exists() {
                    let mut backup = json!({});
                    for service in &services {
                        backup[service] = json!({
                            "socks": mac_proxy(service, "getsocksfirewallproxy"),
                            "web": mac_proxy(service, "getwebproxy"),
                            "secure": mac_proxy(service, "getsecurewebproxy")
                        });
                    }
                    let _ = fs::write(&backup_path, backup.to_string());
                }
                for service in services {
                    if self.settings["socks_enabled"].as_bool().unwrap_or(true) {
                        let _ = crate::platform::cmd("networksetup").args(["-setsocksfirewallproxy", &service, host, &socks]).status();
                        let _ = crate::platform::cmd("networksetup").args(["-setsocksfirewallproxystate", &service, "on"]).status();
                    }
                    if self.settings["http_enabled"].as_bool().unwrap_or(true) {
                        let _ = crate::platform::cmd("networksetup").args(["-setwebproxy", &service, host, &http]).status();
                        let _ = crate::platform::cmd("networksetup").args(["-setsecurewebproxy", &service, host, &http]).status();
                        let _ = crate::platform::cmd("networksetup").args(["-setwebproxystate", &service, "on"]).status();
                        let _ = crate::platform::cmd("networksetup").args(["-setsecurewebproxystate", &service, "on"]).status();
                    }
                    let _ = crate::platform::cmd("networksetup").args(["-setproxybypassdomains", &service, "localhost", "127.0.0.1", "*.local"]).status();
                }
            }
        }
    }

    fn disable_proxy(&self) {
        let _ = fs::remove_file(self.support_dir().join(ports::PROXY_PORTS));
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        crate::desktop_os::disable_system_proxy(&self.support_dir());
        #[cfg(target_os = "macos")]
        {
            let backup_path = self.path.parent().unwrap_or(Path::new(".")).join("proxy-backup.json");
            if let Ok(text) = fs::read_to_string(&backup_path) {
                if let Ok(backup) = serde_json::from_str::<Value>(&text) {
                    if let Some(map) = backup.as_object() {
                        for (service, state) in map {
                            mac_restore(service, "setsocksfirewallproxy", "setsocksfirewallproxystate", &state["socks"]);
                            mac_restore(service, "setwebproxy", "setwebproxystate", &state["web"]);
                            mac_restore(service, "setsecurewebproxy", "setsecurewebproxystate", &state["secure"]);
                        }
                    }
                }
                let _ = fs::remove_file(backup_path);
            }
        }
    }

    fn public_groups(&self) -> Vec<Value> {
        let mut groups: Vec<Value> = self.groups.iter().map(|group| {
            let mut group = group.clone();
            let id = group["id"].as_str().unwrap_or("").to_string();
            let locked = group["locked"].as_bool().unwrap_or(false) && !self.unlocked.contains(&id);
            let mut families: Vec<&str> = Vec::new();
            if let Some(arr) = group["profiles"].as_array_mut() {
                for profile in arr {
                    let family = profile_family(profile);
                    if !families.contains(&family) {
                        families.push(family);
                    }
                    profile["family"] = json!(family);
                    profile["reliability"] = self.reliability_of(profile);
                }
            }
            group["families"] = json!(families);
            group["usage"] = group_usage(&group, now());
            if locked {
                if let Some(arr) = group["profiles"].as_array_mut() {
                    for profile in arr {
                        profile["link"] = json!("");
                        profile["data"] = json!({"locked": true});
                        profile["locked"] = json!(true);
                    }
                }
            }
            if let Some(obj) = group.as_object_mut() {
                obj.remove("lock_hash");
                let files = obj.remove("source_files").and_then(|f| f.as_array().map(|a| a.len())).unwrap_or(0);
                obj.insert("source_file_count".into(), json!(files));
            }
            group
        }).collect();
        groups.sort_by_key(|g| if g["pinned"].as_bool().unwrap_or(false) { 0 } else { 1 });
        groups
    }

    fn refresh_net(&mut self) {
        if now().saturating_sub(self.runtime.net_at) < 3 && !self.runtime.net_kind.is_empty() {
            return;
        }
        let status = crate::platform::status();
        self.runtime.ssid = status.ssid;
        self.runtime.net_kind = status.kind;
        self.runtime.net_iface = status.iface;
        self.runtime.net_at = now();
    }

    /// Whether the running sing-box is still up. Proxy mode's sing-box is our child: once it dies
    /// it stays a zombie (which `ps` still lists) until reaped, so a drop there was never seen.
    fn tunnel_alive(&mut self) -> bool {
        if let Some(child) = self.child.as_mut() {
            if child.id() == self.runtime.pid {
                return matches!(child.try_wait(), Ok(None));
            }
        }
        crate::platform::alive(self.runtime.pid)
    }

    /// "the tunnel stopped unexpectedly", with sing-box's last word on it when `core.log` has one.
    fn tunnel_stopped_error(&self) -> String {
        let log = fs::read_to_string(self.support_dir().join("core.log")).unwrap_or_default();
        match tunnel_exit_reason(&log) {
            Some(reason) => format!("the tunnel stopped unexpectedly: {reason}"),
            None => "the tunnel stopped unexpectedly".into(),
        }
    }

    /// Housekeeping every few seconds. Returns whether the auto-update schedulers may run
    /// (they do their downloads outside the lock, see `offlock`).
    fn tick(&mut self) -> Result<bool, String> {
        if self.settings["icloud"].as_bool().unwrap_or(false) {
            self.merge_icloud();
        }
        self.refresh_net();
        let kind = self.runtime.net_kind.clone();
        let ssid = self.runtime.ssid.clone();
        let previous = self.runtime.seen_iface.clone();
        let iface = self.runtime.net_iface.clone();
        self.runtime.seen_iface = iface.clone();
        if self.runtime.connected
            && self.runtime.pid > 0
            && now().saturating_sub(self.runtime.connected_at) > 3
            && !crate::platform::alive(self.runtime.pid)
            && tunnel_taken_over(self.runtime.pid, tunnel_pidfile_pid(self.path.parent().unwrap_or(Path::new("."))), crate::platform::alive)
        {
            // Another copy owns the tunnel now: do not reconnect (that would kill it in turn).
            self.runtime.connected = false;
            self.runtime.pid = 0;
            self.runtime.elevated = false;
            self.runtime.phase = "error".into();
            self.runtime.error = TUNNEL_TAKEN_OVER.into();
            return Ok(false);
        }
        let tunnel_dead = self.runtime.connected
            && self.runtime.pid > 0
            && now().saturating_sub(self.runtime.connected_at) > 3
            && !self.tunnel_alive();
        if tunnel_dead && self.settings["kill_switch"].as_bool().unwrap_or(false) {
            let id = self.settings["selected_id"].as_str().unwrap_or("").to_string();
            let smart = self.runtime.smart;
            if let Err(err) = self.connect(&id, smart, "") {
                self.arm_blackhole();
                self.runtime.connected = false;
                self.runtime.phase = "killswitch".into();
                self.runtime.error = format!("the tunnel stopped and the kill switch is blocking traffic: {err}");
            }
            return Ok(false);
        }
        if tunnel_dead {
            self.quality_session("", "drop");
        }
        if tunnel_dead && !self.settings["kill_switch"].as_bool().unwrap_or(false) {
            self.runtime.connected = false;
            if self.settings["auto_reconnect"].as_bool().unwrap_or(true) {
                // A drop soon after a reconnect continues the same streak, so a tunnel that
                // keeps dying is not restarted forever.
                if now().saturating_sub(self.reconnect_ok_at) > RECONNECT_STABLE_SECS {
                    self.reconnect_tries = 0;
                }
                self.reconnect_at = now();
                self.reconnect_smart = self.runtime.smart;
            } else {
                self.runtime.phase = "error".into();
                self.runtime.error = self.tunnel_stopped_error();
                return Ok(false);
            }
        }
        if self.reconnect_at > 0 && now() >= self.reconnect_at && !self.runtime.connected {
            self.reconnect_at = 0;
            if self.reconnect_tries >= RECONNECT_MAX_TRIES {
                self.runtime.phase = "error".into();
                self.runtime.error = self.tunnel_stopped_error();
                return Ok(false);
            }
            self.reconnect_tries += 1;
            let tries = self.reconnect_tries;
            let smart = self.reconnect_smart;
            let id = self.settings["selected_id"].as_str().unwrap_or("").to_string();
            let group = if smart { self.settings["smart_group_id"].as_str().unwrap_or("").to_string() } else { String::new() };
            match self.connect(&id, smart, &group) {
                Ok(()) => self.reconnect_ok_at = now(),
                Err(err) => {
                    self.runtime.connected = false;
                    self.runtime.phase = "reconnecting".into();
                    self.runtime.error = format!("{RECONNECTING} ({tries}/{RECONNECT_MAX_TRIES}): {err}");
                    self.reconnect_at = now() + reconnect_delay(tries);
                }
            }
            return Ok(false);
        }
        if self.settings["on_demand"].as_bool().unwrap_or(false) && self.runtime.phase != "killswitch" {
            if let Some(action) = demand_action(self.settings["on_demand_text"].as_str().unwrap_or(""), &kind, &ssid) {
                if action == "connect" && !self.runtime.connected {
                    let id = self.settings["selected_id"].as_str().unwrap_or("").to_string();
                    let _ = self.connect(&id, self.settings["smart_connect"].as_bool().unwrap_or(false), "");
                } else if action == "disconnect" && self.runtime.connected {
                    let _ = self.disconnect();
                    return Ok(false);
                }
            }
        }
        if self.settings["net_combiner"].as_bool().unwrap_or(false) && self.runtime.connected && !previous.is_empty() && !iface.is_empty() && iface != previous {
            let id = self.settings["selected_id"].as_str().unwrap_or("").to_string();
            let smart = self.runtime.smart;
            let _ = self.connect(&id, smart, "");
        }
        if std::env::var("V2OPEN_DAEMON").is_ok()
            && self.settings["persist_tunnel"].as_bool().unwrap_or(false)
            && !self.runtime.connected
            && self.runtime.phase != "killswitch"
        {
            let id = self.settings["selected_id"].as_str().unwrap_or("").to_string();
            let smart = self.settings["smart_connect"].as_bool().unwrap_or(false);
            if smart || !id.is_empty() {
                let _ = self.connect(&id, smart, "");
            }
        }
        Ok(true)
    }

    fn scheduler_due(last: u64, hours: u64) -> bool {
        now().saturating_sub(last) >= hours.max(1) * 3600
    }

    fn geo_auto_enabled(&self) -> bool {
        self.settings["geo_auto_update"]
            .as_bool()
            .unwrap_or_else(|| self.settings["auto_update"].as_bool().unwrap_or(false))
    }

    /// What the MTU search needs, copied out under the lock (see `offlock.rs`).
    pub(crate) fn mtu_probe(&self) -> MtuProbe {
        // On the phone the app's own sockets already go through the VPN, and the mobile tunnel
        // has no local HTTP inbound to aim at.
        let use_proxy = self.runtime.connected && !self.runtime.mobile;
        MtuProbe {
            url: self.settings["speed_endpoint"].as_str().unwrap_or("https://www.gstatic.com/generate_204").to_string(),
            timeout: Duration::from_secs(self.settings["speed_timeout"].as_u64().unwrap_or(8)),
            http_port: use_proxy.then(|| self.engine_port("http_port") as u64),
        }
    }

    /// Stores the payload `run_mtu_probe` found as the tunnel MTU.
    pub(crate) fn store_mtu(&mut self, best: usize) -> Value {
        let mtu = (best + MTU_OVERHEAD).clamp(576, 1500) as u64;
        self.settings["mtu"] = json!(mtu);
        self.settings["mtu_last_result"] = json!(mtu);
        self.save();
        json!({"mtu": mtu, "payload": best})
    }

    /// `mark_connected` runs the MTU search afterwards when `mtu_optimize_on_connect` is on and
    /// the app runs a tunnel (always on the phone).
    pub(crate) fn mtu_on_connect(&self) -> bool {
        self.settings["mtu_optimize_on_connect"].as_bool().unwrap_or(false)
            && (self.runtime.mobile || self.settings["mode"].as_str().unwrap_or("tun") == "tun")
    }

    /// `diagnostics {device?}`: the Mac reads the network with ifconfig / scutil / netstat / route;
    /// the phone app has none of them and passes what Android reports as `device` instead.
    fn diagnostics(&self, args: &Value) -> Result<Value, String> {
        let dir = self.path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let config = dir.join("config.json");
        let live = fs::read_to_string(&config).unwrap_or_default();
        let live = if live.len() > 24_000 {
            format!("{}…", &live[..24_000])
        } else {
            live
        };
        let (net, ifconfig, iface_rows, mut ifaces, proxy_raw, proxy, dns_text, dns_servers, routes_text, route_rows, gateway, route_iface) =
            if args["device"].is_object() {
                let facts = crate::diagnostics::device_facts(&args["device"]);
                let net = crate::platform::NetStatus {
                    kind: facts.network.clone(),
                    iface: facts.interface.clone(),
                    ssid: facts.ssid.clone(),
                    wifi_iface: if facts.network == "wifi" { facts.interface.clone() } else { String::new() },
                    ..Default::default()
                };
                let ifaces = crate::diagnostics::iface_names_from_rows(&facts.iface_rows);
                let dns_text = facts.dns_servers.iter().map(|ip| format!("nameserver {ip}")).collect::<Vec<_>>().join("\n");
                (net, String::new(), facts.iface_rows, ifaces, facts.proxy_raw, facts.proxy_info, dns_text, facts.dns_servers,
                 facts.routes_text, facts.route_rows, facts.gateway, facts.interface)
            } else {
                let net = crate::platform::status();
                let ifconfig = cmd_text("ifconfig", &["-u"]);
                let iface_rows = crate::diagnostics::parse_ifconfig(&ifconfig, &net.wifi_iface);
                let ifaces = crate::diagnostics::iface_names_from_rows(&iface_rows);
                let proxy_raw = cmd_text("scutil", &["--proxy"]);
                let proxy = crate::diagnostics::parse_scutil_proxy(&proxy_raw);
                let dns_text = cmd_text("scutil", &["--dns"]);
                let dns_servers = crate::diagnostics::parse_dns_nameservers(&dns_text);
                let routes_text = cmd_text("netstat", &["-nr", "-f", "inet"]);
                let route_rows = crate::diagnostics::parse_route_rows(&routes_text);
                let route_get = cmd_text("route", &["-n", "get", "default"]);
                let (gateway, route_iface) = crate::diagnostics::parse_default_route(&route_get);
                (net, ifconfig, iface_rows, ifaces, proxy_raw, proxy, dns_text, dns_servers, routes_text, route_rows, gateway, route_iface)
            };
        let device = args["device"].is_object();
        if ifaces.is_empty() && !device {
            ifaces = crate::platform::iface_names();
        }
        let tun = crate::diagnostics::tun_from_rows(&iface_rows);
        let selected = self.find_profile(self.settings["selected_id"].as_str().unwrap_or(""));
        let proto = selected
            .as_ref()
            .and_then(|p| p["protocol"].as_str())
            .unwrap_or("")
            .to_string();
        let host = selected
            .as_ref()
            .and_then(|p| p["address"].as_str())
            .unwrap_or("")
            .to_string();
        let port = selected
            .as_ref()
            .and_then(|p| p["port"].as_u64().or_else(|| p["port"].as_i64().map(|v| v as u64)))
            .unwrap_or(0);
        let endpoint = if host.is_empty() {
            String::new()
        } else if port == 0 {
            host.clone()
        } else {
            format!("{host}:{port}")
        };
        let profile_name = if !self.runtime.profile_name.is_empty() {
            self.runtime.profile_name.clone()
        } else {
            selected
                .as_ref()
                .and_then(|p| p["remark"].as_str())
                .unwrap_or("")
                .to_string()
        };
        let remote_id = self.settings["remote_dns_id"].as_str().unwrap_or("");
        let remote_item = crate::dns_items::item_by_id(&self.settings, remote_id).cloned();
        let vpn_dns = self.settings["remote_dns"].as_str().unwrap_or("").to_string();
        let vpn_dns_name = remote_item
            .as_ref()
            .and_then(|item| item["name"].as_str())
            .unwrap_or("")
            .to_string();
        let vpn_dns_type = remote_item
            .as_ref()
            .and_then(|item| item["type"].as_str())
            .unwrap_or("")
            .to_string();
        let mut bootstrap: Vec<String> = remote_item
            .as_ref()
            .map(|item| crate::dns_items::normalized_addresses(item))
            .unwrap_or_default();
        if let Some(item) = remote_item.as_ref() {
            let host = crate::dns_items::resolver_host(item);
            if crate::dns_items::is_ip(&host) && !bootstrap.iter().any(|ip| ip == &host) {
                bootstrap.push(host);
            }
        }
        if let Some(item) = crate::dns_items::item_by_id(
            &self.settings,
            self.settings["domestic_dns_id"].as_str().unwrap_or(""),
        ) {
            for ip in crate::dns_items::normalized_addresses(item) {
                if !bootstrap.iter().any(|existing| existing == &ip) {
                    bootstrap.push(ip);
                }
            }
        }
        if bootstrap.is_empty() {
            bootstrap = dns_servers.clone();
        }
        let files = [
            ("config.json", config.clone()),
            ("xray.json", dir.join("xray.json")),
            ("library.json", self.path.clone()),
            ("error.log", dir.join("error.log")),
            ("access.log", dir.join("access.log")),
            ("dns.log", dir.join("dns.log")),
            ("core.log", dir.join("core.log")),
            ("geoip.dat", dir.join("geoip.dat")),
            ("geosite.dat", dir.join("geosite.dat")),
        ]
        .into_iter()
        .map(|(name, path)| crate::diagnostics::file_entry(name, &path))
        .collect::<Vec<_>>();
        Ok(json!({
            "ssid": if self.runtime.ssid.is_empty() || device { net.ssid } else { self.runtime.ssid.clone() },
            "network": if self.runtime.net_kind.is_empty() || device { net.kind } else { self.runtime.net_kind.clone() },
            "interface": if self.runtime.net_iface.is_empty() || device { net.iface.clone() } else { self.runtime.net_iface.clone() },
            "wifi_iface": net.wifi_iface,
            "gateway": gateway,
            "route_iface": route_iface,
            "core": self.runtime.core,
            "engine": self.runtime.engine,
            "phase": self.runtime.phase,
            "connected": self.runtime.connected,
            "tunnel": self.runtime.tunnel,
            "profile": profile_name,
            "profile_proto": proto,
            "endpoint": endpoint,
            "config_path": config.display().to_string(),
            "log_path": dir.join("core.log").display().to_string(),
            "error_log": dir.join("error.log").display().to_string(),
            "routes": routes_text,
            "route_rows": route_rows,
            "dns": dns_text,
            "dns_servers": dns_servers,
            "ifconfig": ifconfig,
            "addresses": iface_rows.iter().filter_map(|row| {
                let ip = row["ipv4"].as_str().unwrap_or("");
                if ip.is_empty() { None } else { Some(json!(format!("{} {}", row["name"].as_str().unwrap_or(""), ip))) }
            }).collect::<Vec<_>>(),
            "config": live,
            "xray_path": dir.join("xray.json").display().to_string(),
            "access_log": dir.join("access.log").display().to_string(),
            "dns_log": dir.join("dns.log").display().to_string(),
            "proxy": proxy_raw,
            "proxy_info": proxy,
            "bootstrap": bootstrap.clone(),
            "bootstrap_servers": bootstrap,
            "vpn_dns": vpn_dns,
            "vpn_dns_name": vpn_dns_name,
            "vpn_dns_type": vpn_dns_type,
            "domestic_dns": self.settings["domestic_dns"].clone(),
            "hwid": self.settings["hwid"].clone(),
            "ifaces": ifaces,
            "iface_rows": iface_rows,
            "tun": tun,
            "files": files,
            "logging_enabled": self.settings["logging_enabled"].clone(),
            "updated_at": now()
        }))
    }

    fn about_info(&self) -> Result<Value, String> {
        let xray = self.xray_bin().ok().and_then(|bin| {
            crate::platform::cmd(bin).arg("version").output().ok().and_then(|out| {
                String::from_utf8_lossy(&out.stdout).lines().next().map(|s| xray_core_version(s))
            })
        }).unwrap_or_default();
        Ok(json!({
            "app_version": env!("CARGO_PKG_VERSION"),
            "sing_box": self.runtime.core,
            "xray": xray,
            "engine": self.runtime.engine,
            "doq": self.dns_quic_supported(),
            "developer": "Amirhossein Rezaei",
            "github": "https://github.com/DinonowDev",
            "repo": "https://github.com/DinonowDev/v2open",
            "url_schemes": ["v2open", "v2box", "hiddify", "sub", "vless", "vmess", "trojan", "ss", "ssr", "hy2", "hysteria", "hysteria2", "tuic", "anytls", "naive+https", "naive+quic", "wireguard", "warp", "vpn"]
        }))
    }

    fn dns_quic_supported(&self) -> bool {
        if !self.singbox.exists() {
            return false;
        }
        let dir = self.path.parent().unwrap_or(Path::new("."));
        let probe = dir.join("doq-probe.json");
        let body = json!({
            "log": {"level": "error"},
            "dns": {"servers": [{"type": "quic", "tag": "q", "server": "1.1.1.1", "server_port": 853}]},
            "inbounds": [{"type": "socks", "listen": "127.0.0.1", "listen_port": 19851}],
            "outbounds": [{"type": "direct", "tag": "direct"}]
        });
        let _ = fs::write(&probe, serde_json::to_string(&body).unwrap_or_default());
        let ok = crate::platform::cmd(&self.singbox).args(["check", "-c"]).arg(&probe).output().map(|o| o.status.success()).unwrap_or(false);
        let _ = fs::remove_file(probe);
        ok
    }

    fn arm_blackhole(&mut self) {
        if self.runtime.blackhole {
            return;
        }
        #[cfg(target_os = "macos")]
        let armed = {
            let script = "route -n add -inet -blackhole 0.0.0.0/1; route -n add -inet -blackhole 128.0.0.0/1";
            crate::elevate::run(script).map(|out| out.success()).unwrap_or(false)
        };
        // Linux: blackhole routes (pkexec); Windows: a firewall block rule (UAC).
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        let armed = crate::desktop_os::set_kill_switch(true);
        #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
        let armed = false;
        if armed {
            self.runtime.blackhole = true;
            // A crash leaves the block in place; `recover` removes it at the next launch.
            let _ = fs::write(self.support_dir().join(recover::KILL_SWITCH_MARKER), std::process::id().to_string());
        }
    }

    fn clear_blackhole(&mut self) {
        if !self.runtime.blackhole {
            return;
        }
        #[cfg(target_os = "macos")]
        {
            let script = "route -n delete -inet -blackhole 0.0.0.0/1; route -n delete -inet -blackhole 128.0.0.0/1";
            let _ = crate::elevate::run(script);
        }
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        let _ = crate::desktop_os::set_kill_switch(false);
        let _ = fs::remove_file(self.support_dir().join(recover::KILL_SWITCH_MARKER));
        self.runtime.blackhole = false;
    }
}

fn xray_capable(profile: &Value) -> bool {
    let text = |key: &str| profile[key].as_str().unwrap_or("").trim().to_string();
    match profile["protocol"].as_str().unwrap_or("") {
        "vless" | "vmess" | "trojan" | "socks" | "http" => true,
        "shadowsocks" => text("plugin").is_empty() && text("shadowtls_version").is_empty(),
        "hysteria2" => text("obfs").is_empty() && text("hop_port").is_empty(),
        "wireguard" => !crate::parser::is_amnezia(profile),
        _ => false,
    }
}

fn socks_profile(origin: &Value, port: u16) -> Value {
    json!({"protocol":"socks","address":"127.0.0.1","port": port, "remark": origin["remark"], "username": crate::local_auth::SOCKS_USER, "password": crate::local_auth::secret(), "tls":"none", "network":"tcp"})
}

fn seed_geo_files(data_dir: &Path, singbox: &Path) {
    let geo = data_dir.join("geo");
    let _ = fs::create_dir_all(&geo);
    for name in ["geoip.dat", "geosite.dat"] {
        let dest = geo.join(name);
        if dest.exists() {
            continue;
        }
        if let Some(src) = bundled_geo(name, singbox) {
            let _ = fs::copy(src, &dest);
        }
    }
}

fn bundled_geo(name: &str, singbox: &Path) -> Option<PathBuf> {
    let parent = singbox.parent()?;
    let direct = parent.join(name);
    if direct.exists() {
        return Some(direct);
    }
    let resources = parent.parent()?.join("Resources").join(name);
    if resources.exists() {
        return Some(resources);
    }
    None
}

fn xray_cmd(bin: &Path, data_dir: &Path) -> Command {
    let mut cmd = crate::platform::cmd(bin);
    if let Some(dir) = xray_asset_dir(bin, data_dir) {
        cmd.current_dir(&dir);
        cmd.env("XRAY_LOCATION_ASSET", &dir);
    }
    cmd
}

fn xray_asset_dir(bin: &Path, data_dir: &Path) -> Option<PathBuf> {
    let geo = data_dir.join("geo");
    if geo.join("geoip.dat").exists() || geo.join("geosite.dat").exists() || geo.join("iran.dat").exists() {
        return Some(geo);
    }
    let parent = bin.parent()?;
    if parent.join("geoip.dat").exists() {
        return Some(parent.to_path_buf());
    }
    let resources = parent.parent()?.join("Resources");
    if resources.join("geoip.dat").exists() {
        return Some(resources);
    }
    Some(parent.to_path_buf())
}

fn xray_core_version(raw: &str) -> String {
    let line = raw.lines().next().unwrap_or(raw).trim();
    let rest = line.strip_prefix("Xray ").unwrap_or(line);
    let token = rest.split_whitespace().next().unwrap_or(rest);
    let version = token.split('(').next().unwrap_or(token).trim();
    if version.is_empty() {
        line.to_string()
    } else {
        version.to_string()
    }
}

fn xray_binary(singbox: &Path) -> Result<PathBuf, String> {
    let data = support_dir();
    let path = crate::engines::resolve_xray(singbox, &data);
    if path.exists() {
        return Ok(path);
    }
    Err("xray core was not found next to sing-box".into())
}

fn process_names() -> Vec<String> {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        let mut names = crate::desktop_os::process_names();
        names.sort();
        names.dedup();
        names.truncate(180);
        return names;
    }
    #[allow(unreachable_code)]
    let output = crate::platform::cmd("ps").args(["-axco", "comm"]).output();
    let mut names = Vec::new();
    if let Ok(output) = output {
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let name = line.trim().trim_matches('"').split(',').next().unwrap_or("").trim();
            if !name.is_empty() && name != "comm" { names.push(name.to_string()); }
        }
    }
    names.sort();
    names.dedup();
    names.truncate(180);
    names
}

fn cloud_newer(cloud: &Path, local: &Path) -> bool {
    let cloud_time = fs::metadata(cloud).and_then(|m| m.modified()).ok();
    let local_time = fs::metadata(local).and_then(|m| m.modified()).ok();
    match (cloud_time, local_time) {
        (Some(cloud), Some(local)) => cloud > local,
        (Some(_), None) => true,
        _ => false,
    }
}

/// The first rule (`network,ssid|ssid,action`) matching the active network wins. With no rules at
/// all On Demand connects on every network, as the settings page says.
pub(crate) fn demand_action(text: &str, kind: &str, ssid: &str) -> Option<String> {
    let rules = text.lines().filter(|line| line.splitn(3, ',').nth(2).is_some_and(|a| !a.trim().is_empty())).count();
    if rules == 0 {
        return (!kind.is_empty()).then(|| "connect".to_string());
    }
    for line in text.lines() {
        let parts: Vec<&str> = line.splitn(3, ',').map(|s| s.trim()).collect();
        if parts.len() < 3 || parts[2].is_empty() {
            continue;
        }
        let iface_ok = parts[0].eq_ignore_ascii_case("any") || parts[0].eq_ignore_ascii_case(kind);
        if !iface_ok {
            continue;
        }
        let names: Vec<&str> = parts[1]
            .split('|')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        let ssid_ok = names.is_empty()
            || names
                .iter()
                .any(|name| *name == "*" || (!ssid.is_empty() && name.eq_ignore_ascii_case(ssid)));
        if ssid_ok {
            return Some(parts[2].to_ascii_lowercase());
        }
    }
    None
}

fn base64_bytes(data: &str) -> Result<Vec<u8>, String> {
    let mut raw = data.trim().replace('-', "+").replace('_', "/");
    let pad = (4 - raw.len() % 4) % 4;
    raw.push_str(&"=".repeat(pad));
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut map = [255u8; 256];
    for (i, c) in alphabet.iter().enumerate() {
        map[*c as usize] = i as u8;
    }
    let clean: Vec<u8> = raw.bytes().filter(|b| *b != b'=' && !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 == 1 {
        return Err("bad backup".into());
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < clean.len() {
        let n = (clean.len() - i).min(4);
        let mut buf = [0u8; 4];
        for j in 0..n {
            let v = map[clean[i + j] as usize];
            if v == 255 {
                return Err("bad backup".into());
            }
            buf[j] = v;
        }
        out.push((buf[0] << 2) | (buf[1] >> 4));
        if n > 2 {
            out.push((buf[1] << 4) | (buf[2] >> 2));
        }
        if n > 3 {
            out.push((buf[2] << 6) | buf[3]);
        }
        i += 4;
    }
    Ok(out)
}

enum ZipPayload {
    Json(Vec<u8>),
    Links(String),
}

fn port_num(value: &Value) -> u16 {
    value
        .as_u64()
        .or_else(|| value.as_i64().and_then(|n| u64::try_from(n.max(0)).ok()))
        .or_else(|| value.as_str().and_then(|s| s.parse::<u64>().ok()))
        .unwrap_or(0) as u16
}

fn node_data(profile: &Value) -> Value {
    let mut data = profile.get("data").cloned().unwrap_or_else(|| json!({}));
    for key in ["remark", "protocol", "address", "port", "link"] {
        if profile.get(key).is_some() {
            data[key] = profile[key].clone();
        }
    }
    data["id"] = profile["id"].clone();
    data
}

#[cfg(target_os = "macos")]
fn mac_proxy(service: &str, getter: &str) -> Value {
    let out = crate::platform::cmd("networksetup").arg(format!("-{getter}")).arg(service).output();
    let mut enabled = false;
    let mut server = String::new();
    let mut port = String::new();
    if let Ok(out) = out {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let Some((k, v)) = line.split_once(':') else { continue };
            let v = v.trim();
            if k.to_ascii_lowercase().starts_with("enabled") {
                enabled = v.eq_ignore_ascii_case("yes");
            }
            if k.to_ascii_lowercase().starts_with("server") {
                server = v.to_string();
            }
            if k.to_ascii_lowercase().starts_with("port") {
                port = v.to_string();
            }
        }
    }
    json!({"enabled": enabled, "server": server, "port": port})
}

#[cfg(target_os = "macos")]
fn mac_restore(service: &str, setter: &str, state_setter: &str, state: &Value) {
    if state["enabled"].as_bool().unwrap_or(false) && !state["server"].as_str().unwrap_or("").is_empty() {
        let _ = crate::platform::cmd("networksetup").args([format!("-{setter}").as_str(), service, state["server"].as_str().unwrap_or(""), state["port"].as_str().unwrap_or("")]).status();
        let _ = crate::platform::cmd("networksetup").args([format!("-{state_setter}").as_str(), service, "on"]).status();
    } else {
        let _ = crate::platform::cmd("networksetup").args([format!("-{state_setter}").as_str(), service, "off"]).status();
    }
}

fn install_rules(dir: &Path) {
    let _ = fs::create_dir_all(dir);
    let files: &[(&str, &[u8])] = &[
        ("geoip-cn.srs", include_bytes!("../../../assets/rulesets/geoip-cn.srs")),
        ("geoip-ir.srs", include_bytes!("../../../assets/rulesets/geoip-ir.srs")),
        ("geoip-ru.srs", include_bytes!("../../../assets/rulesets/geoip-ru.srs")),
        ("geosite-cn.srs", include_bytes!("../../../assets/rulesets/geosite-cn.srs")),
        ("geosite-google.srs", include_bytes!("../../../assets/rulesets/geosite-google.srs")),
        ("geosite-apple.srs", include_bytes!("../../../assets/rulesets/geosite-apple.srs")),
        ("geosite-category-ir.srs", include_bytes!("../../../assets/rulesets/geosite-category-ir.srs")),
        ("geosite-category-ru.srs", include_bytes!("../../../assets/rulesets/geosite-category-ru.srs")),
        ("geosite-private.srs", include_bytes!("../../../assets/rulesets/geosite-private.srs")),
        ("geosite-category-ads-all.srs", include_bytes!("../../../assets/rulesets/geosite-category-ads-all.srs")),
    ];
    for (name, bytes) in files {
        let path = dir.join(name);
        if !path.exists() {
            let _ = fs::write(path, bytes);
        }
    }
}

pub fn support_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())).join("Library/Application Support/V2Open")
}

/// Inputs of the MTU binary search; `http_port` is set when the probe goes through the local proxy.
pub(crate) struct MtuProbe {
    url: String,
    timeout: Duration,
    http_port: Option<u64>,
}

/// Bytes the tunnel MTU adds on top of the largest POST body that got through.
const MTU_OVERHEAD: usize = 120;
/// Body sizes the search tries: the stored MTU (body + 120) ends up between 576 and 1500. Its own
/// range: `min_upload_mtu` / `max_download_mtu` are MasterDNS flags (see `sidecar.rs`).
const MTU_PAYLOAD_MIN: usize = 576 - MTU_OVERHEAD;
const MTU_PAYLOAD_MAX: usize = 1500 - MTU_OVERHEAD;

pub(crate) const ERR_MTU_NO_ANSWER: &str = "the MTU test endpoint did not answer";

/// Binary search for the largest POST body that still gets an answer; `None` when not even the
/// smallest one did (offline, endpoint down), so the MTU is left alone. Slow (one request per
/// step, each up to `timeout`), so it runs without the core lock.
pub(crate) fn run_mtu_probe(probe: &MtuProbe) -> Option<usize> {
    let mut lo = MTU_PAYLOAD_MIN;
    let mut hi = MTU_PAYLOAD_MAX;
    let mut best = None;
    while lo <= hi {
        let mid = lo + (hi - lo) / 2;
        if mtu_probe_post(&probe.url, mid, probe.timeout, probe.http_port.is_some(), probe.http_port.unwrap_or(0)) {
            best = Some(mid);
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    best
}

fn mtu_probe_post(url: &str, payload_bytes: usize, timeout: Duration, via_proxy: bool, http_port: u64) -> bool {
    let body = vec![b'x'; payload_bytes];
    let mut agent = ureq::AgentBuilder::new().timeout(timeout);
    if via_proxy {
        if let Ok(proxy) = ureq::Proxy::new(&format!("http://127.0.0.1:{http_port}")) {
            agent = agent.proxy(proxy);
        }
    }
    let agent = agent.build();
    match agent.post(url).send_bytes(&body) {
        Ok(resp) => resp.status() >= 200 && resp.status() < 500,
        Err(_) => false,
    }
}

pub fn locate_core() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("sing-box"));
            let mut walk = dir.to_path_buf();
            for _ in 0..8 {
                candidates.push(walk.join("binaries").join("macos").join("sing-box"));
                if !walk.pop() {
                    break;
                }
            }
        }
    }
    candidates.push(PathBuf::from("binaries").join("macos").join("sing-box"));
    candidates.into_iter().find(|p| p.exists())
}

#[cfg(test)]
mod xray_version_tests {
    use super::xray_core_version;

    #[test]
    fn strips_slogan_and_go_build() {
        assert_eq!(
            xray_core_version("Xray 26.10.21 (Xray, Penetrates Everything.) 1b1647c (go1.27.3 darwin/arm64)"),
            "26.10.21"
        );
        assert_eq!(
            xray_core_version("Xray 1.8.24 (Xray, Penetrates Everything.) Custom (go1.21.5 linux/amd64)"),
            "1.8.24"
        );
    }

    #[test]
    fn keeps_plain_version() {
        assert_eq!(xray_core_version("26.10.21"), "26.10.21");
        assert_eq!(xray_core_version(""), "");
    }
}

#[cfg(test)]
mod demand_rule_tests {
    use super::demand_action;

    #[test]
    fn matches_ssid_list_ethernet_and_ignore() {
        let text = "wifi,home|office,connect\nethernet,*,disconnect\nany,*,ignore";
        assert_eq!(demand_action(text, "wifi", "office").as_deref(), Some("connect"));
        assert_eq!(demand_action(text, "wifi", "cafe").as_deref(), Some("ignore"));
        assert_eq!(demand_action(text, "ethernet", "").as_deref(), Some("disconnect"));
        assert_eq!(demand_action("wifi,cafe,ignore", "wifi", "home"), None);
    }
}

#[cfg(test)]
mod disconnect_kill_tests {
    use super::needs_kill;

    #[test]
    fn skips_reaped_child_and_dead_pids() {
        let alive = |_: u32| true;
        let dead = |_: u32| false;
        assert!(!needs_kill(0, None, alive), "no pid recorded");
        assert!(!needs_kill(42, Some(42), alive), "the child was already killed and reaped");
        assert!(!needs_kill(42, None, dead), "the process is already gone");
        assert!(needs_kill(42, None, alive), "a detached core is still running");
        assert!(needs_kill(42, Some(7), alive), "a different child was reaped");
    }
}

#[cfg(test)]
mod reconnect_tests {
    use super::{reconnect_delay, tunnel_exit_reason};

    #[test]
    fn retries_back_off_to_a_minute() {
        let delays: Vec<u64> = (1..=7).map(reconnect_delay).collect();
        assert_eq!(delays, vec![5, 10, 20, 40, 60, 60, 60]);
    }

    #[test]
    fn exit_reason_is_the_last_fatal_or_supervisor_note() {
        let log = "+0330 INFO started\n+0330 ERROR connection: dial tcp: i/o timeout\n2026-12-18 v2open: sing-box exited by itself (status 137)\n";
        assert_eq!(tunnel_exit_reason(log).as_deref(), Some("2026-12-18 v2open: sing-box exited by itself (status 137)"));
        assert_eq!(tunnel_exit_reason("FATAL[0000] start service: bind: address in use\nnoise").as_deref(), Some("FATAL[0000] start service: bind: address in use"));
        assert_eq!(tunnel_exit_reason("ERROR connection: refused"), None, "connection errors are not why sing-box stopped");
    }
}

#[cfg(test)]
mod shared_hold_tests {
    use super::{hold_releasable, may_release_hold, tunnel_pidfile_pid, tunnel_taken_over};

    #[test]
    fn our_token_releases_the_hold_even_while_the_tunnel_runs() {
        let alive = |_: u32| true;
        assert!(hold_releasable("tok", "tok", 0, 7, alive), "our start's hold");
        assert!(!hold_releasable("other", "tok", 0, 7, alive), "another copy's (or start's) live tunnel");
        assert!(!hold_releasable("tok", "", 0, 7, alive), "we never started a tunnel");
        assert!(hold_releasable("other", "tok", 0, 7, |_| false), "stale hold");
    }

    #[test]
    fn hold_is_released_only_for_our_or_dead_tunnel() {
        let alive = |_: u32| true;
        let dead = |_: u32| false;
        assert!(may_release_hold(0, 0, alive), "no tunnel recorded");
        assert!(may_release_hold(42, 42, alive), "our own tunnel");
        assert!(may_release_hold(42, 7, dead), "the recorded tunnel is gone");
        assert!(may_release_hold(0, 7, dead), "stale pidfile, we never connected");
        assert!(!may_release_hold(0, 7, alive), "another copy's live tunnel, we never connected");
        assert!(!may_release_hold(42, 7, alive), "another copy replaced our tunnel");
    }

    #[test]
    fn takeover_needs_a_different_live_recorded_tunnel() {
        let alive = |_: u32| true;
        let dead = |_: u32| false;
        assert!(tunnel_taken_over(42, 7, alive));
        assert!(!tunnel_taken_over(42, 42, alive), "same pid: our tunnel");
        assert!(!tunnel_taken_over(42, 7, dead), "nobody is running: a plain stop");
        assert!(!tunnel_taken_over(42, 0, alive), "no pidfile");
        assert!(!tunnel_taken_over(0, 7, alive), "we had no tunnel");
    }

    #[test]
    fn pidfile_parse() {
        let dir = std::env::temp_dir().join(format!("v2open-pidfile-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(tunnel_pidfile_pid(&dir), 0, "missing");
        std::fs::write(dir.join("core.pid"), "1234\n").unwrap();
        assert_eq!(tunnel_pidfile_pid(&dir), 1234);
        std::fs::write(dir.join("core.pid"), "junk").unwrap();
        assert_eq!(tunnel_pidfile_pid(&dir), 0, "unreadable");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// How long ping results may wait before the library is written (see `Core::save_soon`).
const SAVE_DEBOUNCE: Duration = Duration::from_secs(2);

/// `import` error until the args carry `replace: true` (the app asks the user first).
pub const LIBRARY_CONFIRM: &str = "library import needs confirmation";

/// A V2Open library or backup as JSON text (`format` v2open / v2box, or a `groups` key): importing
/// it replaces the whole library instead of adding configs.
pub(crate) fn library_payload(text: &str) -> Option<Value> {
    let trimmed = text.trim();
    if !trimmed.starts_with('{') {
        return None;
    }
    let payload = serde_json::from_str::<Value>(trimmed).ok()?;
    let format = payload.get("format").and_then(|v| v.as_str());
    (format == Some("v2open") || format == Some("v2box") || payload.get("groups").is_some()).then_some(payload)
}

/// True when the imported text is (or lists) a subscription URL over plain `http://`.
pub(crate) fn has_plain_http_url(text: &str) -> bool {
    text.lines().any(|line| line.trim().to_ascii_lowercase().starts_with("http://"))
}

#[cfg(test)]
mod plain_http_tests {
    use super::has_plain_http_url;

    #[test]
    fn flags_only_plain_http_lines() {
        assert!(has_plain_http_url("http://example.com/sub"));
        assert!(has_plain_http_url("vless://x@example.com:443\n  HTTP://example.com/sub  "));
        assert!(!has_plain_http_url("https://example.com/sub"));
        assert!(!has_plain_http_url("vless://x@example.com:443?path=http://a"));
    }
}

#[cfg(test)]
mod traffic_tests {
    use super::{statm_rss_bytes, Core};
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    fn open(tag: &str) -> (Core, PathBuf) {
        let dir = std::env::temp_dir().join(format!("v2open-traffic-{}-{tag}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("rulesets")).unwrap();
        (Core::open(dir.clone(), dir.join("sing-box-stub"), dir.join("rulesets")), dir)
    }

    /// A stand-in for sing-box's Clash API: answers `/traffic` with one sample a line.
    fn fake_clash(up: u64, down: u64) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else { return };
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n");
            for _ in 0..50 {
                if stream.write_all(format!("{{\"up\":{up},\"down\":{down}}}\n").as_bytes()).is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        port
    }

    /// The phone's speeds stayed at 0 ("—"): the watcher wrote them to `$TMPDIR`, which an
    /// Android app cannot write. They now stay in the core, and each core only sees its own.
    #[test]
    fn speeds_reach_runtime_and_stay_per_core() {
        let (mut watched, dir_a) = open("a");
        let (mut other, dir_b) = open("b");
        watched.settings["clash_port"] = json!(fake_clash(1200, 34000));
        watched.runtime.connected = true;
        watched.watch_traffic();
        other.runtime.connected = true;

        let deadline = Instant::now() + Duration::from_secs(5);
        while watched.runtime.download_speed == 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
            watched.pull_traffic();
        }
        assert_eq!((watched.runtime.upload_speed, watched.runtime.download_speed), (1200, 34000));
        assert!(watched.runtime.download_total >= 34000);

        other.pull_traffic();
        assert_eq!(other.runtime.download_speed, 0, "another core's traffic must not leak in");

        watched.disconnect().unwrap();
        watched.runtime.connected = true;
        watched.pull_traffic();
        assert_eq!(watched.runtime.download_speed, 0, "a disconnect clears the last sample");
        let _ = std::fs::remove_dir_all(dir_a);
        let _ = std::fs::remove_dir_all(dir_b);
    }

    #[test]
    fn statm_resident_pages() {
        assert_eq!(statm_rss_bytes("51234 12000 3000 10 0 9000 0"), 12000 * 4096);
        assert_eq!(statm_rss_bytes(""), 0);
    }
}

#[cfg(all(test, unix))]
mod user_file_tests {
    use super::{create_user_file, drop_unwritable};
    use std::fs;
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;

    fn temp(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("v2o-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn read_only(path: &std::path::Path) {
        fs::write(path, b"old").unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o444)).unwrap();
    }

    #[test]
    fn create_user_file_replaces_a_file_we_cannot_write() {
        if unsafe { libc::geteuid() } == 0 {
            return; // root can write anything; nothing to check
        }
        let dir = temp("userfile");
        let log = dir.join("core.log");
        read_only(&log);
        assert!(fs::File::create(&log).is_err());
        let mut f = create_user_file(&log).expect("replaced");
        f.write_all(b"new").unwrap();
        assert_eq!(fs::read_to_string(&log).unwrap(), "new");
        // A writable file is just truncated.
        assert!(create_user_file(&log).is_ok());
        assert_eq!(fs::read_to_string(&log).unwrap(), "");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn drop_unwritable_removes_only_read_only_files() {
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        let dir = temp("unwritable");
        let ok = dir.join("ok.cache");
        fs::write(&ok, b"x").unwrap();
        drop_unwritable(&ok);
        assert!(ok.exists());
        let bad = dir.join("fakeip.cache");
        read_only(&bad);
        drop_unwritable(&bad);
        assert!(!bad.exists());
        drop_unwritable(&dir.join("missing")); // no panic
        let _ = fs::remove_dir_all(&dir);
    }
}
