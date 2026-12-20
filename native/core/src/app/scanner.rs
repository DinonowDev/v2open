//! Clean IP scanner: finds CDN (Cloudflare by default) edge IPs that answer quickly from this
//! network, for configs that reach their server through the CDN (WebSocket, gRPC, XHTTP behind
//! Cloudflare). Each sampled IP gets two TCP connects on `port` (the faster counts) and, when
//! `trace` is on, a plain HTTP `GET /cdn-cgi/trace` on `trace_port` that proves it is a working
//! edge and names its data centre (`colo`). Probes leave the tunnel like pings do (bound to the
//! physical interface on the Mac, `protect`ed on Android). Runs outside the core lock (`offlock`).
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use super::ping::{physical_bind_index, tcp_connect_addr};
use super::{build_link, node_data, Core};

/// Cloudflare's published IPv4 ranges (https://www.cloudflare.com/ips-v4).
pub(crate) const CLOUDFLARE_V4: &str = "173.245.48.0/20
103.21.244.0/22
103.22.200.0/22
103.31.4.0/22
141.101.64.0/18
108.162.192.0/18
190.93.240.0/20
188.114.96.0/20
197.234.240.0/22
198.41.128.0/17
162.158.0.0/15
104.16.0.0/13
104.24.0.0/14
172.64.0.0/13
131.0.72.0/22";

pub(crate) const ERR_BAD_RANGES: &str = "no valid IPv4 range to scan";
pub(crate) const ERR_BAD_IP: &str = "invalid IP address";

const MAX_COUNT: usize = 2000;
const MAX_PARALLEL: usize = 64;

/// `a.b.c.d/n` (or a bare address = /32) → (first address, size).
pub(crate) fn parse_cidr(line: &str) -> Option<(u32, u64)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let (ip, bits) = match line.split_once('/') {
        Some((ip, bits)) => (ip.trim(), bits.trim().parse::<u32>().ok()?),
        None => (line, 32),
    };
    if bits > 32 {
        return None;
    }
    let ip: Ipv4Addr = ip.parse().ok()?;
    let mask = if bits == 0 { 0 } else { u32::MAX << (32 - bits) };
    Some((u32::from(ip) & mask, 1u64 << (32 - bits)))
}

fn random_u64() -> u64 {
    let mut b = [0u8; 8];
    let _ = getrandom::getrandom(&mut b);
    u64::from_le_bytes(b)
}

/// Up to `count` distinct addresses, each range picked in proportion to its size. Network and
/// broadcast addresses of ranges wider than /31 are skipped.
pub(crate) fn sample(ranges: &[(u32, u64)], count: usize) -> Vec<Ipv4Addr> {
    let total: u64 = ranges.iter().map(|r| r.1).sum();
    if total == 0 {
        return Vec::new();
    }
    let usable = |(base, size): (u32, u64), offset: u64| -> Option<Ipv4Addr> {
        if size > 2 && (offset == 0 || offset == size - 1) {
            return None;
        }
        Some(Ipv4Addr::from(base.wrapping_add(offset as u32)))
    };
    let mut out: Vec<Ipv4Addr> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    // Small ranges: every address, in order (also what the tests rely on).
    if total <= count as u64 {
        for &(base, size) in ranges {
            for offset in 0..size {
                if let Some(ip) = usable((base, size), offset) {
                    if seen.insert(ip) {
                        out.push(ip);
                    }
                }
            }
        }
        return out;
    }
    let mut tries = 0;
    while out.len() < count && tries < count * 20 {
        tries += 1;
        let mut pick = random_u64() % total;
        for &(base, size) in ranges {
            if pick < size {
                if let Some(ip) = usable((base, size), pick) {
                    if seen.insert(ip) {
                        out.push(ip);
                    }
                }
                break;
            }
            pick -= size;
        }
    }
    out
}

#[derive(Clone, Debug)]
pub(crate) struct ScanJob {
    ips: Vec<Ipv4Addr>,
    port: u16,
    timeout: Duration,
    trace: bool,
    trace_port: u16,
    trace_host: String,
    parallel: usize,
    keep: usize,
    bind_index: Option<u32>,
}

/// `colo=XXX` from a `/cdn-cgi/trace` answer.
pub(crate) fn trace_colo(body: &str) -> Option<String> {
    body.lines().find_map(|l| l.strip_prefix("colo=")).map(|c| c.trim().to_string()).filter(|c| !c.is_empty())
}

impl ScanJob {
    fn connect_ms(&self, addr: SocketAddr) -> Option<u64> {
        let started = Instant::now();
        tcp_connect_addr(addr, self.timeout, self.bind_index).ok()?;
        Some((started.elapsed().as_millis() as u64).max(1))
    }

    fn colo(&self, ip: Ipv4Addr) -> Option<String> {
        let addr = SocketAddr::new(IpAddr::V4(ip), self.trace_port);
        let mut stream = tcp_connect_addr(addr, self.timeout, self.bind_index).ok()?;
        let _ = stream.set_read_timeout(Some(self.timeout));
        let _ = stream.set_write_timeout(Some(self.timeout));
        let request = format!("GET /cdn-cgi/trace HTTP/1.1\r\nHost: {}\r\nUser-Agent: V2Open\r\nConnection: close\r\n\r\n", self.trace_host);
        stream.write_all(request.as_bytes()).ok()?;
        let mut body = Vec::new();
        let _ = stream.take(16 * 1024).read_to_end(&mut body);
        trace_colo(&String::from_utf8_lossy(&body))
    }

    fn probe(&self, ip: Ipv4Addr) -> Option<Value> {
        let addr = SocketAddr::new(IpAddr::V4(ip), self.port);
        let first = self.connect_ms(addr)?;
        let ms = self.connect_ms(addr).map_or(first, |second| second.min(first));
        let colo = if self.trace {
            // An IP that answers TCP but is no working edge (a filtered or dead one) is left out.
            Some(self.colo(ip)?)
        } else {
            None
        };
        Some(json!({"ip": ip.to_string(), "ms": ms, "colo": colo.unwrap_or_default()}))
    }

    /// The slow part: must not touch `Core`.
    pub(crate) fn run(self) -> Value {
        let mut found: Vec<Value> = Vec::new();
        let job = &self;
        for chunk in self.ips.chunks(self.parallel.max(1)) {
            std::thread::scope(|scope| {
                let handles: Vec<_> = chunk.iter().map(|ip| scope.spawn(move || job.probe(*ip))).collect();
                found.extend(handles.into_iter().filter_map(|h| h.join().ok().flatten()));
            });
        }
        let ok = found.len();
        found.sort_by_key(|r| r["ms"].as_u64().unwrap_or(u64::MAX));
        found.truncate(self.keep);
        json!({"results": found, "tested": self.ips.len(), "ok": ok})
    }
}

impl Core {
    /// `scan_clean_ips {count?, port?, timeout_ms?, ranges?, trace?, trace_port?, trace_host?, parallel?, keep?}`:
    /// validates and samples under the lock; [`ScanJob::run`] does the probes.
    pub(super) fn scan_plan(&self, args: &Value) -> Result<ScanJob, String> {
        let text = args["ranges"].as_str().map(str::trim).filter(|t| !t.is_empty()).unwrap_or(CLOUDFLARE_V4);
        let ranges: Vec<(u32, u64)> = text.split(|c: char| c == '\n' || c == ',' || c == ' ').filter_map(parse_cidr).collect();
        if ranges.is_empty() {
            return Err(ERR_BAD_RANGES.into());
        }
        let count = (args["count"].as_u64().unwrap_or(100) as usize).clamp(1, MAX_COUNT);
        let port = args["port"].as_u64().unwrap_or(443).clamp(1, 65535) as u16;
        Ok(ScanJob {
            ips: sample(&ranges, count),
            port,
            timeout: Duration::from_millis(args["timeout_ms"].as_u64().unwrap_or(1500).clamp(200, 5000)),
            trace: args["trace"].as_bool().unwrap_or(true),
            trace_port: args["trace_port"].as_u64().unwrap_or(80).clamp(1, 65535) as u16,
            trace_host: args["trace_host"].as_str().map(str::trim).filter(|h| !h.is_empty()).unwrap_or("speed.cloudflare.com").to_string(),
            parallel: (args["parallel"].as_u64().unwrap_or(32) as usize).clamp(1, MAX_PARALLEL),
            keep: (args["keep"].as_u64().unwrap_or(20) as usize).clamp(1, 200),
            bind_index: physical_bind_index(),
        })
    }

    /// `clean_ip_apply {id, ip}`: the config dials `ip` instead of its CDN domain. The old domain
    /// stays as TLS SNI and as the WebSocket / HTTP host when those were empty, so the CDN still
    /// routes it to the right site. Errors "profile not found", "invalid IP address".
    pub(super) fn clean_ip_apply(&mut self, id: &str, ip: &str) -> Result<(), String> {
        let ip: IpAddr = ip.trim().parse().map_err(|_| ERR_BAD_IP.to_string())?;
        let profile = self.find_profile(id).ok_or("profile not found")?;
        let mut data = node_data(&profile);
        let old = data["address"].as_str().unwrap_or("").trim().to_string();
        if old.parse::<IpAddr>().is_err() && !old.is_empty() {
            // The parser's `tls` is "none", "tls" or "reality" (some imports carry a bool).
            let tls = matches!(data["tls"].as_str(), Some("tls") | Some("reality")) || data["tls"].as_bool().unwrap_or(false);
            if tls && data["sni"].as_str().unwrap_or("").is_empty() {
                data["sni"] = json!(old);
            }
            let network = data["network"].as_str().unwrap_or("");
            if matches!(network, "ws" | "http" | "h2" | "httpupgrade" | "xhttp" | "splithttp" | "grpc") && data["host"].as_str().unwrap_or("").is_empty() {
                data["host"] = json!(old);
            }
        }
        data["address"] = json!(ip.to_string());
        data["link"] = json!(build_link(&data));
        self.save_profile(&data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cidr_parsing_masks_and_skips_junk() {
        assert_eq!(parse_cidr("104.16.0.7/13"), Some((u32::from(Ipv4Addr::new(104, 16, 0, 0)), 1 << 19)));
        assert_eq!(parse_cidr("1.2.3.4"), Some((u32::from(Ipv4Addr::new(1, 2, 3, 4)), 1)));
        assert_eq!(parse_cidr("# comment"), None);
        assert_eq!(parse_cidr("1.2.3.4/33"), None);
        assert_eq!(parse_cidr("2606:4700::/32"), None);
        assert_eq!(CLOUDFLARE_V4.lines().filter_map(parse_cidr).count(), 15);
    }

    #[test]
    fn sampling_is_distinct_and_inside_the_ranges() {
        let ranges: Vec<_> = CLOUDFLARE_V4.lines().filter_map(parse_cidr).collect();
        let ips = sample(&ranges, 300);
        assert_eq!(ips.len(), 300);
        let unique: std::collections::HashSet<_> = ips.iter().collect();
        assert_eq!(unique.len(), 300);
        for ip in &ips {
            let n = u32::from(*ip);
            assert!(ranges.iter().any(|(b, s)| n >= *b && (n as u64) < *b as u64 + s), "{ip}");
        }
        // A /30 is smaller than the count: its two host addresses, in order.
        let small = sample(&[parse_cidr("10.0.0.0/30").unwrap()], 10);
        assert_eq!(small, vec![Ipv4Addr::new(10, 0, 0, 1), Ipv4Addr::new(10, 0, 0, 2)]);
    }

    #[test]
    fn trace_colo_reads_the_colo_line() {
        assert_eq!(trace_colo("fl=1\nh=x\nip=1.1.1.1\ncolo=FRA\nhttp=http/1.1\n"), Some("FRA".into()));
        assert_eq!(trace_colo("nothing here"), None);
    }
}
