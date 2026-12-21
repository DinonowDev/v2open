//! The engine's local ports (SOCKS, HTTP, Clash API) must be free before sing-box starts, or it
//! dies with a bind error. A stopping engine can still hold them for a moment (the elevated TUN
//! supervisor polls every half second), a crash can leave V2Open's own sing-box behind, and other
//! clients (v2rayN uses 10808 too) can hold them for good.

use super::*;

/// Start of the connect error when a port stays taken: `port already in use: 10808 (v2rayN.exe)`.
pub const PORT_IN_USE: &str = "port already in use";

/// How long a connect waits for a stopping engine to let go of its ports.
const PORT_WAIT: Duration = Duration::from_secs(3);

/// The local TCP ports sing-box will listen on with `settings`, and the address it binds them to.
pub(crate) fn engine_ports(settings: &Value) -> (std::net::IpAddr, Vec<u16>) {
    let lan = settings["lan_sharing"].as_bool().unwrap_or(false);
    let addr = if lan { std::net::Ipv4Addr::UNSPECIFIED } else { std::net::Ipv4Addr::LOCALHOST };
    let port = |key: &str, default: u64| settings[key].as_u64().unwrap_or(default).min(u16::MAX as u64) as u16;
    let mut ports = Vec::new();
    if settings["socks_enabled"].as_bool().unwrap_or(true) {
        ports.push(port("socks_port", 10808));
    }
    if settings["http_enabled"].as_bool().unwrap_or(true) {
        ports.push(port("http_port", 10807));
    }
    ports.push(port("clash_port", 9097));
    ports.retain(|p| *p > 0);
    ports.dedup();
    (addr.into(), ports)
}

/// Whether this process could listen on `addr:port` right now (bind, then let go at once).
pub(crate) fn port_free(addr: std::net::IpAddr, port: u16) -> bool {
    std::net::TcpListener::bind((addr, port)).is_ok()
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

/// The connect error for `port`, held by `owner` (a program path or name) when known.
pub(crate) fn port_in_use_error(port: u16, owner: Option<&str>) -> String {
    let name = owner
        .map(|o| o.rsplit(['/', '\\']).next().unwrap_or(o).trim().to_string())
        .filter(|n| !n.is_empty());
    match name {
        Some(name) => format!("{PORT_IN_USE}: {port} ({name})"),
        None => format!("{PORT_IN_USE}: {port}"),
    }
}

impl Core {
    /// Makes sure sing-box can bind its ports: waits for a stopping engine, stops a leftover
    /// V2Open sing-box (same binary, not ours any more), and errors with [`PORT_IN_USE`] naming
    /// the program when another app keeps a port.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub(super) fn free_engine_ports(&self) -> Result<(), String> {
        let (addr, ports) = engine_ports(&self.settings);
        let busy = wait_ports(addr, &ports, PORT_WAIT, port_free);
        let Some(&port) = busy.first() else { return Ok(()) };
        let owner = crate::platform::port_owner(port);
        let path = owner.and_then(crate::platform::process_path);
        if let (Some(pid), Some(found)) = (owner, path.as_deref()) {
            if pid != std::process::id() && crate::platform::same_program(found, &self.singbox, cfg!(windows)) {
                crate::platform::kill_pid(pid);
                if wait_ports(addr, &ports, PORT_WAIT, port_free).is_empty() {
                    return Ok(());
                }
            }
        }
        Err(port_in_use_error(port, path.as_deref()))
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
        assert_eq!(ports, vec![10808, 10807, 9097]);
        let (addr, ports) = engine_ports(&json!({"socks_enabled": false, "http_port": 8080, "clash_port": 9999, "lan_sharing": true}));
        assert_eq!(addr, std::net::IpAddr::from([0, 0, 0, 0]));
        assert_eq!(ports, vec![8080, 9999]);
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
}
