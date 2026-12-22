//! Latency and throughput measurement of profiles (TCP connect, ICMP, through-proxy benchmark).

use super::*;

#[derive(Clone, Debug)]
pub(crate) struct PingTarget {
    pub(super) id: String,
    pub(super) host: String,
    pub(super) port: u16,
    /// UDP OpenVPN profile data: probed with an OpenVPN handshake instead of TCP connect.
    pub(super) openvpn: Option<Value>,
}

impl PingTarget {
    /// Latency in ms; 0 when unreachable or the profile has no host.
    pub(super) fn probe(&self, prefer_ipv6: bool) -> i64 {
        if self.host.is_empty() {
            return 0;
        }
        if let Some(profile) = &self.openvpn {
            // A real handshake reply proves the OpenVPN service answers; ICMP is the fallback.
            // Servers may drop a burst of new handshakes (rate limits), so silence still gets an ICMP try.
            if let Some(Some(ms)) = crate::openvpn::udp_probe_ms(profile, Duration::from_millis(2500), physical_bind_index()) {
                return ms as i64;
            }
            let ms = icmp_ping_ms(&self.host);
            return if ms > 0 { ms } else { 0 };
        }
        tcp_connect_ms(&self.host, self.port, Duration::from_secs(3), prefer_ipv6).map(|ms| ms as i64).unwrap_or(0)
    }
}

pub(super) fn tcp_connect_us(host: &str, port: u16, timeout: Duration, prefer_ipv6: bool) -> Option<u64> {
    let mut addrs: Vec<SocketAddr> = (host, port).to_socket_addrs().ok()?.collect();
    if addrs.is_empty() {
        return None;
    }
    addrs.sort_by_key(|addr| {
        let v6 = addr.is_ipv6();
        if prefer_ipv6 { !v6 } else { v6 }
    });
    let bind_index = physical_bind_index();
    for addr in addrs {
        if addr.ip().is_unspecified() {
            continue;
        }
        let started = Instant::now();
        if tcp_connect_addr(addr, timeout, bind_index).is_ok() {
            return Some(started.elapsed().as_micros() as u64);
        }
    }
    None
}

pub(super) fn tcp_connect_ms(host: &str, port: u16, timeout: Duration, prefer_ipv6: bool) -> Option<u64> {
    tcp_connect_us(host, port, timeout, prefer_ipv6).map(|us| ((us + 999) / 1000).max(1))
}

/// The physical interface probes are pinned to (pings, clean-IP scan, fragment finder, OpenVPN
/// handshake probes), so they are not measured through our own tunnel. macOS / Linux: the default
/// route's NIC; Windows: the lowest-metric non-tunnel adapter with a default route.
pub(super) fn physical_bind_index() -> Option<u32> {
    crate::platform::physical_index()
}

/// See [`crate::platform::bind_socket_iface`].
pub(super) fn bind_socket_iface(socket: &socket2::Socket, ipv4: bool, index: u32) -> std::io::Result<()> {
    crate::platform::bind_socket_iface(socket, ipv4, index)
}

pub(super) fn icmp_checksum(buf: &[u8]) -> u16 {
    let mut sum = 0u32;
    let mut chunks = buf.chunks_exact(2);
    for chunk in chunks.by_ref() {
        sum += u16::from_be_bytes([chunk[0], chunk[1]]) as u32;
    }
    if let Some(&b) = chunks.remainder().first() {
        sum += (b as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !sum as u16
}

/// macOS hands IPv4 ICMP datagram sockets the reply with its IP header in front; skip it.
pub(super) fn icmp_payload_offset(bytes: &[u8], ipv4: bool) -> usize {
    match bytes.first() {
        Some(b) if ipv4 && b >> 4 == 4 => ((b & 0x0f) as usize * 4).max(20),
        _ => 0,
    }
}

pub(super) fn icmp_echo(addr: SocketAddr, echo_type: u8, reply_type: u8, timeout: Duration) -> Option<u64> {
    use socket2::{Domain, Protocol, SockAddr, Socket, Type};
    let (domain, proto) = if addr.is_ipv4() {
        (Domain::IPV4, Protocol::ICMPV4)
    } else {
        (Domain::IPV6, Protocol::ICMPV6)
    };
    let socket = Socket::new(domain, Type::DGRAM, Some(proto)).ok()?;
    #[cfg(target_os = "android")]
    if !addr.ip().is_loopback() && !leave_android_vpn(&socket) {
        return None;
    }
    if !addr.ip().is_loopback() {
        match physical_bind_index() {
            // Leave the VPN tunnel: inside it the TUN stack answers ICMP locally (fake ~1 ms).
            Some(idx) => bind_socket_iface(&socket, addr.is_ipv4(), idx).ok()?,
            None if tunnel_active() => return None,
            None => {}
        }
    }
    socket.set_read_timeout(Some(timeout)).ok()?;
    let mut packet = [0u8; 16];
    packet[0] = echo_type;
    packet[4] = 0x76;
    packet[5] = 0x32;
    packet[6] = 0x00;
    packet[7] = 0x01;
    if addr.is_ipv4() {
        let sum = icmp_checksum(&packet);
        packet[2] = (sum >> 8) as u8;
        packet[3] = (sum & 0xff) as u8;
    }
    let started = Instant::now();
    socket.send_to(&packet, &SockAddr::from(addr)).ok()?;
    let mut buf = [std::mem::MaybeUninit::<u8>::uninit(); 64];
    let (n, _) = socket.recv_from(&mut buf).ok()?;
    let bytes: Vec<u8> = buf[..n].iter().map(|b| unsafe { b.assume_init() }).collect();
    if icmp_is_reply(&bytes, addr.is_ipv4(), reply_type) {
        return Some(started.elapsed().as_millis().max(1) as u64);
    }
    None
}

/// Only an echo reply counts; our own looped-back echo request is not an answer.
pub(super) fn icmp_is_reply(bytes: &[u8], ipv4: bool, reply_type: u8) -> bool {
    let start = icmp_payload_offset(bytes, ipv4);
    bytes.len() >= start + 8 && bytes[start] == reply_type
}

pub(super) fn icmp_echo_v4(ip: std::net::Ipv4Addr, timeout: Duration) -> Option<u64> {
    // Windows has no unprivileged ICMP sockets: IcmpSendEcho2Ex from the physical NIC's address.
    #[cfg(target_os = "windows")]
    {
        let source = if ip.is_loopback() { None } else { crate::desktop_os::physical().and_then(|p| p.ipv4) };
        if source.is_none() && !ip.is_loopback() && tunnel_active() {
            return None;
        }
        return crate::desktop_os::win::icmp_echo_v4(source, ip, timeout.as_millis().min(u32::MAX as u128) as u32);
    }
    #[allow(unreachable_code)]
    icmp_echo(SocketAddr::from((ip, 0)), 8, 0, timeout)
}

pub(super) fn icmp_echo_v6(ip: std::net::Ipv6Addr, timeout: Duration) -> Option<u64> {
    icmp_echo(SocketAddr::from((ip, 0)), 128, 129, timeout)
}

pub(super) fn icmp_ping_ms(host: &str) -> i64 {
    let host = host.trim();
    if host.is_empty() {
        return -1;
    }
    if let Ok(addrs) = (host, 0u16).to_socket_addrs() {
        for addr in addrs {
            let ms = match addr.ip() {
                std::net::IpAddr::V4(ip) => icmp_echo_v4(ip, Duration::from_millis(1500)),
                std::net::IpAddr::V6(ip) => icmp_echo_v6(ip, Duration::from_millis(1500)),
            };
            if let Some(ms) = ms {
                return ms as i64;
            }
        }
    }
    // Fallback when ICMP sockets are refused. Android's toybox ping takes the wait as `-W` (`-t` is TTL there).
    let output = if cfg!(target_os = "android") {
        // The system `ping` can't be kept out of the VPN, where the tun stack answers locally.
        #[cfg(target_os = "android")]
        if crate::android::protect(-1) != crate::android::Protect::NoVpn {
            return -1;
        }
        Command::new("/system/bin/ping").args(["-c", "1", "-W", "2", host]).output()
    } else if cfg!(target_os = "windows") {
        // `icmp_echo_v4` already used the system ICMP API; `ping.exe` output is localized.
        return -1;
    } else {
        if tunnel_active() && physical_bind_index().is_none() {
            return -1;
        }
        let (bin, mut args): (&str, Vec<String>) = if cfg!(target_os = "linux") {
            ("ping", vec!["-c".into(), "1".into(), "-W".into(), "2".into()])
        } else {
            ("/sbin/ping", vec!["-c".into(), "1".into(), "-t".into(), "2".into()])
        };
        if tunnel_active() {
            if let Some(iface) = crate::platform::physical_iface() {
                // Linux `ping -I eth0`, macOS `ping -b en0`.
                args.push(if cfg!(target_os = "linux") { "-I" } else { "-b" }.into());
                args.push(iface);
            }
        }
        if host.starts_with('-') {
            return -1;
        }
        args.push(host.to_string());
        crate::platform::cmd(bin).args(&args).output()
    };
    let Ok(output) = output else { return -1 };
    let text = String::from_utf8_lossy(&output.stdout);
    for token in text.split_whitespace() {
        if let Some(rest) = token.strip_prefix("time=") {
            let num = rest.trim_end_matches("ms").trim();
            if let Ok(ms) = num.parse::<f64>() {
                return ms.round().max(1.0) as i64;
            }
        }
    }
    -1
}

/// True while the default route goes through a VPN tunnel interface.
pub(super) fn tunnel_active() -> bool {
    crate::platform::default_route_is_tunnel()
}

pub(super) fn ping_race(targets: &[(String, String, u16)], prefer_ipv6: bool) -> Vec<(String, i64)> {
    thread::scope(|scope| {
        let handles: Vec<_> = targets
            .iter()
            .map(|(id, host, port)| {
                let id = id.clone();
                let host = host.clone();
                let port = *port;
                scope.spawn(move || {
                    let tcp = tcp_connect_ms(&host, port, Duration::from_secs(2), prefer_ipv6)
                        .map(|v| v as i64)
                        .unwrap_or(-1);
                    let icmp = icmp_ping_ms(&host);
                    let ms = [tcp, icmp].into_iter().filter(|v| *v > 0).min().unwrap_or(-1);
                    (id, ms)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or_default()).collect()
    })
}

pub(super) fn tcp_connect_addr(addr: SocketAddr, timeout: Duration, bind_index: Option<u32>) -> std::io::Result<TcpStream> {
    use socket2::{Domain, Protocol, Socket, Type};
    let domain = if addr.is_ipv4() { Domain::IPV4 } else { Domain::IPV6 };
    let socket = Socket::new(domain, Type::STREAM, Some(Protocol::TCP))?;
    let loopback = addr.ip().is_loopback();
    #[cfg(target_os = "android")]
    if !loopback && !leave_android_vpn(&socket) {
        return Err(std::io::Error::new(std::io::ErrorKind::Other, "refusing tun-local ping"));
    }
    if let (Some(idx), false) = (bind_index, loopback) {
        bind_socket_iface(&socket, addr.is_ipv4(), idx)?;
    } else if bind_index.is_none() && !loopback && tunnel_active() {
        return Err(std::io::Error::new(std::io::ErrorKind::Other, "refusing tun-local ping"));
    }
    socket.connect_timeout(&addr.into(), timeout)?;
    Ok(socket.into())
}

/// Android: whether `socket` may measure: it was taken out of the app's own VPN, or no VPN runs.
#[cfg(target_os = "android")]
fn leave_android_vpn(socket: &socket2::Socket) -> bool {
    use std::os::unix::io::AsRawFd;
    crate::android::protect(socket.as_raw_fd()) != crate::android::Protect::Failed
}

#[cfg(test)]
mod ping_measure_tests {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;
    use std::thread;

    /// Accepts one connection and keeps it open until the client closes it. A server that drops
    /// the connection right after `accept` races the client: if its FIN lands before the
    /// client's `poll`, socket2's `connect_timeout` reports "no error set after POLLHUP" and a
    /// completed handshake reads as a failed ping (seen under parallel load and on CI runners).
    fn hold_one(listener: TcpListener) {
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.read(&mut [0u8; 1]);
            }
        });
    }

    #[test]
    fn icmp_reply_skips_macos_ip_header() {
        let mut reply = vec![0x45u8; 20];
        reply.extend_from_slice(&[0, 0, 0, 0, 0x76, 0x32, 0, 1]);
        assert_eq!(icmp_payload_offset(&reply, true), 20);
        assert_eq!(reply[icmp_payload_offset(&reply, true)], 0, "echo reply type");
        assert_eq!(icmp_payload_offset(&[0, 0, 0, 0, 0, 0, 0, 0], true), 0, "no header");
        assert_eq!(icmp_payload_offset(&[129, 0, 0, 0], false), 0, "IPv6 has no header");
        let opts = [0x46u8; 24];
        assert_eq!(icmp_payload_offset(&opts, true), 24);
    }

    #[test]
    fn icmp_own_echo_request_is_not_a_reply() {
        let mut request = vec![0x45u8; 20];
        request.extend_from_slice(&[8, 0, 0, 0, 0x76, 0x32, 0, 1]);
        assert!(!icmp_is_reply(&request, true, 0), "looped-back v4 request gave a fake 1 ms");
        let mut reply = vec![0x45u8; 20];
        reply.extend_from_slice(&[0, 0, 0, 0, 0x76, 0x32, 0, 1]);
        assert!(icmp_is_reply(&reply, true, 0));
        assert!(!icmp_is_reply(&[128, 0, 0, 0, 0x76, 0x32, 0, 1], false, 129));
        assert!(icmp_is_reply(&[129, 0, 0, 0, 0x76, 0x32, 0, 1], false, 129));
        assert!(!icmp_is_reply(&[0, 0, 0], false, 0), "short packet");
    }

    #[test]
    fn openvpn_udp_target_uses_handshake_probe() {
        let server = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        thread::spawn(move || {
            let mut buf = [0u8; 512];
            if let Ok((_, from)) = server.recv_from(&mut buf) {
                let _ = server.send_to(&[8 << 3, 1, 2, 3, 4, 5, 6, 7, 8, 0, 0], from);
            }
        });
        let profile = crate::openvpn::parse_conf(&format!("client\nremote 127.0.0.1 {port} udp\n<ca>\nX\n</ca>\n"), "x").unwrap();
        let target = PingTarget { id: "o".into(), host: "127.0.0.1".into(), port, openvpn: Some(profile) };
        assert!(target.probe(false) > 0);
    }

    #[test]
    fn loopback_tcp_ping_measures_handshake_only() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        hold_one(listener);
        let ms = tcp_connect_ms("127.0.0.1", port, Duration::from_secs(2), false).expect("loopback ping");
        assert!(ms >= 1);
        assert!(ms < 100, "loopback handshake was {ms} ms");
    }

    #[test]
    fn dns_time_is_not_counted_as_ping() {
        let started = Instant::now();
        let _ = ("localhost", 1u16).to_socket_addrs();
        let dns_ms = started.elapsed().as_millis();
        // Listen on every address "localhost" resolves to (127.0.0.1 and/or ::1, which differs
        // between machines and CI runners), all on one port, so whichever one the ping tries answers.
        let addrs: Vec<SocketAddr> = match ("localhost", 0u16).to_socket_addrs() {
            Ok(a) => a.filter(|a| a.ip().is_loopback()).collect(),
            Err(_) => return,
        };
        let Some(first) = addrs.first() else { return };
        let listener = TcpListener::bind(first).unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut listeners = vec![listener];
        for addr in addrs.iter().skip(1) {
            if let Ok(l) = TcpListener::bind(SocketAddr::new(addr.ip(), port)) {
                listeners.push(l);
            }
        }
        for listener in listeners {
            hold_one(listener);
        }
        let ms = tcp_connect_ms("localhost", port, Duration::from_secs(2), false)
            .unwrap_or_else(|| panic!("localhost ping failed (localhost resolves to {addrs:?})"));
        assert!(ms >= 1);
        if dns_ms > 20 {
            assert!(u128::from(ms) < dns_ms, "ping {ms} included dns {dns_ms}");
        }
        assert!(ms < 100, "localhost handshake was {ms} ms");
    }

    #[test]
    fn remote_tcp_ping_is_not_loopback_fast() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        hold_one(listener);
        let timeout = Duration::from_secs(3);
        let Some(loop_us) = tcp_connect_us("127.0.0.1", port, timeout, false) else {
            return;
        };
        let Some(remote_us) = tcp_connect_us("8.8.8.8", 443, timeout, false) else {
            return;
        };
        // When ping is accidentally measured through TUN, 8.8.8.8 completes in loopback time.
        let margin = 100u64;
        assert!(
            remote_us > loop_us.saturating_add(margin),
            "remote {remote_us}µs vs loopback {loop_us}µs — still on a local/tun path"
        );
    }
}

impl Core {
    pub(super) fn ping_one(&self, id: &str) -> i64 {
        let prefer_ipv6 = self.settings["prefer_ipv6"].as_bool().unwrap_or(false);
        self.ping_target(id).map(|t| t.probe(prefer_ipv6)).unwrap_or(-1)
    }

    /// The host/port to probe for a profile (no I/O), so pings can run without the core lock.
    pub(super) fn ping_target(&self, id: &str) -> Option<PingTarget> {
        let profile = self.find_profile(id)?;
        let data = node_data(&profile);
        let host = data["address"].as_str().unwrap_or("").to_string();
        let port = port_num(&data["port"]);
        // OpenVPN over UDP has no TCP port to connect to; it is probed with the client's first handshake packet.
        let openvpn = (data["protocol"].as_str() == Some("openvpn") && data["network"].as_str() != Some("tcp")).then(|| data.clone());
        Some(PingTarget { id: id.to_string(), host, port: if port == 0 { 443 } else { port }, openvpn })
    }

    pub(super) fn ping_via_local_proxy(&self) -> i64 {
        let http = self.settings["http_port"].as_u64().unwrap_or(10807);
        let url = self.settings["speed_endpoint"].as_str().unwrap_or("https://www.gstatic.com/generate_204");
        let Ok(proxy) = ureq::Proxy::new(&format!("http://127.0.0.1:{http}")) else {
            return -1;
        };
        let agent = ureq::AgentBuilder::new()
            .proxy(proxy)
            .timeout(Duration::from_secs(self.settings["speed_timeout"].as_u64().unwrap_or(8)))
            .build();
        let started = Instant::now();
        if agent.get(url).call().is_ok() {
            started.elapsed().as_millis().max(1) as i64
        } else {
            -1
        }
    }

    pub(super) fn set_ping(&mut self, id: &str, ms: i64) {
        self.set_metrics(id, ms, None, None);
    }

    pub(super) fn set_metrics(&mut self, id: &str, ping: i64, download_bps: Option<i64>, upload_bps: Option<i64>) {
        self.quality_ping(id, ping);
        for group in &mut self.groups {
            if let Some(arr) = group["profiles"].as_array_mut() {
                for profile in arr {
                    if profile["id"].as_str() == Some(id) {
                        profile["ping"] = json!(ping);
                        if let Some(d) = download_bps {
                            profile["download_bps"] = json!(d);
                        }
                        if let Some(u) = upload_bps {
                            profile["upload_bps"] = json!(u);
                        }
                    }
                }
            }
        }
        self.save_soon();
    }

    pub(super) fn measure_profile(&mut self, id: &str, bench: bool) -> Result<(), String> {
        let openvpn = self.find_profile(id).map(|p| p["protocol"].as_str() == Some("openvpn")).unwrap_or(false);
        if bench && !openvpn {
            match self.benchmark_profile(id) {
                Ok((ms, down, up)) => self.set_metrics(id, ms, Some(down as i64), Some(up as i64)),
                Err(_) => {
                    let ms = self.ping_one(id);
                    self.set_ping(id, ms);
                }
            }
        } else {
            let ms = self.ping_one(id);
            self.set_ping(id, ms);
        }
        Ok(())
    }

    pub(super) fn benchmark_profile(&mut self, id: &str) -> Result<(i64, u64, u64), String> {
        let was_connected = self.runtime.connected;
        let was_id = self.settings["selected_id"].as_str().unwrap_or("").to_string();
        let was_smart = self.runtime.smart;
        let result = (|| {
            let cfg = self.prepare_files(id, false, "proxy", false, "", false)?;
            self.start_user(&cfg)?;
            thread::sleep(Duration::from_millis(700));
            let ms = {
                let proxy_ms = self.ping_via_local_proxy();
                if proxy_ms > 0 {
                    proxy_ms
                } else {
                    self.ping_one(id)
                }
            };
            let duration = self.settings["throughput_duration"].as_u64().unwrap_or(10).max(3);
            let (down, up) = self.measure_proxy_throughput(duration);
            Ok((ms, down, up))
        })();
        let _ = self.disconnect();
        if was_connected && !was_id.is_empty() {
            let _ = self.connect(&was_id, was_smart, "");
        }
        result
    }

    pub(super) fn measure_proxy_throughput(&self, duration_secs: u64) -> (u64, u64) {
        let urls = [
            "https://www.youtube.com/generate_204",
            "https://www.instagram.com/",
            "https://telegram.org/",
        ];
        let http = self.settings["http_port"].as_u64().unwrap_or(10807);
        let Ok(proxy) = ureq::Proxy::new(&format!("http://127.0.0.1:{http}")) else {
            return (0, 0);
        };
        let agent = ureq::AgentBuilder::new()
            .proxy(proxy)
            .timeout(Duration::from_secs(20))
            .build();
        let end = Instant::now() + Duration::from_secs(duration_secs);
        let mut down_bytes = 0u64;
        let mut up_bytes = 0u64;
        let mut index = 0usize;
        while Instant::now() < end {
            let url = urls[index % urls.len()];
            index += 1;
            if let Ok(response) = agent.get(url).call() {
                let mut reader = response.into_reader();
                let mut buf = [0u8; 16384];
                while Instant::now() < end {
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => down_bytes += n as u64,
                        Err(_) => break,
                    }
                }
            }
            if Instant::now() >= end {
                break;
            }
            let payload = vec![0u8; 128 * 1024];
            let began = Instant::now();
            if agent.post(url).send_bytes(&payload).is_ok() {
                up_bytes += payload.len() as u64;
                let _ = began.elapsed();
            }
        }
        let secs = duration_secs.max(1) as f64;
        (((down_bytes as f64) / secs) as u64, ((up_bytes as f64) / secs) as u64)
    }

    /// Configs `pick_best` chooses from (subscription placeholders left out).
    pub(super) fn pick_best_ids(&self) -> Vec<String> {
        self.groups
            .iter()
            .flat_map(|g| g["profiles"].as_array().cloned().unwrap_or_default())
            .filter_map(|p| if p["protocol"].as_str() == Some("subscription") { None } else { p["id"].as_str().map(|s| s.to_string()) })
            .collect()
    }

    pub(super) fn pick_best_profile(&mut self, measure: bool) -> Result<String, String> {
        let ids: Vec<String> = self
            .groups
            .iter()
            .flat_map(|g| g["profiles"].as_array().cloned().unwrap_or_default())
            .filter_map(|p| {
                if p["protocol"].as_str() == Some("subscription") {
                    None
                } else {
                    p["id"].as_str().map(|s| s.to_string())
                }
            })
            .collect();
        if ids.is_empty() {
            return Err("no profile".into());
        }
        if measure {
            let prefer_ipv6 = self.settings["prefer_ipv6"].as_bool().unwrap_or(false);
            let targets: Vec<(String, String, u16)> = ids
                .iter()
                .filter_map(|id| {
                    let profile = self.find_profile(id)?;
                    let data = node_data(&profile);
                    let host = data["address"].as_str().unwrap_or("").trim().to_string();
                    if host.is_empty() {
                        return None;
                    }
                    let port = data["port"].as_u64().unwrap_or(443).clamp(1, 65535) as u16;
                    Some((id.clone(), host, port))
                })
                .collect();
            for (id, ms) in ping_race(&targets, prefer_ipv6) {
                self.set_ping(&id, ms);
            }
        }
        let mut items: Vec<Value> = self
            .groups
            .iter()
            .flat_map(|g| g["profiles"].as_array().cloned().unwrap_or_default())
            .collect();
        items.sort_by(|a, b| {
            let ping = Self::cmp_asc_metric(self.ranked_ping(a), self.ranked_ping(b));
            if ping != std::cmp::Ordering::Equal {
                return ping;
            }
            Self::cmp_desc_metric(a["download_bps"].as_i64().unwrap_or(-1), b["download_bps"].as_i64().unwrap_or(-1))
        });
        items
            .iter()
            .find(|p| p["ping"].as_i64().unwrap_or(-1) > 0)
            .or_else(|| items.first())
            .and_then(|p| p["id"].as_str())
            .map(String::from)
            .ok_or_else(|| "no profile".into())
    }

    pub(super) fn cmp_asc_metric(a: i64, b: i64) -> std::cmp::Ordering {
        let av = if a > 0 { a } else { i64::MAX };
        let bv = if b > 0 { b } else { i64::MAX };
        av.cmp(&bv)
    }

    pub(super) fn cmp_desc_metric(a: i64, b: i64) -> std::cmp::Ordering {
        let av = if a > 0 { a } else { i64::MIN };
        let bv = if b > 0 { b } else { i64::MIN };
        bv.cmp(&av)
    }
}
