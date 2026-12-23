//! The engine's local ports (SOCKS, HTTP, Clash API) must be free before sing-box starts, or it
//! dies with a bind error. A stopping engine can still hold them for a moment (the elevated TUN
//! supervisor polls every half second) and a crash can leave V2Open's own sing-box behind: those
//! are waited for or stopped. Another program (v2rayN's xray uses 10808 too) keeps its port, and
//! this connection moves to the next free one ([`MovedPort`]); the saved settings do not change.

use super::*;

/// Start of the connect error when no port is left: `port already in use: 10808 (v2rayN.exe)`.
pub const PORT_IN_USE: &str = "port already in use";

/// How long a connect waits for a stopping engine to let go of its ports.
const PORT_WAIT: Duration = Duration::from_secs(3);

/// How many ports after the wanted one are tried before asking the OS for any free one.
const PORT_TRIES: u16 = 100;

/// The ports the system proxy was pointed at, next to `proxy-backup.json` (see `recover.rs`).
pub(super) const PROXY_PORTS: &str = "proxy-ports.json";

/// A listener that runs on another port than its setting says, because `program` holds that one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MovedPort {
    pub key: &'static str,
    pub from: u16,
    pub to: u16,
    pub program: String,
}

/// Whose process holds a port.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Holder {
    /// V2Open's own sing-box binary: stopping, or left behind by a crash.
    Ours,
    /// Not known, or a sing-box whose path is hidden (an elevated one on Windows).
    Unknown,
    /// Another program: waiting for it is pointless.
    Other,
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path).trim()
}

fn holder(path: Option<&str>, singbox: &Path, windows: bool) -> Holder {
    let Some(path) = path.filter(|p| !file_name(p).is_empty()) else { return Holder::Unknown };
    if crate::platform::same_program(path, singbox, windows) {
        return Holder::Ours;
    }
    let ours = singbox.display().to_string();
    if file_name(path).eq_ignore_ascii_case(file_name(&ours)) {
        return Holder::Unknown;
    }
    Holder::Other
}

/// The configured port of `socks_port`, `http_port` or `clash_port`.
fn configured_port(settings: &Value, key: &str) -> u16 {
    let default = match key {
        "socks_port" => 10808,
        "http_port" => 10807,
        _ => 9097,
    };
    settings[key].as_u64().unwrap_or(default).min(u16::MAX as u64) as u16
}

/// The local TCP ports sing-box will listen on with `settings`, and the address it binds them to.
pub(crate) fn engine_ports(settings: &Value) -> (std::net::IpAddr, Vec<(&'static str, u16)>) {
    let lan = settings["lan_sharing"].as_bool().unwrap_or(false);
    let addr = if lan { std::net::Ipv4Addr::UNSPECIFIED } else { std::net::Ipv4Addr::LOCALHOST };
    let mut ports = Vec::new();
    if settings["socks_enabled"].as_bool().unwrap_or(true) {
        ports.push(("socks_port", configured_port(settings, "socks_port")));
    }
    if settings["http_enabled"].as_bool().unwrap_or(true) {
        ports.push(("http_port", configured_port(settings, "http_port")));
    }
    ports.push(("clash_port", configured_port(settings, "clash_port")));
    ports.retain(|(_, p)| *p > 0);
    (addr.into(), ports)
}

/// Whether this process could listen on `addr:port` right now (bind, then let go at once). For
/// all interfaces, loopback is checked too: Windows and macOS let `0.0.0.0` share a port that
/// another program holds on `127.0.0.1`, and local apps would then reach that program.
pub(crate) fn port_free(addr: std::net::IpAddr, port: u16) -> bool {
    let free = |addr: std::net::IpAddr| std::net::TcpListener::bind((addr, port)).is_ok();
    free(addr) && (!addr.is_unspecified() || free(std::net::Ipv4Addr::LOCALHOST.into()))
}

/// The ports of `ports` that are taken, after waiting up to `wait` for them to free up.
pub(crate) fn wait_ports(addr: std::net::IpAddr, ports: &[u16], wait: Duration, free: impl Fn(std::net::IpAddr, u16) -> bool) -> Vec<u16> {
    let deadline = Instant::now() + wait;
    loop {
        let busy: Vec<u16> = ports.iter().copied().filter(|p| !free(addr, *p)).collect();
        if busy.is_empty() || Instant::now() >= deadline {
            return busy;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// A port V2Open's helpers use: the xray fronts (`XRAY_PORT_BASE`, `XRAY_PORT_ALT`) and the
/// Mac's xray TUN inbound.
fn reserved(port: u16) -> bool {
    port == 10809 && cfg!(target_os = "macos") || (XRAY_PORT_BASE..XRAY_PORT_BASE + 200).contains(&port)
}

/// The first free port after `from` that is not in `avoid`; any free one when they are all taken.
fn next_port(addr: std::net::IpAddr, from: u16, avoid: &[u16], free: impl Fn(std::net::IpAddr, u16) -> bool) -> Option<u16> {
    let usable = |p: &u16| !avoid.contains(p) && !reserved(*p) && free(addr, *p);
    (from.saturating_add(1)..=from.saturating_add(PORT_TRIES)).find(|p| *p > from && usable(p)).or_else(|| {
        (0..8).find_map(|_| {
            let listener = std::net::TcpListener::bind((addr, 0)).ok()?;
            let port = listener.local_addr().ok()?.port();
            drop(listener);
            Some(port).filter(|p| usable(p))
        })
    })
}

/// The connect error for `port`, held by `owner` (a program path or name) when known.
pub(crate) fn port_in_use_error(port: u16, owner: Option<&str>) -> String {
    match owner.map(file_name).filter(|n| !n.is_empty()) {
        Some(name) => format!("{PORT_IN_USE}: {port} ({name})"),
        None => format!("{PORT_IN_USE}: {port}"),
    }
}

impl Core {
    /// The port the engine really uses for `key` (`socks_port`, `http_port`, `clash_port`): the
    /// setting, unless this connection had to move.
    pub(super) fn engine_port(&self, key: &str) -> u16 {
        self.moved_ports.iter().find(|m| m.key == key).map_or_else(|| configured_port(&self.settings, key), |m| m.to)
    }

    /// `runtime.moved_ports`: `[{key, from, to, program}]` while connected, else empty.
    pub(super) fn moved_ports_json(&self) -> Value {
        if !self.runtime.connected {
            return json!([]);
        }
        self.moved_ports.iter().map(|m| json!({"key": m.key, "from": m.from, "to": m.to, "program": m.program})).collect()
    }

    /// Makes sure sing-box can bind its ports: waits for a stopping engine, stops a leftover
    /// V2Open sing-box (same binary, not ours any more) and moves a port that another program
    /// keeps to a free one. Rewrites `cfg` when a port moved. Errors with [`PORT_IN_USE`] only
    /// when no free port is left.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub(super) fn free_engine_ports(&mut self, cfg: &Path) -> Result<(), String> {
        let (addr, ports) = engine_ports(&self.settings);
        let owner_of = |port: u16| {
            let pid = crate::platform::port_owner(port);
            (pid, pid.and_then(crate::platform::process_path))
        };
        // Only a port that may belong to our own engine is worth waiting for.
        let mut others = Vec::new();
        let mut waiting = Vec::new();
        for (_, port) in ports.iter().filter(|(_, p)| !port_free(addr, *p)) {
            let (_, path) = owner_of(*port);
            match holder(path.as_deref(), &self.singbox, cfg!(windows)) {
                Holder::Other => others.push((*port, path)),
                _ => waiting.push(*port),
            }
        }
        if !waiting.is_empty() {
            let mut busy = wait_ports(addr, &waiting, PORT_WAIT, port_free);
            let mut stopped = false;
            for port in &busy {
                let (pid, path) = owner_of(*port);
                if let Some(pid) = pid.filter(|p| *p != std::process::id()) {
                    if holder(path.as_deref(), &self.singbox, cfg!(windows)) == Holder::Ours {
                        crate::platform::kill_pid(pid);
                        stopped = true;
                    }
                }
            }
            if stopped {
                busy = wait_ports(addr, &busy, PORT_WAIT, port_free);
            }
            others.extend(busy.into_iter().map(|port| (port, owner_of(port).1)));
        }
        self.move_ports(cfg, addr, &ports, &others)
    }

    /// `prepare` (Mac Packet Tunnel): moves only ports that another program surely holds. The
    /// extension's own sing-box may still run here, so nothing is waited for or stopped.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub(super) fn avoid_foreign_ports(&mut self, cfg: &Path) -> Result<(), String> {
        let (addr, ports) = engine_ports(&self.settings);
        let others: Vec<_> = ports
            .iter()
            .filter(|(_, p)| !port_free(addr, *p))
            .map(|(_, p)| (*p, crate::platform::port_owner(*p).and_then(crate::platform::process_path)))
            .filter(|(_, path)| holder(path.as_deref(), &self.singbox, cfg!(windows)) == Holder::Other)
            .collect();
        self.move_ports(cfg, addr, &ports, &others)
    }

    fn move_ports(&mut self, cfg: &Path, addr: std::net::IpAddr, ports: &[(&'static str, u16)], taken: &[(u16, Option<String>)]) -> Result<(), String> {
        self.moved_ports.clear();
        if taken.is_empty() {
            return Ok(());
        }
        let mut avoid: Vec<u16> = ports.iter().map(|(_, p)| *p).collect();
        let mut moved = Vec::new();
        for (key, from) in ports {
            let Some((_, path)) = taken.iter().find(|(p, _)| p == from) else { continue };
            let to = next_port(addr, *from, &avoid, port_free).ok_or_else(|| port_in_use_error(*from, path.as_deref()))?;
            avoid.push(to);
            moved.push(MovedPort { key, from: *from, to, program: path.as_deref().map(file_name).unwrap_or("").to_string() });
        }
        self.moved_ports = moved;
        let last = self.last_build.clone().ok_or("no config was built")?;
        let config = self.build_singbox(&last)?;
        fs::write(cfg, serde_json::to_string_pretty(&config).unwrap_or_else(|_| "{}".into())).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn engine_ports_follow_the_listener_settings() {
        let (addr, ports) = engine_ports(&json!({}));
        assert_eq!(addr, std::net::IpAddr::from([127, 0, 0, 1]));
        assert_eq!(ports, vec![("socks_port", 10808), ("http_port", 10807), ("clash_port", 9097)]);
        let (addr, ports) = engine_ports(&json!({"socks_enabled": false, "http_port": 8080, "clash_port": 9999, "lan_sharing": true}));
        assert_eq!(addr, std::net::IpAddr::from([0, 0, 0, 0]));
        assert_eq!(ports, vec![("http_port", 8080), ("clash_port", 9999)]);
    }

    #[test]
    fn wait_ports_waits_for_a_stopping_engine() {
        let calls = Cell::new(0);
        // Taken for the first three checks of 10808, then free (an engine that just stopped).
        let free = |_: std::net::IpAddr, p: u16| {
            if p == 10808 {
                calls.set(calls.get() + 1);
                calls.get() > 3
            } else {
                true
            }
        };
        let busy = wait_ports(std::net::IpAddr::from([127, 0, 0, 1]), &[10808, 10807], Duration::from_secs(5), free);
        assert!(busy.is_empty());
        let busy = wait_ports(std::net::IpAddr::from([127, 0, 0, 1]), &[10808, 10807], Duration::from_millis(250), |_, p| p != 10807);
        assert_eq!(busy, vec![10807]);
    }

    #[test]
    fn port_free_sees_a_real_listener() {
        let held = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = held.local_addr().unwrap().port();
        assert!(!port_free(std::net::IpAddr::from([127, 0, 0, 1]), port));
        // (Not checked after `drop`: a parallel test may take the freed ephemeral port at once.)
        drop(held);
    }

    #[test]
    fn port_in_use_error_names_the_program() {
        assert_eq!(port_in_use_error(10808, Some(r"C:\Apps\v2rayN\v2rayN.exe")), "port already in use: 10808 (v2rayN.exe)");
        assert_eq!(port_in_use_error(10808, Some("/usr/bin/xray")), "port already in use: 10808 (xray)");
        assert_eq!(port_in_use_error(10808, None), "port already in use: 10808");
    }

    #[test]
    fn port_free_for_all_interfaces_checks_loopback_too() {
        let held = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = held.local_addr().unwrap().port();
        assert!(!port_free(std::net::IpAddr::from([0, 0, 0, 0]), port));
    }

    #[test]
    fn holder_tells_our_engine_from_other_programs() {
        let ours = Path::new(r"C:\Apps\V2Open\sing-box.exe");
        assert_eq!(holder(Some(r"c:\apps\v2open\sing-box.exe"), ours, true), Holder::Ours);
        assert_eq!(holder(Some(r"C:\v2rayN\bin\xray\xray.exe"), ours, true), Holder::Other);
        // tasklist gives only the name of an elevated process: it may be our stopping TUN engine.
        assert_eq!(holder(Some("sing-box.exe"), ours, true), Holder::Unknown);
        assert_eq!(holder(Some("xray.exe"), ours, true), Holder::Other);
        assert_eq!(holder(None, ours, true), Holder::Unknown);
        assert_eq!(holder(Some(""), ours, true), Holder::Unknown);
    }

    #[test]
    fn next_port_skips_taken_configured_and_reserved_ports() {
        let addr = std::net::IpAddr::from([127, 0, 0, 1]);
        assert_eq!(next_port(addr, 20000, &[], |_, _| true), Some(20001));
        assert_eq!(next_port(addr, 20000, &[20001], |_, p| p != 20002), Some(20003));
        assert_eq!(next_port(addr, 18200, &[], |_, _| true), Some(18280), "xray fronts keep their ports");
        // Nothing near is free: any port the OS gives.
        let far = next_port(addr, 1000, &[], |_, p| p > 1100).unwrap();
        assert!(far > 1100);
        assert_eq!(next_port(addr, 20000, &[], |_, _| false), None);
        assert!(next_port(addr, u16::MAX, &[], |_, _| true).is_some(), "no overflow at the last port");
    }
}
