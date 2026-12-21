use std::path::PathBuf;
use std::process::Command;

#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct NetStatus {
    pub kind: String,
    pub ssid: String,
    pub iface: String,
    pub wifi_iface: String,
    pub cell_iface: String,
    pub has_wifi: bool,
    pub has_cellular: bool,
    pub has_ethernet: bool,
}

pub fn status() -> NetStatus {
    // Android has no `networksetup` / `route`; the app's VPN service watches the network itself.
    if cfg!(target_os = "android") {
        return NetStatus::default();
    }
    // Windows / desktop Linux: the default-route interface, plus the SSID when it is Wi-Fi.
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        let phys = crate::desktop_os::physical().unwrap_or_default();
        let kind = if phys.kind.is_empty() { "other".to_string() } else { phys.kind };
        let ssid = if kind == "wifi" { crate::wifi::ssid() } else { String::new() };
        return NetStatus { has_wifi: kind == "wifi", has_ethernet: kind == "ethernet", kind, ssid, iface: phys.name, ..NetStatus::default() };
    }
    #[allow(unreachable_code)]
    mac_status()
}

pub fn icloud_library() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let candidates = [
        home.join("Library/Mobile Documents/com~apple~CloudDocs"),
        home.join("iCloudDrive"),
        home.join("Library/Mobile Documents/com~apple~CloudDocs"),
    ];
    for base in candidates {
        if base.is_dir() {
            let dir = base.join("V2Open");
            std::fs::create_dir_all(&dir).ok()?;
            return Some(dir.join("library.json"));
        }
    }
    None
}

pub fn process_rss_bytes(pid: u32) -> u64 {
    if pid == 0 {
        return 0;
    }
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    return crate::desktop_os::rss_bytes(pid);
    #[allow(unreachable_code)]
    let out = command(&["ps", "-o", "rss=", "-p", &pid.to_string()]);
    let kb = out.trim().parse::<u64>().unwrap_or(0);
    kb * 1024
}

pub fn alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    return crate::desktop_os::alive(pid);
    #[allow(unreachable_code)]
    cmd("ps").args(["-p", &pid.to_string()]).output().map(|out| out.status.success()).unwrap_or(false)
}

pub fn is_tunnel_iface(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with("utun")
        || n.starts_with("tun") // Android VPN interface (tun0)
        || n.starts_with("ipsec")
        || n.starts_with("ppp")
        || n.starts_with("awdl")
        || n.starts_with("llw")
        || n.starts_with("ap")
        || n.starts_with("gif")
        || n.starts_with("stf")
        || n.starts_with("bridge")
        || n == "lo0"
        || n.starts_with("lo")
}

pub fn physical_iface() -> Option<String> {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    return crate::desktop_os::default_iface();
    #[allow(unreachable_code)]
    let text = command(&["ifconfig"]);
    let mut current = String::new();
    let mut fallback = None;
    for line in text.lines() {
        if !line.starts_with('\t') && !line.starts_with(' ') {
            current = line.split(':').next().unwrap_or("").trim().to_string();
            continue;
        }
        let Some(rest) = line.trim().strip_prefix("inet ") else { continue };
        let ip = rest.split_whitespace().next().unwrap_or("");
        if ip.is_empty() || dummy_vpn_ip(ip) || is_tunnel_iface(&current) {
            continue;
        }
        if current.starts_with("en") {
            return Some(current);
        }
        if fallback.is_none() {
            fallback = Some(current.clone());
        }
    }
    fallback
}

pub fn iface_names() -> Vec<String> {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    return crate::desktop_os::iface_names();
    #[allow(unreachable_code)]
    let text = command(&["ifconfig", "-l"]);
    text.split_whitespace()
        .map(|s| s.to_string())
        .filter(|s| !is_tunnel_iface(s) && s != "lo0")
        .collect()
}

pub(crate) fn dummy_vpn_ip(ip: &str) -> bool {
    ip.starts_with("127.")
        || ip.starts_with("169.254.")
        || ip.starts_with("240.")
        || ip.starts_with("198.18.")
        || ip.starts_with("198.19.")
        || ip.starts_with("172.19.0.")
}

fn mac_status() -> NetStatus {
    let ports = command(&["networksetup", "-listallhardwareports"]);
    let mut wifi = String::new();
    let mut cell = String::new();
    let mut cellular = false;
    let mut ethernet = false;
    let mut current = String::new();
    for line in ports.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Hardware Port:") {
            current = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("Device:") {
            let device = rest.trim();
            let name = current.to_ascii_lowercase();
            if name.contains("wi-fi") || name.contains("airport") {
                wifi = device.to_string();
            } else if name.contains("iphone") || name.contains("cellular") {
                cellular = true;
                cell = device.to_string();
            } else if name.contains("ethernet") || name.contains("lan") || name.contains("thunderbolt") {
                ethernet = true;
            }
        }
    }
    let route = command(&["route", "-n", "get", "default"]);
    let iface = route.lines().find_map(|l| l.trim().strip_prefix("interface:").map(|s| s.trim().to_string())).unwrap_or_default();
    let ssid = if wifi.is_empty() {
        String::new()
    } else {
        let out = command(&["networksetup", "-getairportnetwork", &wifi]);
        out.split(':').nth(1).map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !s.to_ascii_lowercase().contains("not associated")).unwrap_or_default()
    };
    let kind = if !ssid.is_empty() || iface == wifi {
        "wifi".into()
    } else if cellular {
        "cellular".into()
    } else if ethernet {
        "ethernet".into()
    } else {
        "other".into()
    };
    let has_wifi = !wifi.is_empty();
    NetStatus { kind, ssid, iface, wifi_iface: wifi, cell_iface: cell, has_wifi, has_cellular: cellular, has_ethernet: ethernet }
}

fn command(args: &[&str]) -> String {
    let Some((bin, rest)) = args.split_first() else { return String::new() };
    quiet(&mut Command::new(bin)).args(rest).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}

/// A `Command` that opens no console window on Windows (see `desktop_os::quiet`); no-op elsewhere.
pub fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(target_os = "windows")]
    crate::desktop_os::quiet(cmd);
    cmd
}

/// `Command::new(bin)` that opens no console window on Windows. Every child process the core
/// starts (engines, sidecars, `sing-box check`, diagnostics) goes through this or [`quiet`].
pub fn cmd<S: AsRef<std::ffi::OsStr>>(bin: S) -> Command {
    let mut command = Command::new(bin);
    quiet(&mut command);
    command
}

/// File name of executable `name` on this OS: `xray.exe` on Windows, `xray` elsewhere.
pub fn exe_name(name: &str) -> String {
    exe_name_for(name, std::env::consts::OS)
}

/// [`exe_name`] for `os` (`std::env::consts::OS` values); names that already end in `.exe` stay.
pub fn exe_name_for(name: &str, os: &str) -> String {
    if os == "windows" && !name.to_ascii_lowercase().ends_with(".exe") {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// Index of the physical interface probes are pinned to (`None` when unknown).
pub fn physical_index() -> Option<u32> {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        return crate::desktop_os::physical().map(|p| p.index).filter(|i| *i != 0);
    }
    #[allow(unreachable_code)]
    {
        let idx = iface_index(&physical_iface()?);
        if idx == 0 { None } else { Some(idx) }
    }
}

/// Whether the internet route currently goes through a tunnel interface (ours or another VPN's).
pub fn default_route_is_tunnel() -> bool {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        return crate::desktop_os::tunnel_active();
    }
    #[allow(unreachable_code)]
    is_tunnel_iface(&status().iface)
}

/// Pins `socket` to interface `index` so a probe leaves through the physical NIC, not through our
/// own TUN (or another VPN):
/// - macOS / iOS: `IP_BOUND_IF` / `IPV6_BOUND_IF`.
/// - Linux: `SO_BINDTODEVICE` (allowed without CAP_NET_RAW since Linux 5.7 for an unbound
///   socket); on `EPERM` it binds the interface's IPv4 source address instead, and when that is
///   not possible it leaves the socket unbound.
/// - Windows: `IP_UNICAST_IF` (index in network byte order) / `IPV6_UNICAST_IF` (host order).
/// - Android: no-op; the app keeps probes off its VPN with `VpnService.protect` instead.
pub fn bind_socket_iface(socket: &socket2::Socket, ipv4: bool, index: u32) -> std::io::Result<()> {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        use std::os::unix::io::AsRawFd;
        let idx = index as libc::c_uint;
        let (level, opt) = if ipv4 { (libc::IPPROTO_IP, libc::IP_BOUND_IF) } else { (libc::IPPROTO_IPV6, libc::IPV6_BOUND_IF) };
        let rc = unsafe { libc::setsockopt(socket.as_raw_fd(), level, opt, &idx as *const libc::c_uint as *const libc::c_void, std::mem::size_of::<libc::c_uint>() as libc::socklen_t) };
        return if rc == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) };
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::io::AsRawFd;
        let mut name = [0 as libc::c_char; libc::IF_NAMESIZE];
        if unsafe { libc::if_indextoname(index, name.as_mut_ptr()) }.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let len = name.iter().position(|c| *c == 0).unwrap_or(name.len());
        let rc = unsafe { libc::setsockopt(socket.as_raw_fd(), libc::SOL_SOCKET, libc::SO_BINDTODEVICE, name.as_ptr() as *const libc::c_void, len as libc::socklen_t) };
        if rc == 0 {
            return Ok(());
        }
        let err = std::io::Error::last_os_error();
        if !matches!(err.raw_os_error(), Some(libc::EPERM) | Some(libc::EACCES)) {
            return Err(err);
        }
        // No CAP_NET_RAW on an old kernel: the source address of the NIC, else unbound.
        if ipv4 {
            if let Some(ip) = crate::desktop_os::physical().and_then(|p| p.ipv4) {
                let _ = socket.bind(&std::net::SocketAddr::from((ip, 0)).into());
            }
        }
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::io::AsRawSocket;
        use windows_sys::Win32::Networking::WinSock::{setsockopt, IPPROTO_IP, IPPROTO_IPV6, IPV6_UNICAST_IF, IP_UNICAST_IF};
        let (level, opt, value) = if ipv4 { (IPPROTO_IP, IP_UNICAST_IF, index.to_be()) } else { (IPPROTO_IPV6, IPV6_UNICAST_IF, index) };
        let rc = unsafe { setsockopt(socket.as_raw_socket() as usize, level, opt, &value as *const u32 as *const u8, std::mem::size_of::<u32>() as i32) };
        return if rc == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) };
    }
    #[allow(unreachable_code)]
    {
        let _ = (socket, ipv4, index);
        Ok(())
    }
}

/// Interface index for `name` (0 when unknown; always 0 on Windows).
#[allow(dead_code)]
pub fn iface_index(name: &str) -> u32 {
    #[cfg(unix)]
    {
        let Ok(c) = std::ffi::CString::new(name) else { return 0 };
        unsafe { libc::if_nametoindex(c.as_ptr()) }
    }
    #[cfg(not(unix))]
    {
        let _ = name;
        0
    }
}

/// Stops process `pid` (SIGTERM; `taskkill` on Windows). Best effort.
#[allow(dead_code)]
pub fn kill_pid(pid: u32) {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    crate::desktop_os::kill(pid);
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGTERM);
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn osa_escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

/// AppleScript `do shell script` that runs a bash script path (handles spaces in `Application Support`, etc.).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn osa_run_bash_script(script: &std::path::Path, prompt: &str) -> String {
    let path = osa_escape(&script.display().to_string());
    let prompt = osa_escape(prompt);
    format!(
        "do shell script \"bash \" & quoted form of \"{path}\" with administrator privileges with prompt \"{prompt}\""
    )
}

/// Quotes `text` as one bash word: single quotes, so `$(…)`, backticks, `$VAR` and `!` stay
/// literal. Root scripts must never quote with Rust `{:?}`: that makes a double-quoted string in
/// which bash still runs `$(…)` (a profile's password could run commands as root).
pub fn sh_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// [`sh_quote`] for a path.
pub fn sh_path(path: &std::path::Path) -> String {
    sh_quote(&path.display().to_string())
}

/// Launch `bin args` so it survives AppleScript `do shell script`.
/// `nohup` fails there with "can't detach from console: Inappropriate ioctl for device".
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn bash_detach_script(bin: &std::path::Path, args: &[&str], log: &std::path::Path, pidfile: &std::path::Path) -> String {
    let mut exec = sh_path(bin);
    for arg in args {
        exec.push(' ');
        exec.push_str(&sh_quote(arg));
    }
    format!(
        "#!/bin/bash\nexport NO_COLOR=1 CLICOLOR=0 TERM=dumb\nLOG={}\nPIDFILE={}\n(\n  trap '' HUP\n  exec </dev/null\n  exec >>\"$LOG\" 2>&1\n  exec {exec}\n) &\necho $! > \"$PIDFILE\"\n",
        sh_path(log),
        sh_path(pidfile)
    )
}

/// Root tunnel that exits when `watch_pid` dies or `hold` is removed.
/// Closing the app, including a force quit, deletes the tunnel without a second password prompt.
/// The supervisor keeps sing-box running while `hold` holds `token`. A newer start writes its own
/// token there: the old supervisor then stops its sing-box but leaves the new start's hold, pid
/// file and xray bridges alone (it used to delete them, and the new tunnel stopped seconds later
/// with "the tunnel stopped unexpectedly").
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn bash_supervised_script(bin: &std::path::Path, args: &[&str], log: &std::path::Path, pidfile: &std::path::Path, watch_pid: u32, hold: &std::path::Path, token: &str) -> String {
    let mut exec = sh_path(bin);
    for arg in args {
        exec.push(' ');
        exec.push_str(&sh_quote(arg));
    }
    let support = hold.parent().unwrap_or(std::path::Path::new("."));
    // `reload_routing` drops this file to make the running sing-box re-read its config (SIGHUP).
    let reload = sh_path(&support.join("core.reload"));
    let (bin, log, pidfile, hold, support, token) = (sh_path(bin), sh_path(log), sh_path(pidfile), sh_path(hold), sh_path(support), sh_quote(token));
    format!(
        r#"#!/bin/bash
export NO_COLOR=1 CLICOLOR=0 TERM=dumb
BIN={bin}
LOG={log}
PIDFILE={pidfile}
HOLD={hold}
APP_PID={watch_pid}
SUPPORT={support}
RELOAD={reload}
TOKEN={token}
ours() {{
  local cur=""
  IFS= read -r cur < "$HOLD" 2>/dev/null
  [ "$cur" = "$TOKEN" ]
}}
stop_one() {{
  local pid="$1"
  [ -n "$pid" ] || return 0
  kill -TERM "$pid" 2>/dev/null || true
  local _
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    kill -0 "$pid" 2>/dev/null || return 0
    sleep 0.2
  done
  kill -KILL "$pid" 2>/dev/null || true
}}
if [ -f "$PIDFILE" ]; then
  OLD=$(tr -d '[:space:]' < "$PIDFILE" 2>/dev/null || true)
  CMD=$(ps -p "$OLD" -o command= 2>/dev/null || true)
  case "$CMD" in
    *"$BIN"*) stop_one "$OLD" ;;
  esac
fi
(
  trap '' HUP
  exec </dev/null
  {exec} >>"$LOG" 2>&1 &
  SB=$!
  echo "$SB" > "$PIDFILE"
  while kill -0 "$APP_PID" 2>/dev/null && kill -0 "$SB" 2>/dev/null && ours; do
    if [ -f "$RELOAD" ]; then
      rm -f "$RELOAD"
      kill -HUP "$SB" 2>/dev/null || true
    fi
    sleep 0.5
  done
  if ! kill -0 "$SB" 2>/dev/null; then
    # sing-box ended by itself: say how, for "the tunnel stopped unexpectedly" (128+N: signal N).
    wait "$SB" 2>/dev/null
    echo "$(date '+%Y-%m-%d %H:%M:%S') v2open: sing-box exited by itself (status $?)" >>"$LOG"
  fi
  stop_one "$SB"
  # The app died: nobody else stops its xray bridges. Otherwise the core stops its own, and a
  # reconnect may already have started new ones.
  kill -0 "$APP_PID" 2>/dev/null || pkill -f "$SUPPORT/xray-" 2>/dev/null || true
  # A newer start's token in the hold: its pid file and hold are not ours to touch.
  CUR=""
  IFS= read -r CUR < "$HOLD" 2>/dev/null
  if [ -z "$CUR" ] || [ "$CUR" = "$TOKEN" ]; then
    rm -f "$HOLD"
    CUR=""
    IFS= read -r CUR < "$PIDFILE" 2>/dev/null
    [ "$CUR" = "$SB" ] && rm -f "$PIDFILE"
  fi
) >/dev/null 2>&1 &
disown || true
# Up to 8 s for sing-box to come up (a slow or busy Mac took longer than the old 3 s).
for _ in $(seq 1 80); do
  PID=$(tr -d '[:space:]' < "$PIDFILE" 2>/dev/null || true)
  if [ -n "$PID" ] && kill -0 "$PID" 2>/dev/null; then
    exit 0
  fi
  sleep 0.1
done
exit 1
"#
    )
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn physical_iface_skips_tunnels() {
        if let Some(name) = physical_iface() {
            assert!(!is_tunnel_iface(&name), "{name}");
        }
    }

    #[test]
    fn supervised_script_is_valid_bash() {
        let path = std::env::temp_dir().join("v2open-supervised-test.sh");
        let script = bash_supervised_script(
            std::path::Path::new("/usr/bin/true"),
            &["run", "-c", "/tmp/v2 open/config.json"],
            std::path::Path::new("/tmp/v2 open/core.log"),
            std::path::Path::new("/tmp/v2 open/core.pid"),
            1,
            std::path::Path::new("/tmp/v2 open/core.hold"),
            "tok'en",
        );
        std::fs::write(&path, &script).unwrap();
        let status = Command::new("bash").arg("-n").arg(&path).status().unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(status.success(), "{script}");
    }

    fn listening(port: u16) -> bool {
        std::net::TcpStream::connect(("127.0.0.1", port)).is_ok()
    }

    fn wait_until(mut ok: impl FnMut() -> bool) -> bool {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            if ok() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        false
    }

    /// `reload_routing` in TUN mode relies on this: the supervisor sends SIGHUP when `core.reload`
    /// appears, and sing-box (started with HUP ignored by the subshell) re-reads its config.
    #[test]
    fn supervised_script_reloads_singbox_when_flag_appears() {
        let Some(singbox) = crate::app::locate_core() else {
            eprintln!("skip: no bundled sing-box");
            return;
        };
        let port = || std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let (first, second) = (port(), port());
        let dir = std::env::temp_dir().join(format!("v2open-reload-{}-{}", std::process::id(), first));
        std::fs::create_dir_all(&dir).unwrap();
        let config = |p: u16| format!(r#"{{"log":{{"level":"info"}},"inbounds":[{{"type":"mixed","listen":"127.0.0.1","listen_port":{p}}}]}}"#);
        let cfg = dir.join("config.json");
        std::fs::write(&cfg, config(first)).unwrap();
        let hold = dir.join("core.hold");
        std::fs::write(&hold, b"1").unwrap();
        let cfg_s = cfg.display().to_string();
        let script = bash_supervised_script(&singbox, &["run", "-c", &cfg_s], &dir.join("core.log"), &dir.join("core.pid"), std::process::id(), &hold, "1");
        let path = dir.join("tun.sh");
        std::fs::write(&path, script).unwrap();
        assert!(Command::new("bash").arg(&path).status().unwrap().success(), "supervisor started sing-box");
        assert!(wait_until(|| listening(first)), "first config is live");
        let pid = std::fs::read_to_string(dir.join("core.pid")).unwrap().trim().to_string();

        std::fs::write(&cfg, config(second)).unwrap();
        std::fs::write(dir.join("core.reload"), b"1").unwrap();
        assert!(wait_until(|| !dir.join("core.reload").exists()), "supervisor consumed the reload flag");
        assert!(wait_until(|| listening(second)), "reloaded config is live");
        assert!(wait_until(|| !listening(first)), "old inbound closed");
        assert_eq!(std::fs::read_to_string(dir.join("core.pid")).unwrap().trim(), pid, "same process, no restart");

        std::fs::remove_file(&hold).unwrap();
        assert!(wait_until(|| !listening(second)), "removing the hold stops sing-box");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Reconnecting (another config) starts a new supervisor over the same hold and pid file. The
    /// old one must stop only its own sing-box: it used to delete the new hold and pid file, and
    /// the new tunnel died a moment later ("the tunnel stopped unexpectedly").
    #[test]
    fn a_new_start_survives_the_old_supervisor() {
        let Some(singbox) = crate::app::locate_core() else {
            eprintln!("skip: no bundled sing-box");
            return;
        };
        let port = || std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let (first, second) = (port(), port());
        let dir = std::env::temp_dir().join(format!("v2open-switch-{}-{}", std::process::id(), first));
        std::fs::create_dir_all(&dir).unwrap();
        let config = |p: u16| format!(r#"{{"log":{{"level":"info"}},"inbounds":[{{"type":"mixed","listen":"127.0.0.1","listen_port":{p}}}]}}"#);
        let (hold, pidfile, log) = (dir.join("core.hold"), dir.join("core.pid"), dir.join("core.log"));
        let start = |n: u16, token: &str| {
            let cfg = dir.join(format!("config-{n}.json"));
            std::fs::write(&cfg, config(n)).unwrap();
            std::fs::write(&hold, token).unwrap();
            let cfg_s = cfg.display().to_string();
            let path = dir.join(format!("tun-{n}.sh"));
            std::fs::write(&path, bash_supervised_script(&singbox, &["run", "-c", &cfg_s], &log, &pidfile, std::process::id(), &hold, token)).unwrap();
            assert!(Command::new("bash").arg(&path).status().unwrap().success(), "supervisor {token} started");
        };
        start(first, "a");
        assert!(wait_until(|| listening(first)), "first tunnel is up");
        start(second, "b");
        assert!(wait_until(|| listening(second)), "second tunnel is up");
        assert!(wait_until(|| !listening(first)), "the old sing-box was stopped");
        std::thread::sleep(std::time::Duration::from_secs(2));
        assert!(listening(second), "the old supervisor must not stop the new tunnel");
        assert_eq!(std::fs::read_to_string(&hold).unwrap(), "b", "the new hold is kept");
        let pid: u32 = std::fs::read_to_string(&pidfile).unwrap().trim().parse().unwrap();
        assert!(alive(pid), "the pid file names the live sing-box");

        std::fs::write(&hold, "someone-else").unwrap();
        assert!(wait_until(|| !listening(second)), "a hold that is no longer ours stops the tunnel");
        assert_eq!(std::fs::read_to_string(&hold).unwrap(), "someone-else", "and is left alone");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod shell_quote_tests {
    use super::*;
    use std::process::Command;

    /// Hostile profile values must reach the root helper as one literal argument.
    const HOSTILE: &[&str] = &["$(touch PWNED)", "`touch PWNED`", "a'b\"c", "$HOME", "-x !! ; rm -rf ~", "\\'\\"];

    fn bash_echo(word: &str) -> String {
        let out = Command::new("bash").arg("-c").arg(format!("printf %s {word}")).output().unwrap();
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    #[test]
    fn quoted_words_stay_literal_in_bash() {
        for value in HOSTILE {
            assert_eq!(bash_echo(&sh_quote(value)), *value, "{value}");
        }
    }

    #[test]
    fn root_scripts_never_expand_profile_values() {
        let dir = std::env::temp_dir().join(format!("v2-shq-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let marker = dir.join("PWNED");
        let script = bash_detach_script(
            std::path::Path::new("/bin/echo"),
            &[&format!("$(touch {})", marker.display()), &format!("`touch {}`", marker.display())],
            &dir.join("out.log"),
            &dir.join("pid"),
        );
        let path = dir.join("run.sh");
        std::fs::write(&path, &script).unwrap();
        assert!(Command::new("bash").arg(&path).status().unwrap().success());
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(!marker.exists(), "a profile value ran as a command:\n{script}");
        let log = std::fs::read_to_string(dir.join("out.log")).unwrap_or_default();
        assert!(log.contains("$(touch"), "{log}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod desktop_helper_tests {
    use super::*;

    #[test]
    fn exe_names_get_exe_on_windows_only() {
        assert_eq!(exe_name_for("xray", "windows"), "xray.exe");
        assert_eq!(exe_name_for("sing-box.exe", "windows"), "sing-box.exe");
        assert_eq!(exe_name_for("pingtunnel", "linux"), "pingtunnel");
        assert_eq!(exe_name_for("dnstt", "macos"), "dnstt");
        assert_eq!(exe_name("xray"), if cfg!(windows) { "xray.exe" } else { "xray" });
    }

    #[test]
    fn loopback_bind_index_keeps_the_socket_usable() {
        // Pinning a socket to an interface must not break it (macOS IP_BOUND_IF, Linux
        // SO_BINDTODEVICE, Windows IP_UNICAST_IF, Android no-op).
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let socket = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).unwrap();
        let lo = iface_index(if cfg!(target_os = "macos") { "lo0" } else { "lo" });
        if lo != 0 {
            bind_socket_iface(&socket, true, lo).unwrap();
        }
        socket.connect_timeout(&addr.into(), std::time::Duration::from_secs(2)).unwrap();
    }
}

// ---------------------------------------------------------------------------------------------
// Who holds a local TCP port (a "port already in use" connect error names the program)
// ---------------------------------------------------------------------------------------------

/// Pid that listens on TCP `port` in `netstat -ano -p TCP` output (Windows):
/// `  TCP    127.0.0.1:10808    0.0.0.0:0    LISTENING    1234`. The state word is localized on
/// some Windows languages, so any row whose foreign address is a wildcard counts.
#[allow(dead_code)]
pub fn parse_netstat_listener(out: &str, port: u16) -> Option<u32> {
    let suffix = format!(":{port}");
    out.lines().find_map(|line| {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 || !cols[0].eq_ignore_ascii_case("TCP") || !cols[1].ends_with(&suffix) {
            return None;
        }
        let foreign = cols[2];
        if !(foreign.ends_with(":0") || foreign.ends_with(":*")) {
            return None;
        }
        cols[cols.len() - 1].parse().ok().filter(|pid: &u32| *pid > 0)
    })
}

/// First pid in `lsof -t` output (one pid per line).
#[allow(dead_code)]
pub fn parse_lsof_pid(out: &str) -> Option<u32> {
    out.lines().find_map(|l| l.trim().parse().ok().filter(|pid: &u32| *pid > 0))
}

/// The process listening on local TCP `port`, as far as the OS tools tell. Best effort: `None`
/// when the tool is missing or the owner is hidden from this user.
#[allow(dead_code)]
pub fn port_owner(port: u16) -> Option<u32> {
    #[cfg(target_os = "windows")]
    {
        let out = cmd("netstat").args(["-ano", "-p", "TCP"]).output().ok()?;
        return parse_netstat_listener(&String::from_utf8_lossy(&out.stdout), port);
    }
    #[cfg(all(unix, not(target_os = "android")))]
    {
        let out = cmd("lsof").args(["-nP", "-t", &format!("-iTCP:{port}"), "-sTCP:LISTEN"]).output().ok()?;
        return parse_lsof_pid(&String::from_utf8_lossy(&out.stdout));
    }
    #[allow(unreachable_code)]
    {
        let _ = port;
        None
    }
}

/// Full path of process `pid`'s program (just its name when the path is hidden). Best effort.
#[allow(dead_code)]
pub fn process_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    #[cfg(target_os = "windows")]
    {
        let ps = format!("(Get-Process -Id {pid} -ErrorAction SilentlyContinue).Path");
        let out = cmd("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &ps]).output().ok()?;
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !path.is_empty() {
            return Some(path);
        }
        let out = cmd("tasklist").args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"]).output().ok()?;
        return crate::desktop_os::tasklist_names(&String::from_utf8_lossy(&out.stdout)).into_iter().next();
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(path) = std::fs::read_link(format!("/proc/{pid}/exe")) {
            return Some(path.display().to_string());
        }
    }
    #[cfg(all(unix, not(target_os = "android")))]
    {
        let out = cmd("ps").args(["-o", "comm=", "-p", &pid.to_string()]).output().ok()?;
        let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return (!name.is_empty()).then_some(name);
    }
    #[allow(unreachable_code)]
    {
        None
    }
}

/// Whether `found` (a [`process_path`] result) is the program at `ours`: the same path (case
/// ignored on Windows), not just the same file name, so another app's sing-box is never ours.
pub fn same_program(found: &str, ours: &std::path::Path, windows: bool) -> bool {
    let ours = ours.display().to_string();
    let norm = |s: &str| {
        let s = s.trim().trim_start_matches(r"\\?\");
        if windows { s.replace('/', "\\").to_lowercase() } else { s.to_string() }
    };
    !found.trim().is_empty() && norm(found) == norm(&ours)
}

#[cfg(test)]
mod port_owner_tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn netstat_finds_the_listener_of_a_port() {
        let out = "\r\nActive Connections\r\n\r\n  Proto  Local Address          Foreign Address        State           PID\r\n  TCP    0.0.0.0:135            0.0.0.0:0              LISTENING       1100\r\n  TCP    127.0.0.1:10808        127.0.0.1:52000        ESTABLISHED     4321\r\n  TCP    127.0.0.1:108080       0.0.0.0:0              LISTENING       9\r\n  TCP    127.0.0.1:10808        0.0.0.0:0              LISTENING       7788\r\n";
        assert_eq!(parse_netstat_listener(out, 10808), Some(7788));
        assert_eq!(parse_netstat_listener(out, 135), Some(1100));
        assert_eq!(parse_netstat_listener(out, 10807), None);
        // A localized state word ("ABHÖREN") still counts: the wildcard foreign address decides.
        assert_eq!(parse_netstat_listener("  TCP    [::]:10808    [::]:0    ABHÖREN    55", 10808), Some(55));
    }

    #[test]
    fn lsof_takes_the_first_pid() {
        assert_eq!(parse_lsof_pid("812\n813\n"), Some(812));
        assert_eq!(parse_lsof_pid(""), None);
    }

    #[test]
    fn same_program_needs_the_same_path() {
        let ours = Path::new(r"C:\Program Files\V2Open\binaries\sing-box.exe");
        assert!(same_program(r"c:\program files\v2open\binaries\SING-BOX.exe", ours, true));
        assert!(!same_program(r"C:\Hiddify\sing-box.exe", ours, true));
        assert!(!same_program("sing-box.exe", ours, true));
        assert!(!same_program("", ours, true));
        assert!(same_program("/opt/V2Open/sing-box", Path::new("/opt/V2Open/sing-box"), false));
        assert!(!same_program("/opt/V2Open/Sing-box", Path::new("/opt/V2Open/sing-box"), false));
    }
}
