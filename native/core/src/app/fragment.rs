//! TLS fragment finder: which fragment settings get a config's TLS handshake past the network's
//! filter. For each candidate (`packets`, `length`, `interval`, as Xray's `fragment` and the
//! settings `fragment_*` take them) the core sends a real TLS 1.3 ClientHello with the config's SNI
//! to its server, cut into pieces of `length` bytes with `interval` ms between them, and counts the
//! tries the server answers (a ServerHello or a TLS alert both prove the hello got through; a reset,
//! EOF or silence means it was stopped). One plain, unfragmented try is the baseline. No tunnel is
//! needed and probes leave a running one like pings. Runs outside the core lock (`offlock`).
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

use super::ping::{physical_bind_index, tcp_connect_addr};
use super::{node_data, Core};

pub(crate) const ERR_NOT_TLS: &str = "fragment needs a TCP config with TLS or REALITY";
pub(crate) const ERR_NO_HOST: &str = "no server to test";

/// Candidates, gentlest first: Xray's default, then smaller pieces and longer pauses.
pub(crate) const CANDIDATES: [(&str, &str, &str); 8] = [
    ("tlshello", "100-200", "10-20"),
    ("tlshello", "50-100", "10-20"),
    ("tlshello", "10-20", "10-20"),
    ("tlshello", "10-20", "20-40"),
    ("tlshello", "1-5", "1-5"),
    ("tlshello", "1-5", "10-20"),
    ("1-3", "10-20", "5-10"),
    ("1-3", "1-5", "1-5"),
];

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    let _ = getrandom::getrandom(&mut b);
    b
}

fn push_u16(out: &mut Vec<u8>, v: usize) {
    out.extend_from_slice(&(v as u16).to_be_bytes());
}

fn extension(out: &mut Vec<u8>, kind: u16, body: &[u8]) {
    out.extend_from_slice(&kind.to_be_bytes());
    push_u16(out, body.len());
    out.extend_from_slice(body);
}

/// A TLS 1.3 ClientHello record (TLS 1.2 fallback ciphers, real X25519 key share) for `sni`.
pub(crate) fn client_hello(sni: &str) -> Vec<u8> {
    let mut ext = Vec::new();
    if !sni.is_empty() {
        let name = sni.as_bytes();
        let mut body = Vec::new();
        push_u16(&mut body, name.len() + 3);
        body.push(0);
        push_u16(&mut body, name.len());
        body.extend_from_slice(name);
        extension(&mut ext, 0x0000, &body);
    }
    extension(&mut ext, 0x000a, &[0x00, 0x04, 0x00, 0x1d, 0x00, 0x17]);
    extension(&mut ext, 0x000b, &[0x01, 0x00]);
    extension(&mut ext, 0x000d, &[0x00, 0x10, 0x04, 0x03, 0x08, 0x04, 0x04, 0x01, 0x05, 0x03, 0x08, 0x05, 0x05, 0x01, 0x08, 0x06, 0x06, 0x01]);
    extension(&mut ext, 0x0010, &[0x00, 0x0c, 0x02, b'h', b'2', 0x08, b'h', b't', b't', b'p', b'/', b'1', b'.', b'1']);
    extension(&mut ext, 0x002b, &[0x04, 0x03, 0x04, 0x03, 0x03]);
    let secret = x25519_dalek::StaticSecret::from(random_bytes::<32>());
    let public = x25519_dalek::PublicKey::from(&secret);
    let mut share = vec![0x00, 0x24, 0x00, 0x1d, 0x00, 0x20];
    share.extend_from_slice(public.as_bytes());
    extension(&mut ext, 0x0033, &share);

    let mut hello = vec![0x03, 0x03];
    hello.extend_from_slice(&random_bytes::<32>());
    hello.push(32);
    hello.extend_from_slice(&random_bytes::<32>());
    let ciphers: [u16; 9] = [0x1301, 0x1302, 0x1303, 0xc02b, 0xc02f, 0xc02c, 0xc030, 0xcca9, 0xcca8];
    push_u16(&mut hello, ciphers.len() * 2);
    for c in ciphers {
        hello.extend_from_slice(&c.to_be_bytes());
    }
    hello.extend_from_slice(&[0x01, 0x00]);
    push_u16(&mut hello, ext.len());
    hello.extend_from_slice(&ext);

    let mut handshake = vec![0x01];
    handshake.extend_from_slice(&(hello.len() as u32).to_be_bytes()[1..]);
    handshake.extend_from_slice(&hello);
    let mut record = vec![0x16, 0x03, 0x01];
    push_u16(&mut record, handshake.len());
    record.extend_from_slice(&handshake);
    record
}

/// `"10-20"` → (10, 20); a single number is both ends; junk → None.
pub(crate) fn parse_range(text: &str) -> Option<(u64, u64)> {
    let text = text.trim();
    let (a, b) = text.split_once('-').unwrap_or((text, text));
    let (a, b) = (a.trim().parse::<u64>().ok()?, b.trim().parse::<u64>().ok()?);
    Some((a.min(b), a.max(b)))
}

fn pick((lo, hi): (u64, u64)) -> u64 {
    if hi <= lo {
        return lo;
    }
    lo + u64::from_le_bytes(random_bytes::<8>()) % (hi - lo + 1)
}

/// Piece sizes for `total` bytes: random lengths in `length` (at least 1 byte each).
pub(crate) fn split_sizes(total: usize, length: (u64, u64)) -> Vec<usize> {
    let mut out = Vec::new();
    let mut left = total;
    while left > 0 {
        let n = (pick(length).max(1) as usize).min(left);
        out.push(n);
        left -= n;
    }
    out
}

#[derive(Clone, Debug)]
pub(crate) struct FragmentJob {
    addrs: Vec<SocketAddr>,
    sni: String,
    attempts: usize,
    timeout: Duration,
    bind_index: Option<u32>,
}

impl FragmentJob {
    /// Milliseconds to the server's first TLS byte, or None when the hello was stopped.
    fn try_once(&self, fragment: Option<(&str, &str, &str)>) -> Option<u64> {
        let addr = *self.addrs.first()?;
        let started = Instant::now();
        let mut stream = tcp_connect_addr(addr, self.timeout, self.bind_index).ok()?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(self.timeout));
        let _ = stream.set_write_timeout(Some(self.timeout));
        let hello = client_hello(&self.sni);
        match fragment {
            None => stream.write_all(&hello).ok()?,
            Some((packets, length, interval)) => {
                let length = parse_range(length).unwrap_or((100, 200));
                let interval = parse_range(interval).unwrap_or((10, 20));
                // "tlshello" cuts the hello itself; "1-3" (first TCP writes) cuts the same bytes,
                // since the hello is the first thing on the connection.
                let _ = packets;
                let mut at = 0;
                for size in split_sizes(hello.len(), length) {
                    stream.write_all(&hello[at..at + size]).ok()?;
                    at += size;
                    if at < hello.len() {
                        std::thread::sleep(Duration::from_millis(pick(interval)));
                    }
                }
            }
        }
        let mut first = [0u8; 1];
        match stream.read(&mut first) {
            // 0x16 handshake (ServerHello) or 0x15 alert: the hello reached the server.
            Ok(1) if first[0] == 0x16 || first[0] == 0x15 => Some((started.elapsed().as_millis() as u64).max(1)),
            _ => None,
        }
    }

    fn score(&self, fragment: Option<(&str, &str, &str)>) -> (usize, Option<u64>) {
        let times: Vec<u64> = (0..self.attempts).filter_map(|_| self.try_once(fragment)).collect();
        let avg = (!times.is_empty()).then(|| times.iter().sum::<u64>() / times.len() as u64);
        (times.len(), avg)
    }

    /// The slow part: must not touch `Core`.
    pub(crate) fn run(self) -> Value {
        let (base_ok, base_ms) = self.score(None);
        let job = &self;
        let results: Vec<Value> = std::thread::scope(|scope| {
            let handles: Vec<_> = CANDIDATES
                .iter()
                .map(|c| scope.spawn(move || (c, job.score(Some(*c)))))
                .collect();
            handles
                .into_iter()
                .filter_map(|h| h.join().ok())
                .map(|((packets, length, interval), (ok, ms))| {
                    json!({"packets": packets, "length": length, "interval": interval, "ok": ok, "tries": job.attempts, "ms": ms})
                })
                .collect()
        });
        // Most answers first, then the fastest; candidates keep their gentlest-first order on ties.
        let best = results
            .iter()
            .filter(|r| r["ok"].as_u64().unwrap_or(0) > 0)
            .max_by(|a, b| {
                let ok = a["ok"].as_u64().cmp(&b["ok"].as_u64());
                ok.then_with(|| b["ms"].as_u64().unwrap_or(u64::MAX).cmp(&a["ms"].as_u64().unwrap_or(u64::MAX)))
            })
            .cloned();
        json!({
            "baseline": {"ok": base_ok, "tries": self.attempts, "ms": base_ms},
            "results": results,
            "best": best,
            // The plain handshake already works every time: fragment is not needed here.
            "needed": base_ok < self.attempts,
            "sni": self.sni,
        })
    }
}

impl Core {
    /// `find_fragment {id?, host?, port?, sni?, attempts?, timeout_ms?}`: the selected config (or `id`,
    /// or an explicit host) under the lock; [`FragmentJob::run`] does the handshakes.
    /// Errors "fragment needs a TCP config with TLS or REALITY", "no server to test", "profile not found".
    pub(super) fn fragment_plan(&self, args: &Value) -> Result<FragmentJob, String> {
        let (host, port, sni) = if let Some(host) = args["host"].as_str().map(str::trim).filter(|h| !h.is_empty()) {
            let sni = args["sni"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(host);
            (host.to_string(), args["port"].as_u64().unwrap_or(443) as u16, sni.to_string())
        } else {
            let id = args["id"].as_str().filter(|s| !s.is_empty()).or_else(|| self.settings["selected_id"].as_str()).unwrap_or("");
            let profile = self.find_profile(id).ok_or("profile not found")?;
            let data = node_data(&profile);
            let tls = matches!(data["tls"].as_str(), Some("tls") | Some("reality"));
            let network = data["network"].as_str().unwrap_or("tcp");
            let udp = matches!(data["protocol"].as_str().unwrap_or(""), "hysteria2" | "hysteria" | "tuic" | "wireguard" | "warp" | "amneziawg")
                || matches!(network, "kcp" | "quic");
            if !tls || udp {
                return Err(ERR_NOT_TLS.into());
            }
            let host = data["address"].as_str().unwrap_or("").trim().to_string();
            let port = data["port"].as_u64().or_else(|| data["port"].as_str().and_then(|p| p.parse().ok())).unwrap_or(443) as u16;
            let sni = data["sni"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| host.clone());
            (host, port, sni)
        };
        if host.is_empty() {
            return Err(ERR_NO_HOST.into());
        }
        let addrs: Vec<SocketAddr> = (host.as_str(), port.max(1)).to_socket_addrs().map_err(|_| ERR_NO_HOST.to_string())?.collect();
        if addrs.is_empty() {
            return Err(ERR_NO_HOST.into());
        }
        Ok(FragmentJob {
            addrs,
            sni,
            attempts: (args["attempts"].as_u64().unwrap_or(2) as usize).clamp(1, 5),
            timeout: Duration::from_millis(args["timeout_ms"].as_u64().unwrap_or(4000).clamp(500, 10_000)),
            bind_index: physical_bind_index(),
        })
    }

    /// `fragment_apply {packets, length, interval}`: turns fragment on with these values.
    /// Errors "invalid fragment value".
    pub(super) fn fragment_apply(&mut self, args: &Value) -> Result<(), String> {
        let packets = args["packets"].as_str().unwrap_or("").trim().to_string();
        let length = args["length"].as_str().unwrap_or("").trim().to_string();
        let interval = args["interval"].as_str().unwrap_or("").trim().to_string();
        let packets_ok = packets == "tlshello" || parse_range(&packets).is_some();
        if !packets_ok || parse_range(&length).is_none() || parse_range(&interval).is_none() {
            return Err("invalid fragment value".into());
        }
        self.settings["fragment_enabled"] = json!(true);
        self.settings["fragment_packets"] = json!(packets);
        self.settings["fragment_length"] = json!(length);
        self.settings["fragment_interval"] = json!(interval);
        self.save();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_hello_is_a_well_formed_record_with_the_sni() {
        let hello = client_hello("cdn.example.com");
        assert_eq!(&hello[..3], &[0x16, 0x03, 0x01]);
        let record_len = u16::from_be_bytes([hello[3], hello[4]]) as usize;
        assert_eq!(record_len, hello.len() - 5);
        assert_eq!(hello[5], 0x01, "ClientHello");
        let hs_len = u32::from_be_bytes([0, hello[6], hello[7], hello[8]]) as usize;
        assert_eq!(hs_len, hello.len() - 9);
        assert!(hello.windows(15).any(|w| w == b"cdn.example.com"));
    }

    #[test]
    fn ranges_and_split_sizes() {
        assert_eq!(parse_range("10-20"), Some((10, 20)));
        assert_eq!(parse_range(" 5 "), Some((5, 5)));
        assert_eq!(parse_range("20-10"), Some((10, 20)));
        assert_eq!(parse_range("x-1"), None);
        let sizes = split_sizes(517, (10, 20));
        assert_eq!(sizes.iter().sum::<usize>(), 517);
        assert!(sizes[..sizes.len() - 1].iter().all(|s| (10..=20).contains(s)), "{sizes:?}");
        assert_eq!(split_sizes(3, (0, 0)), vec![1, 1, 1]);
    }

    #[test]
    fn every_candidate_is_a_valid_setting() {
        for (packets, length, interval) in CANDIDATES {
            assert!(packets == "tlshello" || parse_range(packets).is_some());
            assert!(parse_range(length).is_some() && parse_range(interval).is_some());
        }
    }
}
