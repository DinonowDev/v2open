//! Windows and desktop Linux glue: system proxy, TUN start/stop with admin rights, kill switch,
//! the physical interface for probes, process checks.
//!
//! The Mac uses `networksetup`, `osascript` and the `elevate` helper for the same jobs; Android
//! does all of it in its `VpnService`. Linux shells out to tools that ship with the desktop
//! (`ip`, `gsettings`, `kwriteconfig5/6`, `dbus-send`, `pkexec`); Windows uses `reg.exe`,
//! `netsh`, PowerShell and a few Win32 calls (`windows-sys`: IP Helper, WinINet, ShellExecuteEx).
//!
//! Compiled for Windows and Linux, and for unit tests everywhere (the parsers and command builders
//! are pure and tested on every OS).
#![allow(dead_code)]
#![cfg_attr(not(any(target_os = "windows", target_os = "linux")), allow(unused_variables, unused_imports))]

use serde_json::{json, Value};
use std::fs;
use std::net::Ipv4Addr;
use std::path::Path;
use std::process::{Command, Stdio};

/// Stable error: Windows TUN when elevation is impossible (UAC failed for another reason than a
/// cancel, e.g. no PowerShell or an account that cannot elevate).
pub const TUN_NEEDS_ADMIN: &str = "tun mode needs administrator rights";
/// Stable error: TUN mode on Linux without root and without `pkexec` (polkit).
pub const TUN_NEEDS_ROOT: &str = "tun mode needs root (install polkit/pkexec or run as root)";
/// Stable error: the admin prompt (UAC / polkit) was cancelled (same text as the Mac).
pub const TUN_DENIED: &str = "VPN permission was denied";
/// Stable error: a ping-tunnel profile on Windows when V2Open is not running as administrator
/// (pingtunnel sends raw ICMP, which Windows allows only to administrators).
pub const PING_NEEDS_ADMIN: &str = "ping tunnel needs administrator rights on Windows";

const BACKUP: &str = "proxy-backup.json";
/// Name of the Windows Firewall rule the kill switch adds while the tunnel is down.
pub const KILL_SWITCH_RULE: &str = "V2Open kill switch";

/// A `Command` that opens no console window on Windows (the Tauri app is a GUI process, so every
/// console child would flash a black window). No-op elsewhere.
pub fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn output(bin: &str, args: &[&str]) -> Option<std::process::Output> {
    quiet(&mut Command::new(bin)).args(args).stdin(Stdio::null()).output().ok()
}

fn text(bin: &str, args: &[&str]) -> String {
    output(bin, args).map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}

fn status_ok(bin: &str, args: &[&str]) -> bool {
    output(bin, args).map(|o| o.status.success()).unwrap_or(false)
}

/// Whether `name` is an executable on `PATH` (no `which` needed).
fn in_path(name: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else { return false };
    std::env::split_paths(&path).any(|dir| dir.join(name).is_file() || dir.join(format!("{name}.exe")).is_file())
}

// ---------------------------------------------------------------------------------------------
// Processes
// ---------------------------------------------------------------------------------------------

/// Whether process `pid` is running (also an elevated one started through UAC / pkexec).
pub fn alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        win::process_alive(pid)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let pid = pid as libc::pid_t;
        unsafe { libc::kill(pid, 0) == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM) }
    }
}

/// `tasklist /FO CSV /NH` output lists `"name","pid",…` per process; "INFO: No tasks…" otherwise.
pub fn tasklist_has_pid(out: &str, pid: u32) -> bool {
    let want = format!("\"{pid}\"");
    out.lines().any(|line| line.split(',').nth(1).map(|f| f.trim() == want).unwrap_or(false))
}

/// Process names from `tasklist /FO CSV /NH` (first field of each row).
pub fn tasklist_names(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|line| line.split(',').next())
        .map(|name| name.trim().trim_matches('"').to_string())
        .filter(|name| name.to_ascii_lowercase().ends_with(".exe"))
        .collect()
}

/// Names of running processes (for per-app rules). Empty when unknown.
pub fn process_names() -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        tasklist_names(&text("tasklist", &["/FO", "CSV", "/NH"]))
    }
    #[cfg(not(target_os = "windows"))]
    {
        text("ps", &["-e", "-o", "comm="]).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
    }
}

/// Stops process `pid` (and its children on Windows). Best effort.
pub fn kill(pid: u32) {
    if pid == 0 {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let _ = status_ok("taskkill", &["/PID", &pid.to_string(), "/T", "/F"]);
    }
    #[cfg(not(target_os = "windows"))]
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGTERM);
    }
}

/// Resident memory of `pid` in bytes (0 when unknown).
pub fn rss_bytes(pid: u32) -> u64 {
    if pid == 0 {
        return 0;
    }
    #[cfg(target_os = "windows")]
    {
        // "name","pid","session","#","12,345 K"
        let out = text("tasklist", &["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"]);
        out.lines()
            .find(|l| tasklist_has_pid(l, pid))
            .and_then(|l| l.rsplit("\",\"").next().map(|s| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>()))
            .and_then(|digits| digits.parse::<u64>().ok())
            .map(|kb| kb * 1024)
            .unwrap_or(0)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let status = fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
        status
            .lines()
            .find_map(|l| l.strip_prefix("VmRSS:"))
            .and_then(|v| v.split_whitespace().next().and_then(|n| n.parse::<u64>().ok()))
            .map(|kb| kb * 1024)
            .unwrap_or(0)
    }
}

// ---------------------------------------------------------------------------------------------
// Network interfaces: the physical NIC (not sing-box's TUN, not another VPN) for probes
// ---------------------------------------------------------------------------------------------

/// Interfaces that are never the physical uplink: tunnels (ours and other VPNs), loopback,
/// container / VM bridges.
pub fn skip_iface(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    crate::platform::is_tunnel_iface(&n)
        || ["wg", "tailscale", "zt", "docker", "veth", "virbr", "br-", "vmnet", "vboxnet", "nordlynx", "proton", "singbox", "sing-box", "wintun"]
            .iter()
            .any(|p| n.starts_with(p))
}

/// The physical interface the default route leaves through.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Physical {
    /// Linux: `eth0` / `wlp2s0`; Windows: the adapter alias (`Wi-Fi`, `Ethernet`).
    pub name: String,
    /// Interface index (`if_nametoindex` / Windows `InterfaceIndex`); 0 when unknown.
    pub index: u32,
    /// Its first IPv4 address (source-address fallback, Windows ICMP).
    pub ipv4: Option<Ipv4Addr>,
    /// `wifi`, `ethernet` or `other`.
    pub kind: String,
}

/// The physical interface, cached for 2 s (probes ask once per target; the scan once per run).
pub fn physical() -> Option<Physical> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<(Instant, Option<Physical>)>> = Mutex::new(None);
    if let Ok(guard) = CACHE.lock() {
        if let Some((at, value)) = guard.as_ref() {
            if at.elapsed() < Duration::from_secs(2) {
                return value.clone();
            }
        }
    }
    let value = physical_uncached();
    if let Ok(mut guard) = CACHE.lock() {
        *guard = Some((Instant::now(), value.clone()));
    }
    value
}

fn physical_uncached() -> Option<Physical> {
    #[cfg(target_os = "linux")]
    {
        let name = parse_ip_route_default(&text("ip", &["-4", "route", "show", "default"]))
            .or_else(|| parse_ip_route_default(&text("ip", &["-6", "route", "show", "default"])))?;
        let index = crate::platform::iface_index(&name);
        let kind = if name.starts_with("wl") || std::path::Path::new(&format!("/sys/class/net/{name}/wireless")).exists() { "wifi" } else { "ethernet" };
        Some(Physical { ipv4: linux::iface_ipv4(&name), index, kind: kind.into(), name })
    }
    #[cfg(target_os = "windows")]
    {
        let routes = win::default_routes();
        let best = pick_physical(&routes)?;
        Some(Physical { name: best.alias.clone(), index: best.index, ipv4: best.addrs.first().copied(), kind: win_kind(best.if_type).into() })
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        None
    }
}

/// Name of the physical interface (see [`physical`]).
pub fn default_iface() -> Option<String> {
    physical().map(|p| p.name)
}

/// Whether traffic to the internet currently goes through a tunnel (ours or another VPN's).
/// Linux asks the kernel's real route (`ip route get`, policy rules included); Windows asks
/// `GetBestInterface` and checks that interface.
pub fn tunnel_active() -> bool {
    #[cfg(target_os = "linux")]
    {
        parse_ip_route_dev(&text("ip", &["route", "get", "1.1.1.1"])).map(|dev| skip_iface(&dev)).unwrap_or(false)
    }
    #[cfg(target_os = "windows")]
    {
        win::best_iface(Ipv4Addr::new(1, 1, 1, 1)).map(|iface| is_win_tunnel(&iface)).unwrap_or(false)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        false
    }
}

/// `default via 192.168.1.1 dev wlp2s0 proto dhcp …` → `wlp2s0` (first `dev` on any line).
pub fn parse_ip_route_dev(out: &str) -> Option<String> {
    out.lines().find_map(|line| word_after(line, "dev"))
}

fn word_after(line: &str, key: &str) -> Option<String> {
    let mut words = line.split_whitespace();
    while let Some(word) = words.next() {
        if word == key {
            return words.next().map(str::to_string);
        }
    }
    None
}

/// `ip route show default` → the device of the lowest-metric default route that is not a tunnel
/// (sing-box's `tun0`, WireGuard, Tailscale, …). Lines without `metric` count as metric 0.
pub fn parse_ip_route_default(out: &str) -> Option<String> {
    out.lines()
        .filter(|line| line.trim_start().starts_with("default"))
        .filter_map(|line| {
            let dev = word_after(line, "dev")?;
            let metric = word_after(line, "metric").and_then(|m| m.parse::<u32>().ok()).unwrap_or(0);
            (!skip_iface(&dev)).then_some((metric, dev))
        })
        .min_by_key(|(metric, _)| *metric)
        .map(|(_, dev)| dev)
}

/// Network interface names (`/sys/class/net`), loopback and tunnels left out. Empty on Windows.
pub fn iface_names() -> Vec<String> {
    let Ok(entries) = fs::read_dir("/sys/class/net") else { return Vec::new() };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().to_string()))
        .filter(|n| !crate::platform::is_tunnel_iface(n))
        .collect();
    names.sort();
    names
}

/// A Windows interface with a default route (IP Helper data, see `win::default_routes`).
#[derive(Clone, Debug, Default)]
pub struct WinIface {
    pub index: u32,
    pub alias: String,
    pub description: String,
    /// `IFTYPE`: 6 Ethernet, 71 Wi-Fi, 53 virtual (Wintun, TAP), 131 tunnel, 23 PPP, 24 loopback.
    pub if_type: u32,
    pub up: bool,
    /// Route metric + interface metric (what Windows compares).
    pub metric: u32,
    pub addrs: Vec<Ipv4Addr>,
}

/// Wintun (sing-box's TUN), WireGuard, TAP and other VPN adapters, PPP and loopback.
pub fn is_win_tunnel(iface: &WinIface) -> bool {
    let text = format!("{} {}", iface.alias, iface.description).to_ascii_lowercase();
    matches!(iface.if_type, 23 | 24 | 53 | 131)
        || ["wintun", "wireguard", "tap-windows", "openvpn", "sing-box", "singbox", "v2open", "tailscale", "zerotier", "vpn", "tunnel"].iter().any(|k| text.contains(k))
        || iface.addrs.iter().any(|ip| crate::platform::dummy_vpn_ip(&ip.to_string()))
}

/// The physical adapter among Windows default routes: up, not a tunnel, lowest metric.
pub fn pick_physical(routes: &[WinIface]) -> Option<&WinIface> {
    routes.iter().filter(|r| r.up && !is_win_tunnel(r)).min_by_key(|r| r.metric)
}

fn win_kind(if_type: u32) -> &'static str {
    match if_type {
        71 => "wifi",
        6 => "ethernet",
        _ => "other",
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::net::Ipv4Addr;

    /// First IPv4 address of interface `name` (`getifaddrs`).
    pub fn iface_ipv4(name: &str) -> Option<Ipv4Addr> {
        let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
        if unsafe { libc::getifaddrs(&mut head) } != 0 {
            return None;
        }
        let mut found = None;
        let mut cur = head;
        while !cur.is_null() {
            let entry = unsafe { &*cur };
            cur = entry.ifa_next;
            if entry.ifa_addr.is_null() || entry.ifa_name.is_null() {
                continue;
            }
            let ifname = unsafe { std::ffi::CStr::from_ptr(entry.ifa_name) }.to_string_lossy();
            if ifname != name || unsafe { (*entry.ifa_addr).sa_family } as i32 != libc::AF_INET {
                continue;
            }
            let sin = unsafe { &*(entry.ifa_addr as *const libc::sockaddr_in) };
            found = Some(Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr)));
            break;
        }
        unsafe { libc::freeifaddrs(head) };
        found
    }
}

#[cfg(target_os = "windows")]
pub(crate) mod win {
    use super::WinIface;
    use std::net::Ipv4Addr;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED, NO_ERROR, STILL_ACTIVE};
    use windows_sys::Win32::NetworkManagement::IpHelper::*;
    use windows_sys::Win32::Networking::WinSock::AF_INET;

    fn wide(buf: &[u16]) -> String {
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    pub fn to_wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// IPv4 unicast addresses per interface index.
    fn ipv4_addrs(index: u32) -> Vec<Ipv4Addr> {
        let mut table: *mut MIB_UNICASTIPADDRESS_TABLE = std::ptr::null_mut();
        if unsafe { GetUnicastIpAddressTable(AF_INET, &mut table) } != NO_ERROR || table.is_null() {
            return Vec::new();
        }
        let mut out = Vec::new();
        unsafe {
            let count = (*table).NumEntries as usize;
            let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), count);
            for row in rows.iter().filter(|r| r.InterfaceIndex == index) {
                let raw = row.Address.Ipv4.sin_addr.S_un.S_addr;
                out.push(Ipv4Addr::from(raw.to_ne_bytes()));
            }
            FreeMibTable(table as *const _);
        }
        out
    }

    /// Alias, description, type, state, interface metric and addresses of interface `index`.
    pub fn iface(index: u32, route_metric: u32) -> Option<WinIface> {
        let mut row: MIB_IF_ROW2 = unsafe { std::mem::zeroed() };
        row.InterfaceIndex = index;
        if unsafe { GetIfEntry2(&mut row) } != NO_ERROR {
            return None;
        }
        let mut ip: MIB_IPINTERFACE_ROW = unsafe { std::mem::zeroed() };
        unsafe { InitializeIpInterfaceEntry(&mut ip) };
        ip.Family = AF_INET;
        ip.InterfaceIndex = index;
        let if_metric = if unsafe { GetIpInterfaceEntry(&mut ip) } == NO_ERROR { ip.Metric } else { 0 };
        Some(WinIface {
            index,
            alias: wide(&row.Alias),
            description: wide(&row.Description),
            if_type: row.Type,
            up: row.OperStatus == 1,
            metric: route_metric.saturating_add(if_metric),
            addrs: ipv4_addrs(index),
        })
    }

    /// Every interface with an IPv4 default route (0.0.0.0/0), sing-box's Wintun included.
    pub fn default_routes() -> Vec<WinIface> {
        let mut table: *mut MIB_IPFORWARD_TABLE2 = std::ptr::null_mut();
        if unsafe { GetIpForwardTable2(AF_INET, &mut table) } != NO_ERROR || table.is_null() {
            return Vec::new();
        }
        let mut found: Vec<(u32, u32)> = Vec::new();
        unsafe {
            let count = (*table).NumEntries as usize;
            let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), count);
            for row in rows.iter().filter(|r| r.DestinationPrefix.PrefixLength == 0) {
                found.push((row.InterfaceIndex, row.Metric));
            }
            FreeMibTable(table as *const _);
        }
        found.into_iter().filter_map(|(index, metric)| iface(index, metric)).collect()
    }

    /// The interface Windows would use for `dest` right now (follows sing-box's routes).
    pub fn best_iface(dest: Ipv4Addr) -> Option<WinIface> {
        let mut index = 0u32;
        let addr = u32::from_ne_bytes(dest.octets());
        if unsafe { GetBestInterface(addr, &mut index) } != NO_ERROR {
            return None;
        }
        iface(index, 0)
    }

    /// Process `pid` exists and has not exited (works for elevated processes too).
    pub fn process_alive(pid: u32) -> bool {
        use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return GetLastError() == ERROR_ACCESS_DENIED;
            }
            let mut code = 0u32;
            let ok = GetExitCodeProcess(handle, &mut code) != 0;
            CloseHandle(handle);
            ok && code == STILL_ACTIVE as u32
        }
    }

    /// One ICMP echo to `dest` from `source` (the physical NIC's address, so the reply does not
    /// come from sing-box's TUN stack). Round trip in ms.
    pub fn icmp_echo_v4(source: Option<Ipv4Addr>, dest: Ipv4Addr, timeout_ms: u32) -> Option<u64> {
        unsafe {
            let handle = IcmpCreateFile();
            if handle.is_null() || handle as isize == -1 {
                return None;
            }
            let payload = *b"v2open-ping-v2op";
            let mut reply = vec![0u8; std::mem::size_of::<ICMP_ECHO_REPLY>() + payload.len() + 64];
            let src = source.map(|ip| u32::from_ne_bytes(ip.octets())).unwrap_or(0);
            let n = IcmpSendEcho2Ex(
                handle,
                std::ptr::null_mut(),
                None,
                std::ptr::null(),
                src,
                u32::from_ne_bytes(dest.octets()),
                payload.as_ptr() as *const _,
                payload.len() as u16,
                std::ptr::null(),
                reply.as_mut_ptr() as *mut _,
                reply.len() as u32,
                timeout_ms,
            );
            IcmpCloseHandle(handle);
            if n == 0 {
                return None;
            }
            let echo = &*(reply.as_ptr() as *const ICMP_ECHO_REPLY);
            (echo.Status == 0).then(|| (echo.RoundTripTime as u64).max(1))
        }
    }

    pub fn is_admin() -> bool {
        unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
    }

    /// Runs `file params` elevated through UAC (`ShellExecuteEx` verb `runas`, hidden window) and
    /// waits up to `wait_ms` for its exit code. A cancelled prompt is `TUN_DENIED`.
    pub fn run_elevated(file: &str, params: &str, wait_ms: u32) -> Result<u32, String> {
        use windows_sys::Win32::Foundation::ERROR_CANCELLED;
        use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
        use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;
        let verb = to_wide("runas");
        let file_w = to_wide(file);
        let params_w = to_wide(params);
        unsafe {
            let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
            info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
            info.lpVerb = verb.as_ptr();
            info.lpFile = file_w.as_ptr();
            info.lpParameters = params_w.as_ptr();
            info.nShow = SW_HIDE;
            if ShellExecuteExW(&mut info) == 0 {
                let err = GetLastError();
                return Err(if err == ERROR_CANCELLED { super::TUN_DENIED.into() } else { super::TUN_NEEDS_ADMIN.into() });
            }
            if info.hProcess.is_null() {
                return Err(super::TUN_NEEDS_ADMIN.into());
            }
            WaitForSingleObject(info.hProcess, wait_ms);
            let mut code = 1u32;
            GetExitCodeProcess(info.hProcess, &mut code);
            CloseHandle(info.hProcess);
            Ok(code)
        }
    }

    /// Tells WinINet (Edge, Chrome, the system) that the proxy settings in the registry changed,
    /// so open browsers use them without a restart.
    pub fn wininet_refresh() {
        use windows_sys::Win32::Networking::WinInet::{InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED};
        unsafe {
            InternetSetOptionW(std::ptr::null(), INTERNET_OPTION_SETTINGS_CHANGED, std::ptr::null(), 0);
            InternetSetOptionW(std::ptr::null(), INTERNET_OPTION_REFRESH, std::ptr::null(), 0);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// System proxy
// ---------------------------------------------------------------------------------------------

#[cfg(target_os = "windows")]
const INET_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";

/// Points the user's system proxy at V2Open's local listeners. The previous values are saved to
/// `proxy-backup.json` in `support` once, so [`disable_system_proxy`] (and `recover` after a crash)
/// can put them back.
pub fn enable_system_proxy(support: &Path, host: &str, socks: &str, http: &str, socks_on: bool, http_on: bool) {
    let backup = support.join(BACKUP);
    if !backup.exists() {
        let _ = fs::write(&backup, read_system_proxy().to_string());
    }
    #[cfg(target_os = "windows")]
    {
        let Some(server) = windows_proxy_server(host, socks, http, socks_on, http_on) else { return };
        reg_set("ProxyServer", "REG_SZ", &server);
        reg_set("ProxyOverride", "REG_SZ", WINDOWS_BYPASS);
        reg_set("ProxyEnable", "REG_DWORD", "1");
        win::wininet_refresh();
    }
    #[cfg(target_os = "linux")]
    {
        if gsettings_available() {
            for args in gnome_enable_commands(host, socks, http, socks_on, http_on) {
                let args: Vec<&str> = args.iter().map(String::as_str).collect();
                let _ = status_ok("gsettings", &args);
            }
        }
        if let Some(tool) = kde_tools() {
            for (key, value) in kde_enable_values(host, socks, http, socks_on, http_on) {
                run_args(tool.write, &kde_write_args(key, Some(&value)));
            }
            kde_reparse();
        }
    }
}

/// Restores the system proxy saved by [`enable_system_proxy`] and deletes the backup.
pub fn disable_system_proxy(support: &Path) {
    let backup = support.join(BACKUP);
    let Ok(raw) = fs::read_to_string(&backup) else { return };
    let saved: Value = serde_json::from_str(&raw).unwrap_or(json!({}));
    #[cfg(target_os = "windows")]
    {
        let enable = saved["ProxyEnable"].as_str().unwrap_or("0");
        reg_set("ProxyEnable", "REG_DWORD", if enable.is_empty() { "0" } else { enable });
        for name in ["ProxyServer", "ProxyOverride"] {
            match saved[name].as_str() {
                Some(value) => reg_set(name, "REG_SZ", value),
                None => {
                    let _ = status_ok("reg", &["delete", INET_KEY, "/v", name, "/f"]);
                }
            }
        }
        win::wininet_refresh();
    }
    #[cfg(target_os = "linux")]
    {
        if gsettings_available() {
            for (schema, key) in GNOME_KEYS {
                if let Some(value) = saved[format!("{schema} {key}")].as_str() {
                    let _ = status_ok("gsettings", &["set", schema, key, value]);
                }
            }
        }
        if let Some(tool) = kde_tools() {
            if saved.get("kde ProxyType").is_some() {
                for args in kde_restore_commands(&saved) {
                    run_args(tool.write, &args);
                }
                kde_reparse();
            }
        }
    }
    let _ = saved;
    let _ = fs::remove_file(backup);
}

/// The current system proxy settings, as saved in the backup file.
fn read_system_proxy() -> Value {
    #[cfg(target_os = "windows")]
    {
        let mut saved = json!({});
        for name in ["ProxyEnable", "ProxyServer", "ProxyOverride"] {
            let out = text("reg", &["query", INET_KEY, "/v", name]);
            if let Some(value) = parse_reg_value(&out, name) {
                saved[name] = json!(value);
            }
        }
        saved
    }
    #[cfg(target_os = "linux")]
    {
        let mut saved = json!({});
        if gsettings_available() {
            for (schema, key) in GNOME_KEYS {
                let value = text("gsettings", &["get", schema, key]);
                let value = value.trim();
                if !value.is_empty() {
                    saved[format!("{schema} {key}")] = json!(value);
                }
            }
        }
        if let Some(tool) = kde_tools() {
            for key in KDE_KEYS {
                let value = text(tool.read, &["--file", "kioslaverc", "--group", KDE_GROUP, "--key", key]);
                saved[format!("kde {key}")] = json!(value.trim());
            }
        }
        saved
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        json!({})
    }
}

/// Windows `ProxyServer` value: `http=h:p;https=h:p;socks=h:p` (None when both listeners are off).
pub fn windows_proxy_server(host: &str, socks: &str, http: &str, socks_on: bool, http_on: bool) -> Option<String> {
    let mut parts = Vec::new();
    if http_on {
        parts.push(format!("http={host}:{http}"));
        parts.push(format!("https={host}:{http}"));
    }
    if socks_on {
        parts.push(format!("socks={host}:{socks}"));
    }
    (!parts.is_empty()).then(|| parts.join(";"))
}

/// Windows `ProxyOverride`: local addresses skip the proxy.
pub const WINDOWS_BYPASS: &str = "localhost;127.*;10.*;172.16.*;192.168.*;<local>";

/// `reg query` output: `    ProxyEnable    REG_DWORD    0x1` → `1` (DWORDs as decimal).
pub fn parse_reg_value(out: &str, name: &str) -> Option<String> {
    out.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        if parts.next()? != name {
            return None;
        }
        let kind = parts.next()?;
        let value = parts.collect::<Vec<_>>().join(" ");
        if kind == "REG_DWORD" {
            let hex = value.trim_start_matches("0x");
            return u32::from_str_radix(hex, 16).ok().map(|n| n.to_string());
        }
        Some(value)
    })
}

#[cfg(target_os = "windows")]
fn reg_set(name: &str, kind: &str, value: &str) {
    let _ = status_ok("reg", &["add", INET_KEY, "/v", name, "/t", kind, "/d", value, "/f"]);
}

fn run_args(bin: &str, args: &[String]) {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let _ = status_ok(bin, &args);
}

/// GNOME (and most GTK desktops) proxy keys saved and restored.
pub const GNOME_KEYS: [(&str, &str); 8] = [
    ("org.gnome.system.proxy", "mode"),
    ("org.gnome.system.proxy", "ignore-hosts"),
    ("org.gnome.system.proxy.http", "host"),
    ("org.gnome.system.proxy.http", "port"),
    ("org.gnome.system.proxy.https", "host"),
    ("org.gnome.system.proxy.https", "port"),
    ("org.gnome.system.proxy.socks", "host"),
    ("org.gnome.system.proxy.socks", "port"),
];

/// `gsettings` argument lists that point GNOME at V2Open's listeners.
pub fn gnome_enable_commands(host: &str, socks: &str, http: &str, socks_on: bool, http_on: bool) -> Vec<Vec<String>> {
    let set = |schema: &str, key: &str, value: String| vec!["set".to_string(), schema.to_string(), key.to_string(), value];
    let mut out = Vec::new();
    if http_on {
        out.push(set("org.gnome.system.proxy.http", "host", format!("'{host}'")));
        out.push(set("org.gnome.system.proxy.http", "port", http.to_string()));
        out.push(set("org.gnome.system.proxy.https", "host", format!("'{host}'")));
        out.push(set("org.gnome.system.proxy.https", "port", http.to_string()));
    }
    if socks_on {
        out.push(set("org.gnome.system.proxy.socks", "host", format!("'{host}'")));
        out.push(set("org.gnome.system.proxy.socks", "port", socks.to_string()));
    }
    out.push(set("org.gnome.system.proxy", "ignore-hosts", "['localhost', '127.0.0.0/8', '::1', '*.local']".into()));
    out.push(set("org.gnome.system.proxy", "mode", "'manual'".into()));
    out
}

#[cfg(target_os = "linux")]
fn gsettings_available() -> bool {
    status_ok("gsettings", &["get", "org.gnome.system.proxy", "mode"])
}

/// KDE Plasma keeps its proxy in `~/.config/kioslaverc`, group `Proxy Settings`.
pub const KDE_GROUP: &str = "Proxy Settings";
/// KDE keys saved and restored.
pub const KDE_KEYS: [&str; 5] = ["ProxyType", "httpProxy", "httpsProxy", "socksProxy", "NoProxyFor"];

/// Whether the session is KDE Plasma (`XDG_CURRENT_DESKTOP` such as `KDE`).
pub fn is_kde(xdg_current_desktop: &str) -> bool {
    xdg_current_desktop.split(':').any(|d| d.trim().eq_ignore_ascii_case("kde"))
}

/// The kwriteconfig / kreadconfig pair to use: Plasma 6 first, then Plasma 5.
pub struct KdeTools {
    pub write: &'static str,
    pub read: &'static str,
}

#[cfg(target_os = "linux")]
fn kde_tools() -> Option<KdeTools> {
    if !is_kde(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default()) {
        return None;
    }
    if in_path("kwriteconfig6") {
        return Some(KdeTools { write: "kwriteconfig6", read: "kreadconfig6" });
    }
    if in_path("kwriteconfig5") {
        return Some(KdeTools { write: "kwriteconfig5", read: "kreadconfig5" });
    }
    None
}

/// KDE values for V2Open's listeners: `ProxyType=1` (manual) and `scheme://host port` entries.
/// A listener that is off gets an empty value (KDE then dials directly for that scheme).
pub fn kde_enable_values(host: &str, socks: &str, http: &str, socks_on: bool, http_on: bool) -> Vec<(&'static str, String)> {
    let http_value = if http_on { format!("http://{host} {http}") } else { String::new() };
    vec![
        ("ProxyType", "1".into()),
        ("httpProxy", http_value.clone()),
        ("httpsProxy", http_value),
        ("socksProxy", if socks_on { format!("socks://{host} {socks}") } else { String::new() }),
        ("NoProxyFor", "localhost,127.0.0.1,::1,.local".into()),
    ]
}

/// `kwriteconfig` arguments for one key; `None` deletes it.
pub fn kde_write_args(key: &str, value: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = ["--file", "kioslaverc", "--group", KDE_GROUP, "--key", key].iter().map(|s| s.to_string()).collect();
    match value {
        Some(value) => args.push(value.to_string()),
        None => args.push("--delete".into()),
    }
    args
}

/// `kwriteconfig` argument lists that put the saved KDE keys back (`kde <Key>` in the backup).
/// A key that was empty before is deleted, so KDE falls back to its default (no proxy).
pub fn kde_restore_commands(saved: &Value) -> Vec<Vec<String>> {
    KDE_KEYS
        .iter()
        .map(|key| {
            let value = saved[format!("kde {key}")].as_str().unwrap_or("");
            kde_write_args(key, (!value.is_empty()).then_some(value))
        })
        .collect()
}

/// `dbus-send` arguments that make running KDE apps re-read `kioslaverc`.
pub fn kde_reparse_args() -> Vec<&'static str> {
    vec!["--type=signal", "/KIO/Scheduler", "org.kde.KIO.Scheduler.reparseSlaveConfiguration", "string:"]
}

#[cfg(target_os = "linux")]
fn kde_reparse() {
    let _ = status_ok("dbus-send", &kde_reparse_args());
}

// ---------------------------------------------------------------------------------------------
// Elevation and TUN mode
// ---------------------------------------------------------------------------------------------

/// Whether this process may create a TUN device: administrator on Windows, root on Linux.
pub fn elevated() -> bool {
    #[cfg(target_os = "windows")]
    {
        win::is_admin()
    }
    #[cfg(not(target_os = "windows"))]
    {
        unsafe { libc::geteuid() == 0 }
    }
}

/// Linux: runs `sh -c script` as root (directly when root, else one `pkexec` prompt).
/// `Err(TUN_DENIED)` when the prompt was dismissed, `Err(TUN_NEEDS_ROOT)` without polkit.
#[cfg(target_os = "linux")]
fn run_root_sh(script: &str) -> Result<std::process::Output, String> {
    let out = if elevated() {
        crate::platform::cmd("sh").args(["-c", script]).stdin(Stdio::null()).output()
    } else if in_path("pkexec") {
        crate::platform::cmd("pkexec").args(["sh", "-c", script]).stdin(Stdio::null()).output()
    } else {
        return Err(TUN_NEEDS_ROOT.into());
    }
    .map_err(|e| e.to_string())?;
    // pkexec: 126 = the user dismissed the prompt, 127 = not authorized.
    if !elevated() && matches!(out.status.code(), Some(126) | Some(127)) {
        return Err(TUN_DENIED.into());
    }
    Ok(out)
}

/// Starts sing-box with config `cfg` for TUN mode (its own `tun` inbound) and returns its pid.
/// `hold` already holds `token` (written by the core, see `platform::bash_supervised_script`):
/// the supervisor stops sing-box when the app dies or the hold no longer holds the token, so
/// [`stop_tun`] (and a reconnect) need no second prompt.
///
/// - Windows: a hidden PowerShell supervisor ([`ps_supervisor_script`]) started elevated through
///   one UAC prompt per connect (no prompt when the app already runs as administrator). Wintun
///   needs `wintun.dll` next to `sing-box.exe` (the supervisor starts sing-box in that folder).
/// - Linux: the Mac's supervised bash script, as root through `pkexec` (one polkit prompt per
///   connect) or directly when already root.
pub fn start_tun(singbox: &Path, cfg: &Path, log: &Path, pidfile: &Path, hold: &Path, token: &str) -> Result<u32, String> {
    let dir = pidfile.parent().unwrap_or(Path::new("."));
    #[cfg(target_os = "windows")]
    {
        let script = dir.join("tun.ps1");
        let body = ps_supervisor_script(singbox, cfg, log, pidfile, hold, token, std::process::id());
        // A BOM: Windows PowerShell 5 reads BOM-less scripts in the ANSI code page, which breaks
        // non-ASCII user folders.
        fs::write(&script, format!("\u{feff}{body}")).map_err(|e| e.to_string())?;
        let params = ps_file_params(&script);
        let code = if elevated() {
            let args: Vec<String> = ps_file_args(&script);
            quiet(&mut Command::new("powershell.exe")).args(&args).stdin(Stdio::null()).status().map_err(|e| e.to_string())?.code().unwrap_or(1) as u32
        } else {
            win::run_elevated("powershell.exe", &params, 30_000)?
        };
        if code != 0 {
            return Err(last_log_line(log));
        }
        let pid = read_pid(pidfile);
        if pid == 0 || !alive(pid) {
            return Err(last_log_line(log));
        }
        Ok(pid)
    }
    #[cfg(target_os = "linux")]
    {
        let script = dir.join("tun.sh");
        let cfg_s = cfg.display().to_string();
        let body = crate::platform::bash_supervised_script(singbox, &["run", "-c", &cfg_s], log, pidfile, std::process::id(), hold, token);
        fs::write(&script, body).map_err(|e| e.to_string())?;
        let out = run_root_sh(&format!("bash {}", crate::platform::sh_path(&script)))?;
        if !out.status.success() {
            return Err(last_log_line(log));
        }
        let pid = read_pid(pidfile);
        if pid == 0 || !alive(pid) {
            return Err(last_log_line(log));
        }
        Ok(pid)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Err("not supported on this platform".into())
    }
}

/// Waits (up to 3 s) for the TUN sing-box to stop after the core released `core.hold`; kills it
/// directly when it is still there and this process may.
pub fn stop_tun(pid: u32) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while alive(pid) && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if alive(pid) && elevated() {
        kill(pid);
    }
}

fn read_pid(pidfile: &Path) -> u32 {
    fs::read_to_string(pidfile).ok().and_then(|s| s.trim().trim_start_matches('\u{feff}').parse().ok()).unwrap_or(0)
}

/// Quotes `text` as one PowerShell single-quoted string (`'` doubled; nothing is expanded).
pub fn ps_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

fn ps_file_args(script: &Path) -> Vec<String> {
    ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"]
        .iter()
        .map(|s| s.to_string())
        .chain(std::iter::once(script.display().to_string()))
        .collect()
}

/// The command line (`lpParameters`) that runs `script` with hidden PowerShell.
pub fn ps_file_params(script: &Path) -> String {
    format!("-NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{}\"", script.display())
}

/// The elevated Windows TUN supervisor, the PowerShell twin of `platform::bash_supervised_script`.
///
/// Run without arguments (elevated) it stops an older sing-box named in the pid file, starts
/// itself again hidden with `-Watch` and exits 0 once sing-box runs (1 after 8 s without). The
/// `-Watch` copy starts sing-box (in its own folder, where `wintun.dll` lives; stderr to `log`),
/// writes the pid file and stops sing-box when the app process exits, sing-box exits, or `hold`
/// no longer holds `token`; then it cleans up the hold and pid file only when they are still its
/// own (a newer start's files are left alone).
pub fn ps_supervisor_script(bin: &Path, cfg: &Path, log: &Path, pidfile: &Path, hold: &Path, token: &str, app_pid: u32) -> String {
    let q = |p: &Path| ps_quote(&p.display().to_string());
    format!(
        r#"param([switch]$Watch)
$ErrorActionPreference = 'SilentlyContinue'
$Bin = {bin}
$Cfg = {cfg}
$Log = {log}
$PidFile = {pidfile}
$Hold = {hold}
$Token = {token}
$AppPid = {app_pid}
function Read-Text($path) {{ try {{ return ([string](Get-Content -LiteralPath $path -Raw -ErrorAction Stop)).Trim() }} catch {{ return '' }} }}
if (-not $Watch) {{
  $old = Read-Text $PidFile
  if ($old -match '^\d+$') {{
    $p = Get-Process -Id ([int]$old) -ErrorAction SilentlyContinue
    if ($p -and $p.Path -eq $Bin) {{ Stop-Process -Id $p.Id -Force }}
  }}
  Remove-Item -LiteralPath $PidFile -Force -ErrorAction SilentlyContinue
  Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -ArgumentList @('-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-WindowStyle','Hidden','-File',('"' + $PSCommandPath + '"'),'-Watch')
  for ($i = 0; $i -lt 80; $i++) {{
    Start-Sleep -Milliseconds 100
    $id = Read-Text $PidFile
    if (($id -match '^\d+$') -and (Get-Process -Id ([int]$id) -ErrorAction SilentlyContinue)) {{ exit 0 }}
  }}
  exit 1
}}
$sb = Start-Process -FilePath $Bin -ArgumentList @('run','-c',('"' + $Cfg + '"')) -WorkingDirectory (Split-Path -Parent $Bin) -WindowStyle Hidden -RedirectStandardError $Log -RedirectStandardOutput ($Log + '.out') -PassThru
if (-not $sb) {{ exit 1 }}
$null = $sb.Handle
Set-Content -LiteralPath $PidFile -Value $sb.Id -NoNewline -Encoding ascii
while ((-not $sb.HasExited) -and (Get-Process -Id $AppPid -ErrorAction SilentlyContinue) -and ((Read-Text $Hold) -eq $Token)) {{
  Start-Sleep -Milliseconds 500
}}
if ($sb.HasExited) {{
  Add-Content -LiteralPath $Log -Value ((Get-Date -Format 'yyyy-MM-dd HH:mm:ss') + ' v2open: sing-box exited by itself (status ' + $sb.ExitCode + ')')
}} else {{
  Stop-Process -Id $sb.Id -Force
}}
$cur = Read-Text $Hold
if (($cur -eq '') -or ($cur -eq $Token)) {{
  Remove-Item -LiteralPath $Hold -Force -ErrorAction SilentlyContinue
  if ((Read-Text $PidFile) -eq [string]$sb.Id) {{ Remove-Item -LiteralPath $PidFile -Force -ErrorAction SilentlyContinue }}
}}
"#,
        bin = q(bin),
        cfg = q(cfg),
        log = q(log),
        pidfile = q(pidfile),
        hold = q(hold),
        token = ps_quote(token),
    )
}

fn last_log_line(log: &Path) -> String {
    let detail = fs::read_to_string(log).unwrap_or_default();
    detail.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("tunnel did not start").to_string()
}

// ---------------------------------------------------------------------------------------------
// Kill switch (blocks traffic after the tunnel died and could not be restarted)
// ---------------------------------------------------------------------------------------------

/// Linux: blackhole routes for everything but the LAN (more specific routes win), like the Mac's
/// `route -blackhole 0.0.0.0/1 + 128.0.0.0/1`, plus IPv6 global unicast. `on = false` removes them.
pub fn linux_kill_switch_script(on: bool) -> String {
    let verb = if on { "replace" } else { "del" };
    format!(
        "ip route {verb} blackhole 0.0.0.0/1; ip route {verb} blackhole 128.0.0.0/1; ip -6 route {verb} blackhole 2000::/3 2>/dev/null; exit 0"
    )
}

/// Windows: `netsh` arguments for a firewall rule that blocks outgoing traffic to public
/// addresses (LAN, loopback and link-local stay reachable). Block rules beat allow rules.
pub fn windows_kill_switch_args(on: bool) -> Vec<String> {
    let name = format!("name={KILL_SWITCH_RULE}");
    let mut args: Vec<String> = ["advfirewall", "firewall"].iter().map(|s| s.to_string()).collect();
    if on {
        args.extend(["add".to_string(), "rule".to_string(), name, "dir=out".into(), "action=block".into(), "enable=yes".into(), "profile=any".into()]);
        args.push(format!("remoteip={}", WINDOWS_PUBLIC_RANGES.join(",")));
    } else {
        args.extend(["delete".to_string(), "rule".to_string(), name]);
    }
    args
}

/// Public IPv4 ranges (everything but 0/8, 10/8, 127/8, 169.254/16, 172.16/12, 192.168/16 and
/// multicast) and IPv6 global unicast.
pub const WINDOWS_PUBLIC_RANGES: [&str; 7] = [
    "1.0.0.0-9.255.255.255",
    "11.0.0.0-126.255.255.255",
    "128.0.0.0-169.253.255.255",
    "169.255.0.0-172.15.255.255",
    "172.32.0.0-192.167.255.255",
    "192.169.0.0-223.255.255.255",
    "2000::-3fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
];

/// Joins arguments into a Windows command line (quotes arguments with spaces).
pub fn windows_cmdline(args: &[String]) -> String {
    args.iter()
        .map(|a| if a.contains(' ') { format!("\"{}\"", a.replace('"', "")) } else { a.clone() })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Installs (`on`) or removes the kill-switch block with admin rights (one UAC / polkit prompt
/// unless the app already runs elevated). True when it worked.
pub fn set_kill_switch(on: bool) -> bool {
    #[cfg(target_os = "windows")]
    {
        let args = windows_kill_switch_args(on);
        if elevated() {
            return status_ok("netsh", &args.iter().map(String::as_str).collect::<Vec<_>>()) || !on;
        }
        matches!(win::run_elevated("netsh.exe", &windows_cmdline(&args), 15_000), Ok(code) if code == 0 || !on)
    }
    #[cfg(target_os = "linux")]
    {
        run_root_sh(&linux_kill_switch_script(on)).map(|o| o.status.success()).unwrap_or(false)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reg_query_dword_and_string() {
        let out = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings\r\n    ProxyEnable    REG_DWORD    0x1\r\n\r\n";
        assert_eq!(parse_reg_value(out, "ProxyEnable").as_deref(), Some("1"));
        let out = "    ProxyServer    REG_SZ    http=127.0.0.1:10807;socks=127.0.0.1:10808\r\n";
        assert_eq!(parse_reg_value(out, "ProxyServer").as_deref(), Some("http=127.0.0.1:10807;socks=127.0.0.1:10808"));
        assert_eq!(parse_reg_value("ERROR: The system was unable to find the specified registry key or value.", "ProxyServer"), None);
    }

    #[test]
    fn tasklist_csv() {
        let out = "\"sing-box.exe\",\"4242\",\"Console\",\"1\",\"23,456 K\"\r\n";
        assert!(tasklist_has_pid(out, 4242));
        assert!(!tasklist_has_pid(out, 424));
        assert!(!tasklist_has_pid("INFO: No tasks are running which match the specified criteria.", 4242));
        let names = tasklist_names("\"System Idle Process\",\"0\",\"Services\",\"0\",\"8 K\"\r\n\"chrome.exe\",\"77\",\"Console\",\"1\",\"9 K\"\r\n");
        assert_eq!(names, vec!["chrome.exe".to_string()]);
    }

    #[test]
    fn ip_route_dev() {
        assert_eq!(parse_ip_route_dev("default via 192.168.1.1 dev wlp2s0 proto dhcp metric 600\n").as_deref(), Some("wlp2s0"));
        assert_eq!(parse_ip_route_dev("1.1.1.1 dev tun0 table 2022 src 172.19.0.1 uid 1000\n    cache\n").as_deref(), Some("tun0"));
        assert_eq!(parse_ip_route_dev(""), None);
    }

    #[test]
    fn ip_route_default_skips_tunnels_and_prefers_low_metric() {
        let out = "default dev tun0 scope link\n\
                   default via 10.2.0.1 dev wg0 proto static metric 50\n\
                   default via 192.168.1.1 dev wlp2s0 proto dhcp src 192.168.1.20 metric 600\n\
                   default via 192.168.2.1 dev enp3s0 proto dhcp metric 100\n";
        assert_eq!(parse_ip_route_default(out).as_deref(), Some("enp3s0"));
        assert_eq!(parse_ip_route_default("default dev tun0 scope link\n"), None, "only our TUN");
        assert_eq!(parse_ip_route_default("default via 10.0.0.1 dev eth0\n").as_deref(), Some("eth0"), "no metric");
        assert_eq!(parse_ip_route_default("10.0.0.0/8 dev eth0\n"), None, "not a default route");
        for name in ["tun0", "utun3", "wg0", "tailscale0", "docker0", "lo"] {
            assert!(skip_iface(name), "{name}");
        }
        for name in ["eth0", "enp3s0", "wlp2s0", "wlan0"] {
            assert!(!skip_iface(name), "{name}");
        }
    }

    fn win(index: u32, alias: &str, desc: &str, if_type: u32, metric: u32, ip: &str) -> WinIface {
        WinIface { index, alias: alias.into(), description: desc.into(), if_type, up: true, metric, addrs: vec![ip.parse().unwrap()] }
    }

    #[test]
    fn windows_physical_skips_wintun_and_vpns() {
        let routes = vec![
            win(40, "tun0", "sing-box Tunnel", 53, 5, "172.19.0.1"),
            win(31, "WireGuard", "WireGuard Tunnel", 53, 10, "10.2.0.2"),
            win(12, "Ethernet", "Intel(R) Ethernet Connection", 6, 35, "192.168.1.20"),
            win(17, "Wi-Fi", "Intel(R) Wi-Fi 6 AX201", 71, 50, "192.168.1.30"),
        ];
        let best = pick_physical(&routes).unwrap();
        assert_eq!((best.index, best.alias.as_str()), (12, "Ethernet"));
        assert_eq!(win_kind(71), "wifi");
        // A TUN adapter that reports itself as Ethernet is still caught by its 172.19.0.x address.
        let sneaky = vec![win(40, "V2", "Some adapter", 6, 1, "172.19.0.1"), win(17, "Wi-Fi", "Wi-Fi", 71, 50, "192.168.1.30")];
        assert_eq!(pick_physical(&sneaky).unwrap().index, 17);
        let mut down = win(12, "Ethernet", "Intel", 6, 1, "192.168.1.20");
        down.up = false;
        assert!(pick_physical(&[down]).is_none());
    }

    #[test]
    fn windows_proxy_values() {
        assert_eq!(windows_proxy_server("127.0.0.1", "10808", "10807", true, true).as_deref(), Some("http=127.0.0.1:10807;https=127.0.0.1:10807;socks=127.0.0.1:10808"));
        assert_eq!(windows_proxy_server("127.0.0.1", "10808", "10807", true, false).as_deref(), Some("socks=127.0.0.1:10808"));
        assert_eq!(windows_proxy_server("127.0.0.1", "10808", "10807", false, false), None);
    }

    #[test]
    fn gnome_commands() {
        let cmds = gnome_enable_commands("127.0.0.1", "10808", "10807", true, false);
        assert!(cmds.iter().all(|c| c[0] == "set"));
        assert!(cmds.contains(&vec!["set".into(), "org.gnome.system.proxy.socks".into(), "port".into(), "10808".into()]));
        assert!(!cmds.iter().any(|c| c[1] == "org.gnome.system.proxy.http"), "http off");
        assert_eq!(cmds.last().unwrap()[3], "'manual'", "mode last, after the hosts");
    }

    #[test]
    fn kde_commands() {
        assert!(is_kde("KDE"));
        assert!(is_kde("ubuntu:KDE"));
        assert!(!is_kde("GNOME"));
        assert!(!is_kde(""));
        let values = kde_enable_values("127.0.0.1", "10808", "10807", true, true);
        assert_eq!(values[0], ("ProxyType", "1".to_string()));
        assert!(values.contains(&("httpProxy", "http://127.0.0.1 10807".to_string())));
        assert!(values.contains(&("socksProxy", "socks://127.0.0.1 10808".to_string())));
        let off = kde_enable_values("127.0.0.1", "10808", "10807", false, true);
        assert!(off.contains(&("socksProxy", String::new())));
        assert_eq!(
            kde_write_args("httpProxy", Some("http://127.0.0.1 10807")),
            vec!["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy", "http://127.0.0.1 10807"]
        );
        let restore = kde_restore_commands(&json!({"kde ProxyType": "0", "kde httpProxy": "", "kde NoProxyFor": "localhost"}));
        assert_eq!(restore.len(), KDE_KEYS.len());
        assert_eq!(restore[0].last().unwrap(), "0");
        assert_eq!(restore[1].last().unwrap(), "--delete", "empty before: deleted");
        assert_eq!(restore[4].last().unwrap(), "localhost");
        assert_eq!(kde_reparse_args()[2], "org.kde.KIO.Scheduler.reparseSlaveConfiguration");
    }

    #[test]
    fn kill_switch_commands() {
        let on = linux_kill_switch_script(true);
        assert!(on.contains("ip route replace blackhole 0.0.0.0/1") && on.contains("128.0.0.0/1"), "{on}");
        assert!(linux_kill_switch_script(false).contains("ip route del blackhole 0.0.0.0/1"));
        let add = windows_kill_switch_args(true);
        assert_eq!(&add[..4], &["advfirewall", "firewall", "add", "rule"]);
        assert!(add.contains(&format!("name={KILL_SWITCH_RULE}")));
        assert!(add.iter().any(|a| a.starts_with("remoteip=1.0.0.0-9.255.255.255,")));
        let remote = add.iter().find(|a| a.starts_with("remoteip=")).unwrap();
        for lan in ["10.0.0.1", "192.168.1.1", "127.0.0.1"] {
            assert!(!remote.contains(&format!("={lan}")), "{lan} must stay reachable");
        }
        assert_eq!(windows_kill_switch_args(false), vec!["advfirewall", "firewall", "delete", "rule", "name=V2Open kill switch"]);
        assert_eq!(windows_cmdline(&windows_kill_switch_args(false)), "advfirewall firewall delete rule \"name=V2Open kill switch\"");
    }

    #[test]
    fn ps_supervisor_quotes_and_watches_the_hold() {
        assert_eq!(ps_quote("C:\\Users\\O'Neil\\a b"), "'C:\\Users\\O''Neil\\a b'");
        assert_eq!(ps_quote("$(calc)"), "'$(calc)'", "single quotes: nothing expands");
        let script = ps_supervisor_script(
            Path::new("C:\\Program Files\\V2Open\\sing-box.exe"),
            Path::new("C:\\Users\\O'Neil\\AppData\\Roaming\\V2Open\\config.json"),
            Path::new("C:\\d\\core.log"),
            Path::new("C:\\d\\core.pid"),
            Path::new("C:\\d\\core.hold"),
            "tok'en",
            4242,
        );
        assert!(script.contains("$Cfg = 'C:\\Users\\O''Neil\\AppData\\Roaming\\V2Open\\config.json'"), "{script}");
        assert!(script.contains("$Token = 'tok''en'"));
        assert!(script.contains("$AppPid = 4242"));
        assert!(script.contains("-WorkingDirectory (Split-Path -Parent $Bin)"), "wintun.dll is found next to sing-box");
        assert!(script.contains("(Read-Text $Hold) -eq $Token"));
        assert!(script.contains("v2open: sing-box exited by itself"), "same marker as the bash supervisor");
        assert_eq!(ps_file_params(Path::new("C:\\d e\\tun.ps1")), "-NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -File \"C:\\d e\\tun.ps1\"");
    }
}
