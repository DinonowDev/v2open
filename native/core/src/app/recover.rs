//! Clean-up after a crash or force quit: a system proxy that points at a dead local port, or a
//! kill-switch block (macOS / Linux blackhole routes, the Windows Firewall rule) that stops all
//! traffic, are left behind when the app dies connected.

use super::*;

/// Written while the kill switch's blackhole routes are installed: the pid that armed them.
pub(super) const KILL_SWITCH_MARKER: &str = "kill-switch.on";

/// Whether something accepts connections on `127.0.0.1:port`.
pub(super) fn local_port_open(port: u64) -> bool {
    if port == 0 || port > u16::MAX as u64 {
        return false;
    }
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port as u16));
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

pub(super) fn pid_alive(pid: i32) -> bool {
    #[cfg(unix)]
    return pid > 0 && unsafe { libc::kill(pid, 0) } == 0;
    #[cfg(not(unix))]
    return pid > 0 && crate::platform::alive(pid as u32);
}

impl Core {
    pub(super) fn support_dir(&self) -> PathBuf {
        self.path.parent().unwrap_or(Path::new(".")).to_path_buf()
    }

    /// `recover`: run by the app at launch. Restores the system proxy when it still points at
    /// V2Open's ports but nothing listens there, and removes kill-switch routes whose owner is
    /// gone. Leaves everything alone while a session (this one or the background agent's) runs.
    pub(super) fn recover_after_crash(&mut self) -> Value {
        let mut proxy = false;
        let mut kill_switch = false;
        if !self.runtime.connected {
            let dir = self.support_dir();
            // The ports the proxy was set to: another program may listen on the configured ones.
            let used = fs::read_to_string(dir.join(ports::PROXY_PORTS)).ok().and_then(|t| serde_json::from_str::<Vec<u64>>(&t).ok());
            let ports = used.unwrap_or_else(|| vec![self.engine_port("socks_port") as u64, self.engine_port("http_port") as u64]);
            if dir.join("proxy-backup.json").exists() && !ports.iter().any(|p| local_port_open(*p)) {
                self.disable_proxy();
                proxy = true;
            }
            let marker = dir.join(KILL_SWITCH_MARKER);
            if let Ok(text) = fs::read_to_string(&marker) {
                let owner = text.trim().parse::<i32>().unwrap_or(0);
                if !pid_alive(owner) {
                    self.runtime.blackhole = true;
                    self.clear_blackhole();
                    let _ = fs::remove_file(&marker);
                    kill_switch = true;
                }
            }
        }
        json!({"proxy": proxy, "kill_switch": kill_switch})
    }
}
