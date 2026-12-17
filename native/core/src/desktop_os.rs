//! Windows and desktop Linux glue: system proxy, TUN start/stop with admin rights, process checks.
//!
//! The Mac uses `networksetup`, `osascript` and the `elevate` helper for the same jobs; Android
//! does all of it in its `VpnService`. Everything here shells out to tools that ship with the OS
//! (`reg.exe`, `tasklist`, `taskkill`, `net`, `gsettings`, `pkexec`), so no new dependencies.
//!
//! Compiled for Windows and Linux, and for unit tests everywhere (the parsers are pure).
#![allow(dead_code)]
#![cfg_attr(not(any(target_os = "windows", target_os = "linux")), allow(unused_variables))]

use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

/// Stable error: TUN mode on Windows when the app is not running as administrator.
pub const TUN_NEEDS_ADMIN: &str = "tun mode needs administrator rights";
/// Stable error: TUN mode on Linux without root and without `pkexec` (polkit).
pub const TUN_NEEDS_ROOT: &str = "tun mode needs root (install polkit/pkexec or run as root)";
/// Stable error: the admin prompt was cancelled (same text as the Mac).
pub const TUN_DENIED: &str = "VPN permission was denied";

const BACKUP: &str = "proxy-backup.json";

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

// ---------------------------------------------------------------------------------------------
// Processes
// ---------------------------------------------------------------------------------------------

/// Whether process `pid` is running.
pub fn alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        let out = text("tasklist", &["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"]);
        tasklist_has_pid(&out, pid)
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
// Network interfaces (Linux; Windows has no cheap equivalent without new deps)
// ---------------------------------------------------------------------------------------------

/// The interface of the default route (`ip route show default` → `dev eth0`). `None` on Windows.
pub fn default_iface() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let out = text("ip", &["route", "show", "default"]);
        parse_ip_route_dev(&out).filter(|dev| !crate::platform::is_tunnel_iface(dev))
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// `default via 192.168.1.1 dev wlp2s0 proto dhcp …` → `wlp2s0`.
pub fn parse_ip_route_dev(out: &str) -> Option<String> {
    out.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        while let Some(word) = words.next() {
            if word == "dev" {
                return words.next().map(str::to_string);
            }
        }
        None
    })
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
        let mut parts = Vec::new();
        if http_on {
            parts.push(format!("http={host}:{http}"));
            parts.push(format!("https={host}:{http}"));
        }
        if socks_on {
            parts.push(format!("socks={host}:{socks}"));
        }
        if parts.is_empty() {
            return;
        }
        reg_set("ProxyServer", "REG_SZ", &parts.join(";"));
        reg_set("ProxyOverride", "REG_SZ", "localhost;127.*;10.*;192.168.*;<local>");
        reg_set("ProxyEnable", "REG_DWORD", "1");
    }
    #[cfg(target_os = "linux")]
    {
        // GNOME (and most GTK desktops). KDE keeps its own settings in kioslaverc: TODO.
        if !gsettings_available() {
            return;
        }
        if http_on {
            gset("org.gnome.system.proxy.http", "host", &format!("'{host}'"));
            gset("org.gnome.system.proxy.http", "port", http);
            gset("org.gnome.system.proxy.https", "host", &format!("'{host}'"));
            gset("org.gnome.system.proxy.https", "port", http);
        }
        if socks_on {
            gset("org.gnome.system.proxy.socks", "host", &format!("'{host}'"));
            gset("org.gnome.system.proxy.socks", "port", socks);
        }
        gset("org.gnome.system.proxy", "ignore-hosts", "['localhost', '127.0.0.0/8', '::1', '*.local']");
        gset("org.gnome.system.proxy", "mode", "'manual'");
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
    }
    #[cfg(target_os = "linux")]
    {
        if gsettings_available() {
            for (schema, key) in GNOME_KEYS {
                if let Some(value) = saved[format!("{schema} {key}")].as_str() {
                    gset(schema, key, value);
                }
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
        saved
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        json!({})
    }
}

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

#[cfg(target_os = "linux")]
const GNOME_KEYS: [(&str, &str); 8] = [
    ("org.gnome.system.proxy", "mode"),
    ("org.gnome.system.proxy", "ignore-hosts"),
    ("org.gnome.system.proxy.http", "host"),
    ("org.gnome.system.proxy.http", "port"),
    ("org.gnome.system.proxy.https", "host"),
    ("org.gnome.system.proxy.https", "port"),
    ("org.gnome.system.proxy.socks", "host"),
    ("org.gnome.system.proxy.socks", "port"),
];

#[cfg(target_os = "linux")]
fn gsettings_available() -> bool {
    status_ok("gsettings", &["get", "org.gnome.system.proxy", "mode"])
}

#[cfg(target_os = "linux")]
fn gset(schema: &str, key: &str, value: &str) {
    let _ = status_ok("gsettings", &["set", schema, key, value]);
}

// ---------------------------------------------------------------------------------------------
// TUN mode
// ---------------------------------------------------------------------------------------------

/// Whether this process may create a TUN device: administrator on Windows, root on Linux.
pub fn elevated() -> bool {
    #[cfg(target_os = "windows")]
    {
        // `net session` only succeeds in an elevated process.
        status_ok("net", &["session"])
    }
    #[cfg(not(target_os = "windows"))]
    {
        unsafe { libc::geteuid() == 0 }
    }
}

/// Starts sing-box with config `cfg` for TUN mode (its own `tun` inbound) and returns its pid.
///
/// - Windows: the app itself must run as administrator (sing-box's wintun needs it); otherwise
///   errors with [`TUN_NEEDS_ADMIN`].
/// - Linux: runs the same supervised bash script as the Mac, as root through `pkexec` (one polkit
///   prompt per connect) or directly when already root. The script stops sing-box when the app dies
///   or `core.hold` is removed, so [`stop_tun`] needs no second prompt.
pub fn start_tun(singbox: &Path, cfg: &Path, log: &Path, pidfile: &Path) -> Result<u32, String> {
    let _ = fs::remove_file(pidfile);
    #[cfg(target_os = "windows")]
    {
        if !elevated() {
            return Err(TUN_NEEDS_ADMIN.into());
        }
        let out = fs::File::create(log).map_err(|e| e.to_string())?;
        let err = out.try_clone().map_err(|e| e.to_string())?;
        let mut child = quiet(&mut Command::new(singbox))
            .args(["run", "-c"])
            .arg(cfg)
            .stdin(Stdio::null())
            .stdout(Stdio::from(out))
            .stderr(Stdio::from(err))
            .spawn()
            .map_err(|e| e.to_string())?;
        let pid = child.id();
        let _ = fs::write(pidfile, pid.to_string());
        std::thread::sleep(std::time::Duration::from_millis(600));
        if let Ok(Some(_)) = child.try_wait() {
            return Err(last_log_line(log));
        }
        // Not waited on: `stop_tun` ends it with taskkill.
        std::mem::forget(child);
        Ok(pid)
    }
    #[cfg(target_os = "linux")]
    {
        let dir = pidfile.parent().unwrap_or(Path::new("."));
        let script = dir.join("tun.sh");
        let hold = dir.join("core.hold");
        let token = format!("{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        fs::write(&hold, token.as_bytes()).map_err(|e| e.to_string())?;
        let cfg_s = cfg.display().to_string();
        let body = crate::platform::bash_supervised_script(singbox, &["run", "-c", &cfg_s], log, pidfile, std::process::id(), &hold, &token);
        fs::write(&script, body).map_err(|e| e.to_string())?;
        let script_s = script.display().to_string();
        let result = if elevated() {
            Command::new("bash").arg(&script_s).stdin(Stdio::null()).output()
        } else if status_ok("which", &["pkexec"]) {
            Command::new("pkexec").args(["bash", &script_s]).stdin(Stdio::null()).output()
        } else {
            let _ = fs::remove_file(&hold);
            return Err(TUN_NEEDS_ROOT.into());
        };
        let out = result.map_err(|e| e.to_string())?;
        if !out.status.success() {
            let _ = fs::remove_file(&hold);
            // pkexec: 126 = the user dismissed the prompt, 127 = not authorized.
            if matches!(out.status.code(), Some(126) | Some(127)) && !elevated() {
                return Err(TUN_DENIED.into());
            }
            return Err(last_log_line(log));
        }
        let pid: u32 = fs::read_to_string(pidfile).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        if pid == 0 || !alive(pid) {
            let _ = fs::remove_file(&hold);
            return Err(last_log_line(log));
        }
        Ok(pid)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Err("not supported on this platform".into())
    }
}

/// Stops the TUN sing-box started by [`start_tun`].
pub fn stop_tun(dir: &Path, pid: u32) {
    #[cfg(target_os = "windows")]
    {
        let _ = dir;
        kill(pid);
    }
    #[cfg(target_os = "linux")]
    {
        // The root supervisor stops sing-box within ~0.5 s once its hold file is gone.
        let _ = fs::remove_file(dir.join("core.hold"));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while alive(pid) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if alive(pid) && elevated() {
            kill(pid);
        }
    }
}

fn last_log_line(log: &Path) -> String {
    let detail = fs::read_to_string(log).unwrap_or_default();
    detail.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("tunnel did not start").to_string()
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
    }

    #[test]
    fn ip_route_dev() {
        assert_eq!(parse_ip_route_dev("default via 192.168.1.1 dev wlp2s0 proto dhcp metric 600\n").as_deref(), Some("wlp2s0"));
        assert_eq!(parse_ip_route_dev(""), None);
    }
}
