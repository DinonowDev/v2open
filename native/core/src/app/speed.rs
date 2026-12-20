//! The speed test: plan (under the lock), probes and live progress (outside the lock).

use super::*;

#[derive(Clone)]
pub struct SpeedPlan {
    pub connected: bool,
    pub http_port: u16,
    pub socks_port: u16,
    pub http_enabled: bool,
    pub socks_enabled: bool,
    pub concurrency: usize,
    pub mode: String,
    pub endpoint: String,
    pub timeout_secs: u64,
    pub prefer_ipv6: bool,
    /// The app's own traffic already goes through the VPN (mobile): measure without a local proxy.
    pub in_tunnel: bool,
}

pub(super) enum SpeedProxyKind {
    Http,
    Socks,
    Direct,
}

pub(super) const SPEED_DOWNLOAD_URLS: &[&str] = &[
    "https://speed.cloudflare.com/__down?bytes=25000000",
    "https://speed.cloudflare.com/__down?bytes=8000000",
    "http://speedtest.tele2.net/10MB.zip",
];

pub(super) const SPEED_DOWNLOAD_SECS: u64 = 20;
/// The whole download phase, retries on other URLs and proxies included: a stalled server used
/// to keep Download on 0 for minutes (each try waited for its own long timeout).
pub(super) const SPEED_DOWNLOAD_BUDGET_SECS: u64 = SPEED_DOWNLOAD_SECS + 10;
/// No byte for this long ends a transfer (connect, read or write).
pub(super) const SPEED_STALL_SECS: u64 = 6;
/// Latency samples after the warm-up request.
pub(super) const SPEED_PING_SAMPLES: usize = 4;
pub(super) const SPEED_UPLOAD_SECS: u64 = 20;
/// Upload posts start this small and grow up to [`UPLOAD_CHUNK_MAX`] (see [`next_upload_chunk`]).
pub(super) const UPLOAD_CHUNK_MIN: usize = 16 * 1024;
pub(super) const UPLOAD_CHUNK_MAX: usize = 1024 * 1024;

/// The next upload post size: double after a post that took under a second, halve after one
/// that took over three (so a post stays well inside the stall limit), within the bounds.
pub(super) fn next_upload_chunk(chunk: usize, took: Duration) -> usize {
    if took < Duration::from_secs(1) {
        (chunk * 2).min(UPLOAD_CHUNK_MAX)
    } else if took > Duration::from_secs(3) {
        (chunk / 2).max(UPLOAD_CHUNK_MIN)
    } else {
        chunk
    }
}

#[derive(Clone, Default)]
pub struct SpeedProgress {
    pub running: bool,
    pub phase: String,
    pub live_bps: u64,
    pub download_bps: i64,
    pub upload_bps: i64,
    pub tcp_ms: i64,
    pub icmp_ms: i64,
    pub jitter_ms: i64,
    pub bytes: u64,
    pub exit_ip: String,
    pub exit_country: String,
    pub country_code: String,
    pub vpn_active: bool,
    pub error: String,
}

pub(super) struct SpeedState {
    pub(super) progress: SpeedProgress,
}

impl SpeedState {
    const fn new() -> Self {
        Self { progress: SpeedProgress { running: false, phase: String::new(), live_bps: 0, download_bps: -1, upload_bps: -1, tcp_ms: -1, icmp_ms: -1, jitter_ms: -1, bytes: 0, exit_ip: String::new(), exit_country: String::new(), country_code: String::new(), vpn_active: false, error: String::new() } }
    }
}

pub(super) static SPEED_STATE: Mutex<SpeedState> = Mutex::new(SpeedState::new());

pub(super) fn speed_touch(report: bool, update: impl FnOnce(&mut SpeedProgress)) {
    if !report {
        return;
    }
    if let Ok(mut guard) = SPEED_STATE.lock() {
        update(&mut guard.progress);
    }
}

pub fn speed_progress_value() -> Value {
    let guard = SPEED_STATE.lock().unwrap();
    let p = &guard.progress;
    json!({
        "running": p.running,
        "phase": p.phase,
        "live_bps": p.live_bps,
        "download_bps": p.download_bps,
        "upload_bps": p.upload_bps,
        "tcp_ms": p.tcp_ms,
        "icmp_ms": p.icmp_ms,
        "jitter_ms": p.jitter_ms,
        "bytes": p.bytes,
        "exit_ip": p.exit_ip,
        "exit_country": p.exit_country,
        "country_code": p.country_code,
        "vpn_active": p.vpn_active,
        "error": p.error,
    })
}

pub fn speed_start_probe(plan: SpeedPlan) -> Result<Value, String> {
    let mut guard = SPEED_STATE.lock().map_err(|e| e.to_string())?;
    if guard.progress.running {
        return Err("speed test already running".into());
    }
    guard.progress = SpeedProgress {
        running: true,
        phase: "starting".into(),
        ..SpeedProgress::default()
    };
    drop(guard);
    thread::spawn(move || {
        let result = run_speed_probe_inner(&plan, true);
        let mut guard = SPEED_STATE.lock().unwrap();
        match result {
            Ok(data) => {
                guard.progress.running = false;
                guard.progress.phase = "done".into();
                guard.progress.live_bps = 0;
                guard.progress.tcp_ms = data["tcp_ms"].as_i64().unwrap_or(-1);
                guard.progress.icmp_ms = data["icmp_ms"].as_i64().unwrap_or(-1);
                guard.progress.jitter_ms = data["jitter_ms"].as_i64().unwrap_or(-1);
                guard.progress.bytes = data["bytes"].as_u64().unwrap_or(0);
                guard.progress.download_bps = data["download_bps"].as_i64().unwrap_or(-1);
                guard.progress.upload_bps = data["upload_bps"].as_i64().unwrap_or(-1);
                guard.progress.exit_ip = data["exit_ip"].as_str().unwrap_or("").into();
                guard.progress.exit_country = data["exit_country"].as_str().unwrap_or("").into();
                guard.progress.country_code = data["country_code"].as_str().unwrap_or("").into();
                guard.progress.vpn_active = data["vpn_active"].as_bool().unwrap_or(false);
            }
            Err(err) => {
                guard.progress.running = false;
                guard.progress.phase = "error".into();
                guard.progress.error = err;
                guard.progress.live_bps = 0;
            }
        }
    });
    Ok(json!({"started": true}))
}

pub(super) fn geo_via(agent: &ureq::Agent) -> Option<(String, String, String)> {
    let response = agent.get("https://ipwho.is/").call().ok()?;
    let body = response.into_string().ok()?;
    let value: Value = serde_json::from_str(&body).ok()?;
    if value["success"].as_bool() != Some(true) {
        return None;
    }
    let ip = value["ip"].as_str()?.trim().to_string();
    if ip.is_empty() {
        return None;
    }
    let country = value["country"].as_str().unwrap_or("").trim().to_string();
    let code = value["country_code"].as_str().unwrap_or("").trim().to_string();
    Some((ip, country, code))
}

pub(super) fn speed_transfer_timeout() -> Duration {
    Duration::from_secs(SPEED_DOWNLOAD_SECS + SPEED_UPLOAD_SECS + 8)
}

/// An agent that gives up on a connection that stalls ([`SPEED_STALL_SECS`], or `timeout` if
/// shorter, without progress). No overall timeout: ureq ignores the read timeout when one is set,
/// and a stalled read then waited the whole transfer timeout. The phases bound their own time.
pub(super) fn speed_builder(timeout: Duration) -> ureq::AgentBuilder {
    let stall = Duration::from_secs(SPEED_STALL_SECS).min(timeout);
    ureq::AgentBuilder::new().timeout_connect(stall).timeout_read(stall).timeout_write(stall)
}

pub(super) fn speed_agent(plan: &SpeedPlan, kind: SpeedProxyKind, timeout: Duration) -> Result<ureq::Agent, String> {
    match kind {
        SpeedProxyKind::Direct => Ok(speed_builder(timeout).build()),
        SpeedProxyKind::Http if plan.connected && plan.http_enabled => {
            let proxy = ureq::Proxy::new(&format!("http://127.0.0.1:{}", plan.http_port)).map_err(|e| e.to_string())?;
            Ok(speed_builder(timeout).proxy(proxy).build())
        }
        SpeedProxyKind::Socks if plan.connected && plan.socks_enabled => {
            let proxy = ureq::Proxy::new(&format!("socks5://127.0.0.1:{}", plan.socks_port)).map_err(|e| e.to_string())?;
            Ok(speed_builder(timeout).proxy(proxy).build())
        }
        _ => Err("proxy unavailable".into()),
    }
}

pub(super) fn speed_target(endpoint: &str) -> (String, u16) {
    let raw = endpoint.trim();
    let fallback = if raw.starts_with("http://") { 80 } else { 443 };
    let stripped = raw
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("tls://");
    let hostport = stripped.split('/').next().unwrap_or(stripped);
    crate::parser::split_host_port(hostport, fallback)
}

pub(super) fn speed_agents(plan: &SpeedPlan) -> Result<(ureq::Agent, ureq::Agent), String> {
    let transfer_timeout = speed_transfer_timeout();
    let quick_timeout = Duration::from_secs(plan.timeout_secs.clamp(2, 60));
    if plan.connected {
        if plan.http_enabled {
            if let Ok(quick) = speed_agent(plan, SpeedProxyKind::Http, quick_timeout) {
                if let Ok(transfer) = speed_agent(plan, SpeedProxyKind::Http, transfer_timeout) {
                    return Ok((quick, transfer));
                }
            }
        }
        if plan.socks_enabled {
            let quick = speed_agent(plan, SpeedProxyKind::Socks, quick_timeout)?;
            let transfer = speed_agent(plan, SpeedProxyKind::Socks, transfer_timeout)?;
            return Ok((quick, transfer));
        }
        return Err("no local proxy inbound".into());
    }
    Ok((
        speed_agent(plan, SpeedProxyKind::Direct, quick_timeout)?,
        speed_agent(plan, SpeedProxyKind::Direct, transfer_timeout)?,
    ))
}

pub(super) fn speed_transfer_candidates(plan: &SpeedPlan) -> Vec<ureq::Agent> {
    let timeout = speed_transfer_timeout();
    let mut agents = Vec::new();
    if plan.connected {
        if plan.http_enabled {
            if let Ok(agent) = speed_agent(plan, SpeedProxyKind::Http, timeout) {
                agents.push(agent);
            }
        }
        if plan.socks_enabled {
            if let Ok(agent) = speed_agent(plan, SpeedProxyKind::Socks, timeout) {
                agents.push(agent);
            }
        }
    } else if let Ok(agent) = speed_agent(plan, SpeedProxyKind::Direct, timeout) {
        agents.push(agent);
    }
    agents
}

pub(super) fn probe_download(transfer: &ureq::Agent, report: bool, concurrency: usize, deadline: Instant) -> (u64, u64) {
    probe_download_from(SPEED_DOWNLOAD_URLS, transfer, report, concurrency, deadline)
}

/// Tries `urls` in turn until one gives bytes, never past `deadline`.
pub(super) fn probe_download_from(urls: &[&str], transfer: &ureq::Agent, report: bool, concurrency: usize, deadline: Instant) -> (u64, u64) {
    speed_touch(report, |p| {
        p.phase = "download".into();
        p.live_bps = 0;
    });
    let n = concurrency.max(1).min(8);
    for url in urls {
        if Instant::now() >= deadline {
            break;
        }
        let (bytes, rate) = if n <= 1 {
            download_from_url(transfer, url, report, deadline)
        } else {
            download_parallel(transfer, url, report, n, deadline)
        };
        if bytes > 0 {
            return (bytes, rate);
        }
    }
    (0, 0)
}

pub(super) fn download_parallel(transfer: &ureq::Agent, url: &str, report: bool, n: usize, deadline: Instant) -> (u64, u64) {
    let began = Instant::now();
    let total = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let mut handles = Vec::new();
    for _ in 0..n {
        let agent = transfer.clone();
        let url = url.to_string();
        let total = total.clone();
        handles.push(thread::spawn(move || {
            stream_download(&agent, &url, report, Some(total), began, deadline);
        }));
    }
    for handle in handles {
        let _ = handle.join();
    }
    let bytes = total.load(std::sync::atomic::Ordering::Relaxed);
    speed_touch(report, |p| {
        p.bytes = bytes;
        p.live_bps = rate_bps(bytes, began.elapsed().max(Duration::from_millis(1)));
        p.download_bps = p.live_bps as i64;
    });
    (bytes, rate_bps(bytes, began.elapsed().max(Duration::from_millis(1))))
}

pub(super) fn touch_live_progress(report: bool, bytes: u64, elapsed: Duration) {
    if !report {
        return;
    }
    let live = rate_bps(bytes, elapsed.max(Duration::from_millis(1)));
    speed_touch(true, |p| {
        p.bytes = bytes;
        p.live_bps = live;
        p.download_bps = live as i64;
    });
}

pub(super) fn stream_download(
    transfer: &ureq::Agent,
    url: &str,
    report: bool,
    shared_total: Option<std::sync::Arc<std::sync::atomic::AtomicU64>>,
    began: Instant,
    deadline: Instant,
) -> u64 {
    let limit = Duration::from_secs(SPEED_DOWNLOAD_SECS);
    let mut bytes = 0u64;
    let Ok(response) = transfer.get(url).call() else {
        return 0;
    };
    let mut reader = response.into_reader();
    let mut buf = [0u8; 32 * 1024];
    while began.elapsed() < limit && Instant::now() < deadline {
        match reader.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                bytes += n as u64;
                if let Some(ref shared) = shared_total {
                    shared.fetch_add(n as u64, std::sync::atomic::Ordering::Relaxed);
                    let aggregate = shared.load(std::sync::atomic::Ordering::Relaxed);
                    touch_live_progress(report, aggregate, began.elapsed());
                } else {
                    touch_live_progress(report, bytes, began.elapsed());
                }
            }
        }
    }
    bytes
}

pub(super) fn download_from_url(transfer: &ureq::Agent, url: &str, report: bool, deadline: Instant) -> (u64, u64) {
    let began = Instant::now();
    let bytes = stream_download(transfer, url, report, None, began, deadline);
    (bytes, rate_bps(bytes, began.elapsed().max(Duration::from_millis(1))))
}

pub(super) fn measure_speed(
    plan: &SpeedPlan,
    report: bool,
) -> Result<(u64, i64, u64, u64, u64, u64, (String, String, String)), String> {
    let (quick, default_transfer) = speed_agents(plan)?;
    let mut transfer = default_transfer;
    speed_touch(report, |p| {
        p.phase = "ping".into();
        p.live_bps = 0;
    });
    let exit = geo_via(&quick);
    let ping_url = if plan.endpoint.trim().is_empty() {
        "https://www.gstatic.com/generate_204"
    } else {
        plan.endpoint.trim()
    };
    // The first request opens the connection (TCP + TLS, through the proxy): not a latency
    // sample. Counting it made the jitter a whole handshake (e.g. 1244 ms next to a 138 ms ping).
    let mut samples = Vec::new();
    if quick.get(ping_url).call().is_ok() {
        for _ in 0..SPEED_PING_SAMPLES {
            let began = Instant::now();
            if quick.get(ping_url).call().is_ok() {
                samples.push(began.elapsed().as_millis().max(1) as u64);
            }
        }
    }
    let (ping, jitter) = latency_stats(&samples);
    let (icmp_host, _) = speed_target(ping_url);
    let icmp = icmp_ping_ms(&icmp_host);
    speed_touch(report, |p| {
        p.tcp_ms = ping as i64;
        p.icmp_ms = icmp;
        p.jitter_ms = jitter as i64;
    });

    let mut bytes = 0u64;
    let mut download_bps = 0u64;
    let download_deadline = Instant::now() + Duration::from_secs(SPEED_DOWNLOAD_BUDGET_SECS);
    for agent in speed_transfer_candidates(plan) {
        let (got, rate) = probe_download(&agent, report, plan.concurrency, download_deadline);
        if got > bytes {
            bytes = got;
            download_bps = rate;
            transfer = agent;
        }
        if bytes > 0 {
            break;
        }
    }
    if bytes == 0 {
        let (got, rate) = probe_download(&transfer, report, plan.concurrency, download_deadline);
        bytes = got;
        download_bps = rate;
    }

    speed_touch(report, |p| {
        p.phase = "upload".into();
        p.download_bps = download_bps as i64;
        p.live_bps = 0;
    });
    let upload_began = Instant::now();
    let upload_limit = Duration::from_secs(SPEED_UPLOAD_SECS);
    let mut upload_bytes = 0u64;
    // Small first, then bigger while posts finish quickly: a fixed 64 KB post took longer than the
    // stall limit on a slow uplink (~12 KB/s through some xhttp servers), so the very first one
    // failed and Upload showed "—".
    let mut chunk = UPLOAD_CHUNK_MIN;
    while upload_began.elapsed() < upload_limit {
        let payload = vec![0u8; chunk];
        let sent = Instant::now();
        match transfer.post("https://speed.cloudflare.com/__up").send_bytes(&payload) {
            Ok(_) => {
                upload_bytes += payload.len() as u64;
                chunk = next_upload_chunk(chunk, sent.elapsed());
                let elapsed = upload_began.elapsed();
                let live = rate_bps(upload_bytes, elapsed);
                speed_touch(report, |p| {
                    p.live_bps = live;
                    p.upload_bps = live as i64;
                });
            }
            Err(_) => break,
        }
    }
    let upload_bps = rate_bps(upload_bytes, upload_began.elapsed().max(Duration::from_millis(1)));

    if samples.is_empty() && bytes == 0 && upload_bytes == 0 {
        return Err("speed failed".into());
    }
    let geo = exit.unwrap_or((String::new(), String::new(), String::new()));
    speed_touch(report, |p| {
        p.download_bps = download_bps as i64;
        p.upload_bps = upload_bps as i64;
        p.live_bps = 0;
    });
    Ok((ping, icmp, jitter, bytes, download_bps, upload_bps, geo))
}

pub(super) fn latency_result(tcp_ms: i64, icmp_ms: i64, vpn_active: bool) -> Value {
    json!({
        "tcp_ms": tcp_ms,
        "icmp_ms": icmp_ms,
        "jitter_ms": 0,
        "bytes": 0,
        "download_bps": -1,
        "upload_bps": -1,
        "exit_ip": "",
        "exit_country": "",
        "country_code": "",
        "vpn_active": vpn_active
    })
}

pub(super) fn run_latency_probe(plan: &SpeedPlan, report: bool, mode: &str) -> Result<Value, String> {
    let (host, port) = speed_target(&plan.endpoint);
    if host.is_empty() {
        return Err("speed endpoint is empty".into());
    }
    speed_touch(report, |p| {
        p.phase = "ping".into();
        p.live_bps = 0;
        p.vpn_active = plan.connected;
    });
    let timeout = Duration::from_secs(plan.timeout_secs.clamp(2, 60));
    let tcp = tcp_connect_ms(&host, port, timeout, plan.prefer_ipv6).map(|ms| ms as i64).unwrap_or(-1);
    let icmp = icmp_ping_ms(&host);
    let (tcp_ms, icmp_ms) = if mode == "icmp" { (icmp, icmp) } else { (tcp, icmp) };
    speed_touch(report, |p| {
        p.tcp_ms = tcp_ms;
        p.icmp_ms = icmp_ms;
        p.jitter_ms = 0;
        p.download_bps = -1;
        p.upload_bps = -1;
        p.live_bps = 0;
    });
    Ok(latency_result(tcp_ms, icmp_ms, plan.connected))
}

pub(super) fn run_speed_probe_inner(plan: &SpeedPlan, report: bool) -> Result<Value, String> {
    match plan.mode.as_str() {
        "tcp" => return run_latency_probe(plan, report, "tcp"),
        "icmp" => return run_latency_probe(plan, report, "icmp"),
        _ => {}
    }
    let vpn_path = if plan.in_tunnel {
        // Mobile: no local SOCKS/HTTP inbound, but a direct request already leaves through the VPN.
        let through = SpeedPlan { connected: false, ..plan.clone() };
        Some(measure_speed(&through, report)?)
    } else if plan.connected {
        match measure_speed(plan, report) {
            Ok(result) => Some(result),
            Err(_) => None,
        }
    } else {
        None
    };

    let direct_plan = SpeedPlan {
        connected: false,
        http_port: plan.http_port,
        socks_port: plan.socks_port,
        http_enabled: plan.http_enabled,
        socks_enabled: plan.socks_enabled,
        concurrency: plan.concurrency,
        mode: plan.mode.clone(),
        endpoint: plan.endpoint.clone(),
        timeout_secs: plan.timeout_secs,
        prefer_ipv6: plan.prefer_ipv6,
        in_tunnel: false,
    };

    let (ping, icmp, jitter, bytes, download_bps, upload_bps, (exit_ip, exit_country, country_code), vpn_active) =
        if let Some((ping, icmp, jitter, bytes, down, up, geo)) = vpn_path {
            (ping, icmp, jitter, bytes, down, up, geo, true)
        } else {
            let (ping, icmp, jitter, bytes, down, up, geo) = measure_speed(&direct_plan, report)?;
            (ping, icmp, jitter, bytes, down, up, geo, false)
        };

    Ok(json!({
        "tcp_ms": ping,
        "icmp_ms": icmp,
        "jitter_ms": jitter,
        "bytes": bytes,
        "download_bps": download_bps,
        "upload_bps": upload_bps,
        "exit_ip": exit_ip,
        "exit_country": exit_country,
        "country_code": country_code,
        "vpn_active": vpn_active
    }))
}

pub fn run_speed_probe(plan: &SpeedPlan) -> Result<Value, String> {
    run_speed_probe_inner(plan, false)
}

/// Ping (fastest sample) and jitter (mean difference between consecutive samples, as speed test
/// sites report it) in ms; `(0, 0)` without samples.
pub(super) fn latency_stats(samples: &[u64]) -> (u64, u64) {
    let Some(ping) = samples.iter().copied().min() else { return (0, 0) };
    if samples.len() < 2 {
        return (ping, 0);
    }
    let diffs: u64 = samples.windows(2).map(|w| w[0].abs_diff(w[1])).sum();
    (ping, diffs / (samples.len() as u64 - 1))
}

pub(super) fn rate_bps(bytes: u64, elapsed: Duration) -> u64 {
    if bytes == 0 {
        return 0;
    }
    (bytes as f64 / elapsed.as_secs_f64().max(0.05)) as u64
}

#[cfg(test)]
mod speed_probe_tests {
    use super::{rate_bps, SpeedPlan};
    use std::time::Duration;

    #[test]
    fn speed_plan_allows_direct_mode() {
        let plan = SpeedPlan {
            connected: false,
            http_port: 10807,
            socks_port: 10808,
            http_enabled: true,
            socks_enabled: true,
            concurrency: 2,
            mode: "http".into(),
            endpoint: "https://www.gstatic.com/generate_204".into(),
            timeout_secs: 8,
            prefer_ipv6: false,
            in_tunnel: false,
        };
        assert!(!plan.connected);
    }

    #[test]
    fn speed_target_strips_url() {
        assert_eq!(super::speed_target("https://www.gstatic.com/generate_204"), ("www.gstatic.com".into(), 443));
        assert_eq!(super::speed_target("http://example.com:8080/path"), ("example.com".into(), 8080));
        assert_eq!(super::speed_target("1.1.1.1"), ("1.1.1.1".into(), 443));
    }

    #[test]
    fn jitter_is_the_spread_between_samples_not_a_handshake() {
        assert_eq!(super::latency_stats(&[]), (0, 0));
        assert_eq!(super::latency_stats(&[140]), (140, 0));
        assert_eq!(super::latency_stats(&[140, 150, 138, 142]), (138, (10 + 12 + 4) / 3));
    }

    /// A server that sends headers and then nothing: Download used to wait out the agent's whole
    /// timeout for every URL and proxy (minutes on 0).
    #[test]
    fn a_stalled_download_ends_by_its_deadline() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/big", listener.local_addr().unwrap().port());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                std::thread::spawn(move || {
                    let mut stream = stream;
                    let mut buf = [0u8; 2048];
                    let _ = stream.read(&mut buf);
                    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100000000\r\n\r\nabc");
                    std::thread::sleep(Duration::from_secs(60));
                });
            }
        });
        let agent = super::speed_builder(Duration::from_secs(48)).build();
        let started = std::time::Instant::now();
        let urls = [url.as_str(), url.as_str(), url.as_str()];
        let (bytes, _) = super::probe_download_from(&urls, &agent, false, 2, started + Duration::from_secs(4));
        assert!(started.elapsed() < Duration::from_secs(12), "took {:?}", started.elapsed());
        assert!(bytes > 0, "the bytes that did arrive count");
    }

    #[test]
    fn rate_uses_bytes_over_time() {
        assert_eq!(rate_bps(1_000_000, Duration::from_secs(1)), 1_000_000);
        assert_eq!(rate_bps(0, Duration::from_secs(1)), 0);
    }
}

impl Core {
    pub fn speed_plan(&self) -> SpeedPlan {
        SpeedPlan {
            connected: self.runtime.connected,
            http_port: self.settings["http_port"].as_u64().unwrap_or(10807).min(65535) as u16,
            socks_port: if self.direct_bridge > 0 {
                self.direct_bridge
            } else {
                self.settings["socks_port"].as_u64().unwrap_or(10808).min(65535) as u16
            },
            http_enabled: self.settings["http_enabled"].as_bool().unwrap_or(true),
            socks_enabled: self.settings["socks_enabled"].as_bool().unwrap_or(true),
            concurrency: self.settings["speed_concurrency"].as_u64().unwrap_or(2).clamp(1, 8) as usize,
            mode: self.settings["speed_mode"].as_str().unwrap_or("http").to_string(),
            endpoint: self.settings["speed_endpoint"].as_str().unwrap_or("https://www.gstatic.com/generate_204").to_string(),
            timeout_secs: self.settings["speed_timeout"].as_u64().unwrap_or(8).clamp(2, 60),
            prefer_ipv6: self.settings["prefer_ipv6"].as_bool().unwrap_or(false),
            in_tunnel: self.runtime.connected && self.runtime.mobile,
        }
    }

    pub(super) fn speed_test(&mut self) -> Result<Value, String> {
        run_speed_probe(&self.speed_plan())
    }
}

#[cfg(test)]
mod upload_chunk_tests {
    use super::{next_upload_chunk, UPLOAD_CHUNK_MAX, UPLOAD_CHUNK_MIN};
    use std::time::Duration;

    #[test]
    fn upload_posts_start_small_and_follow_the_link() {
        assert!(UPLOAD_CHUNK_MIN <= 16 * 1024, "a slow uplink must finish the first post inside the stall limit");
        assert_eq!(next_upload_chunk(UPLOAD_CHUNK_MIN, Duration::from_millis(200)), UPLOAD_CHUNK_MIN * 2);
        assert_eq!(next_upload_chunk(UPLOAD_CHUNK_MAX, Duration::from_millis(200)), UPLOAD_CHUNK_MAX);
        assert_eq!(next_upload_chunk(256 * 1024, Duration::from_secs(2)), 256 * 1024);
        assert_eq!(next_upload_chunk(256 * 1024, Duration::from_secs(4)), 128 * 1024);
        assert_eq!(next_upload_chunk(UPLOAD_CHUNK_MIN, Duration::from_secs(5)), UPLOAD_CHUNK_MIN);
    }
}
