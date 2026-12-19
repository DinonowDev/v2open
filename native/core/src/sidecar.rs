use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Stdio;
#[cfg(test)]
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

pub struct Running {
    pub children: Vec<std::process::Child>,
    pub stops: Vec<Arc<AtomicBool>>,
    pub elevated: Vec<u32>,
    /// Files whose removal stops a supervised root helper (no second password prompt).
    pub holds: Vec<PathBuf>,
}

impl Running {
    pub fn new() -> Self {
        Self { children: Vec::new(), stops: Vec::new(), elevated: Vec::new(), holds: Vec::new() }
    }
}

pub fn adapt_all(profiles: &[Value], singbox: &Path, work: &Path, settings: &Value) -> Result<(Vec<Value>, Running), String> {
    let _ = fs::create_dir_all(work);
    let mut out = Vec::new();
    let mut running = Running::new();
    for (index, profile) in profiles.iter().enumerate() {
        match adapt_one(profile, singbox, &work.join(format!("b{index}")), settings) {
            Ok((node, part)) => {
                out.push(node);
                running.children.extend(part.children);
                running.stops.extend(part.stops);
                running.elevated.extend(part.elevated);
                running.holds.extend(part.holds);
            }
            Err(err) => {
                stop(&mut running);
                return Err(err);
            }
        }
    }
    Ok((out, running))
}

/// Error of [`root_script`] when the admin prompt was cancelled.
#[cfg(target_os = "macos")]
const ROOT_DENIED: &str = crate::elevate::DENIED;
#[cfg(not(target_os = "macos"))]
const ROOT_DENIED: &str = "admin permission was denied";

/// Runs a helper's start script as root (one admin prompt per run, see `elevate`). Errors with the
/// script's stderr when it fails.
fn root_script(script: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let out = crate::elevate::run(&format!("bash {}", crate::platform::sh_path(script)))?;
        if out.success() {
            return Ok(());
        }
        let err = out.stderr.trim();
        Err(if err.is_empty() { format!("{} failed", script.display()) } else { err.to_string() })
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = script;
        Err(ROOT_DENIED.into())
    }
}

pub fn stop(running: &mut Running) {
    for hold in running.holds.drain(..) {
        let _ = fs::remove_file(hold);
    }
    for flag in &running.stops {
        flag.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    for child in &mut running.children {
        let _ = child.kill();
        let _ = child.wait();
    }
    for pid in running.elevated.drain(..) {
        #[cfg(target_os = "macos")]
        let _ = crate::elevate::run(&format!("kill {pid}"));
        #[cfg(not(target_os = "macos"))]
        crate::platform::kill_pid(pid);
    }
    running.children.clear();
    running.stops.clear();
}

fn adapt_one(profile: &Value, singbox: &Path, work: &Path, settings: &Value) -> Result<(Value, Running), String> {
    let protocol = text(profile, "protocol");
    match protocol.as_str() {
        "shadowsocksr" => ssr(profile),
        "masterdns" => masterdns(profile, singbox, work, settings),
        "dnstt" => dnstt(profile, singbox, work),
        "ping" => ping(profile, singbox, work),
        "naive" => naive(profile, singbox, work),
        // Windows / Linux: sing-box's own `openvpn-client` endpoint carries it (no sidecar).
        "openvpn" if openvpn_in_singbox(std::env::consts::OS) => Ok((profile.clone(), Running::new())),
        "openvpn" => openvpn(profile, singbox, work),
        _ => Ok((profile.clone(), Running::new())),
    }
}

/// Whether OpenVPN profiles run inside sing-box (the extended build's userspace `openvpn-client`
/// endpoint) instead of the bundled `openvpn` binary: Windows and Linux, which ship no openvpn
/// binary. Android sets the same flag in `app/mobile.rs`; macOS keeps the root `openvpn` helper.
pub fn openvpn_in_singbox(os: &str) -> bool {
    matches!(os, "windows" | "linux")
}

fn ssr(profile: &Value) -> Result<(Value, Running), String> {
    let (port, stop_flag) = crate::ssr::start(profile)?;
    let mut running = Running::new();
    running.stops.push(stop_flag);
    Ok((socks(profile, port), running))
}

/// Sidecar protocols the mobile apps run, and the file each one's helper is shipped as in the
/// app's native library folder (Android runs executables only from there). SSR is the core's own
/// Rust bridge, so it needs no file.
pub fn mobile_helper(protocol: &str) -> Option<&'static str> {
    match protocol {
        "dnstt" => Some("libdnstt.so"),
        "masterdns" => Some("libmasterdns.so"),
        "ping" => Some("libpingtunnel.so"),
        _ => None,
    }
}

/// True when the phone can run this sidecar profile: SSR always, the others when their helper is in `tools`.
pub fn mobile_can_run(profile: &Value, tools: Option<&Path>) -> bool {
    let protocol = text(profile, "protocol");
    if protocol == "shadowsocksr" {
        return true;
    }
    match (mobile_helper(&protocol), tools) {
        (Some(name), Some(dir)) => dir.join(name).is_file(),
        _ => false,
    }
}

/// Mobile: start the sidecar for one profile and return the local SOCKS profile sing-box dials.
/// The helpers run as the app's own child processes (no root); `mobile_bypass` lists the addresses
/// they dial, which the caller keeps outside the VPN (`route_exclude_address`), since a child
/// process's sockets cannot be `protect`ed.
pub fn adapt_mobile(profile: &Value, tools: &Path, work: &Path, settings: &Value) -> Result<(Value, Running), String> {
    let protocol = text(profile, "protocol");
    let helper = |name: &str| -> Result<PathBuf, String> {
        let path = tools.join(name);
        if path.is_file() { Ok(path) } else { Err(format!("{protocol} helper was not found in the app")) }
    };
    match protocol.as_str() {
        "shadowsocksr" => ssr(profile),
        "dnstt" => dnstt_with(&helper("libdnstt.so")?, profile, work),
        "masterdns" => masterdns_with(&helper("libmasterdns.so")?, profile, &work.join("masterdns"), settings),
        "ping" => ping_unprivileged(&helper("libpingtunnel.so")?, profile, work),
        _ => Ok((profile.clone(), Running::new())),
    }
}

/// Addresses a mobile sidecar dials itself: the SSR / ping tunnel server, the DNS resolvers of
/// DNSTT and MasterDNS. Hosts are resolved now; IP literals pass through.
pub fn mobile_bypass(profile: &Value) -> Vec<String> {
    let protocol = text(profile, "protocol");
    let mut out: Vec<String> = Vec::new();
    let mut add = |host: &str, port: u16| {
        for ip in crate::xray::dial_addresses(host, port) {
            if !out.contains(&ip) {
                out.push(ip);
            }
        }
    };
    let dns = text(profile, "dns_server");
    match protocol.as_str() {
        "shadowsocksr" | "ping" => add(&text(profile, "address"), profile["port"].as_u64().unwrap_or(443).min(65535) as u16),
        "dnstt" => {
            if dns.is_empty() {
                add("1.1.1.1", 443);
            } else {
                let (host, port) = resolver_host(&dns);
                add(&host, port);
            }
        }
        "masterdns" => {
            if dns.is_empty() {
                for ip in ["1.1.1.1", "8.8.8.8", "9.9.9.9"] {
                    add(ip, 53);
                }
            } else {
                for entry in dns.split([',', '\n', ' ']).map(str::trim).filter(|e| !e.is_empty()) {
                    let (host, port) = resolver_host(entry);
                    add(&host, port);
                }
            }
        }
        _ => {}
    }
    out
}

/// Host and port of a resolver written as `https://host/path`, `tls://host:853`, `host:53`, `[v6]:53` or `host`.
pub fn resolver_host(dns: &str) -> (String, u16) {
    let dns = dns.trim();
    let (rest, default_port) = if let Some(r) = dns.strip_prefix("https://") {
        (r, 443)
    } else if let Some(r) = dns.strip_prefix("tls://") {
        (r, 853)
    } else if let Some(r) = dns.strip_prefix("udp://") {
        (r, 53)
    } else {
        (dns, 53)
    };
    let authority = rest.split('/').next().unwrap_or("");
    if let Some(v6) = authority.strip_prefix('[') {
        let (host, tail) = v6.split_once(']').unwrap_or((v6, ""));
        let port = tail.strip_prefix(':').and_then(|p| p.parse().ok()).unwrap_or(default_port);
        return (host.to_string(), port);
    }
    if authority.matches(':').count() == 1 {
        let (host, port) = authority.split_once(':').unwrap();
        return (host.to_string(), port.parse().unwrap_or(default_port));
    }
    (authority.to_string(), default_port)
}

pub fn naive_document(profile: &Value, port: u16) -> Value {
    json!({
        "log": {"level": "warn", "timestamp": true},
        "dns": {"servers": [{"type": "local", "tag": "local"}]},
        "inbounds": [{"type": "mixed", "tag": "in", "listen": "127.0.0.1", "listen_port": port, "users": crate::local_auth::singbox_users()}],
        "outbounds": [crate::builder::naive_outbound(profile, "naive"), {"type": "direct", "tag": "direct"}],
        "route": {"final": "naive", "default_domain_resolver": "local"}
    })
}

fn naive(profile: &Value, singbox: &Path, work: &Path) -> Result<(Value, Running), String> {
    let bin = tool(singbox, "sing-box-naive")?;
    if text(profile, "address").is_empty() {
        return Err("NaiveProxy needs a server address".into());
    }
    let _ = fs::create_dir_all(work);
    let port = free_port()?;
    let cfg = work.join("naive.json");
    fs::write(&cfg, serde_json::to_string_pretty(&naive_document(profile, port)).unwrap_or_default()).map_err(|e| e.to_string())?;
    let log = File::create(work.join("naive.log")).map_err(|e| e.to_string())?;
    let err = log.try_clone().map_err(|e| e.to_string())?;
    let mut child = crate::platform::cmd(bin).arg("run").arg("-c").arg(&cfg).arg("-D").arg(work)
        .stdout(Stdio::from(log)).stderr(Stdio::from(err)).spawn().map_err(|e| e.to_string())?;
    wait_port(port, &mut child)?;
    let mut running = Running::new();
    running.children.push(child);
    Ok((socks(profile, port), running))
}

fn masterdns(profile: &Value, singbox: &Path, work: &Path, settings: &Value) -> Result<(Value, Running), String> {
    masterdns_with(&tool(singbox, "masterdns")?, profile, work, settings)
}

fn masterdns_with(bin: &Path, profile: &Value, work: &Path, settings: &Value) -> Result<(Value, Running), String> {
    let _ = fs::create_dir_all(work);
    let port = free_port()?;
    let domain = {
        let domain = text(profile, "domain");
        if domain.is_empty() { text(profile, "address") } else { domain }
    };
    if domain.is_empty() {
        return Err("MasterDNS needs a tunnel domain".into());
    }
    let key = text(profile, "key");
    if key.is_empty() {
        return Err("MasterDNS needs the shared key".into());
    }
    let method = text(profile, "encryption_method");
    let method = if method.chars().all(|c| c.is_ascii_digit()) && !method.is_empty() { method } else { "1".into() };
    let cfg = work.join("client.toml");
    let resolvers = work.join("resolvers.txt");
    fs::write(&cfg, format!("DOMAINS = [\"{}\"]\nENCRYPTION_KEY = \"{}\"\nDATA_ENCRYPTION_METHOD = {method}\nPROTOCOL_TYPE = \"SOCKS5\"\nLISTEN_IP = \"127.0.0.1\"\nLISTEN_PORT = {port}\nLOG_LEVEL = \"ERROR\"\n", escape(&domain), escape(&key))).map_err(|e| e.to_string())?;
    let dns = text(profile, "dns_server");
    let resolver_body = if dns.is_empty() { "1.1.1.1\n8.8.8.8\n9.9.9.9\n".to_string() } else { format!("{dns}\n") };
    fs::write(&resolvers, resolver_body).map_err(|e| e.to_string())?;
    let log = File::create(work.join("masterdns.log")).map_err(|e| e.to_string())?;
    let err = log.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = crate::platform::cmd(bin);
    cmd.arg("-config").arg(&cfg)
        .arg("-resolvers").arg(&resolvers)
        .arg("-listen-ip").arg("127.0.0.1")
        .arg("-listen-port").arg(port.to_string())
        .arg("-d").arg(&domain)
        .arg("-k").arg(&key)
        .arg("-data-encryption-method").arg(&method)
        .arg("-protocol-type").arg("SOCKS5");
    for (key, flag) in [
        ("arq_window_size", "-arq-window-size"),
        ("arq_initial_rto_seconds", "-arq-initial-rto-seconds"),
        ("arq_max_rto_seconds", "-arq-max-rto-seconds"),
        ("arq_max_data_retries", "-arq-max-data-retries"),
        ("arq_inactivity_timeout_seconds", "-arq-inactivity-timeout-seconds"),
    ] {
        let value = text(profile, key);
        if !value.is_empty() {
            cmd.arg(flag).arg(value);
        }
    }
    if settings["mtu_optimize"].as_bool().unwrap_or(false) {
        cmd.arg("-max-upload-mtu").arg(settings["max_upload_mtu"].as_u64().unwrap_or(150).to_string())
            .arg("-min-upload-mtu").arg(settings["min_upload_mtu"].as_u64().unwrap_or(38).to_string())
            .arg("-max-download-mtu").arg(settings["max_download_mtu"].as_u64().unwrap_or(500).to_string())
            .arg("-min-download-mtu").arg(settings["min_download_mtu"].as_u64().unwrap_or(100).to_string())
            .arg("-mtu-test-parallelism").arg(settings["mtu_test_parallelism"].as_u64().unwrap_or(16).to_string())
            .arg("-mtu-test-retries").arg(settings["mtu_test_retries"].as_u64().unwrap_or(2).to_string())
            .arg("-mtu-test-timeout").arg(settings["mtu_test_timeout"].as_u64().unwrap_or(2).to_string());
        if settings["mtu_save_log"].as_bool().unwrap_or(false) {
            cmd.arg("-save-mtu-servers-to-file");
        }
    }
    let mut child = cmd.stdout(Stdio::from(log)).stderr(Stdio::from(err)).spawn().map_err(|e| e.to_string())?;
    wait_port(port, &mut child)?;
    let mut running = Running::new();
    running.children.push(child);
    Ok((socks(profile, port), running))
}

fn dnstt(profile: &Value, singbox: &Path, work: &Path) -> Result<(Value, Running), String> {
    dnstt_with(&tool(singbox, "dnstt-client")?, profile, work)
}

fn dnstt_with(bin: &Path, profile: &Value, work: &Path) -> Result<(Value, Running), String> {
    let _ = fs::create_dir_all(work);
    let port = free_port()?;
    let domain = {
        let domain = text(profile, "domain");
        if domain.is_empty() { text(profile, "address") } else { domain }
    };
    let pubkey = pubkey_hex(&text(profile, "pubkey"))?;
    let dns = text(profile, "dns_server");
    let log = File::create(work.join("dnstt.log")).map_err(|e| e.to_string())?;
    let err = log.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = crate::platform::cmd(bin);
    if dns.starts_with("https://") {
        cmd.arg("-doh").arg(&dns);
    } else if let Some(rest) = dns.strip_prefix("tls://") {
        cmd.arg("-dot").arg(rest);
    } else if !dns.is_empty() {
        let addr = if dns.contains(':') { dns } else { format!("{dns}:53") };
        cmd.arg("-udp").arg(addr);
    } else {
        cmd.arg("-doh").arg("https://1.1.1.1/dns-query");
    }
    if domain.starts_with('-') || pubkey.starts_with('-') {
        // A positional value that starts with `-` would be read as a flag by the helper.
        return Err("invalid dnstt domain".into());
    }
    cmd.arg("-pubkey").arg(pubkey).arg(&domain).arg(format!("127.0.0.1:{port}"));
    let mut child = cmd.stdout(Stdio::from(log)).stderr(Stdio::from(err)).spawn().map_err(|e| e.to_string())?;
    wait_port(port, &mut child)?;
    let mut running = Running::new();
    running.children.push(child);
    Ok((socks(profile, port), running))
}

/// Arguments of the ping tunnel client, shared by the Mac (root) and the phone (no root).
fn ping_args(profile: &Value, port: u16) -> Result<Vec<String>, String> {
    let host = text(profile, "address");
    if host.is_empty() || host.starts_with('-') {
        return Err("ping tunnel needs a server address".into());
    }
    let password = {
        let key = text(profile, "key");
        if key.is_empty() { text(profile, "password") } else { key }
    };
    if password.len() < 8 {
        return Err("ping tunnel password must be at least 8 characters".into());
    }
    Ok(["-type", "client", "-l", &format!("127.0.0.1:{port}"), "-s", &host, "-socks5", "-password", &password].iter().map(|s| s.to_string()).collect())
}

/// Phone: Android lets every app send ICMP echo over unprivileged datagram sockets
/// (`ping_group_range`), so the helper runs as the app with `-nopriv` (patched build, `build-sidecars.sh`).
fn ping_unprivileged(bin: &Path, profile: &Value, work: &Path) -> Result<(Value, Running), String> {
    ping_child(bin, profile, work, true)
}

/// pingtunnel as the app's own child process; `nopriv` adds the patched build's `-nopriv`
/// (unprivileged ICMP datagram sockets, Android and Linux `ping_group_range`).
fn ping_child(bin: &Path, profile: &Value, work: &Path, nopriv: bool) -> Result<(Value, Running), String> {
    let _ = fs::create_dir_all(work);
    let port = free_port()?;
    let mut args = ping_args(profile, port)?;
    if nopriv {
        args.push("-nopriv".into());
    }
    let log = File::create(work.join("ping.log")).map_err(|e| e.to_string())?;
    let err = log.try_clone().map_err(|e| e.to_string())?;
    let mut child = crate::platform::cmd(bin).args(&args).stdout(Stdio::from(log)).stderr(Stdio::from(err)).spawn().map_err(|e| e.to_string())?;
    wait_port(port, &mut child)?;
    let mut running = Running::new();
    running.children.push(child);
    Ok((socks(profile, port), running))
}

fn ping(profile: &Value, singbox: &Path, work: &Path) -> Result<(Value, Running), String> {
    let bin = tool(singbox, "pingtunnel")?;
    // Linux: the desktop build (desktop/scripts/build-engines.sh) tries an unprivileged ICMP
    // socket first (`ping_group_range`, open on current distributions) and falls back to raw
    // ICMP as root, so no flag and no polkit prompt. Stock pingtunnel has no `-nopriv` flag.
    #[cfg(target_os = "linux")]
    return ping_child(&bin, profile, work, false);
    // Windows: raw ICMP needs an administrator process.
    #[cfg(target_os = "windows")]
    return if crate::desktop_os::elevated() { ping_child(&bin, profile, work, false) } else { Err(crate::desktop_os::PING_NEEDS_ADMIN.into()) };
    #[allow(unreachable_code)]
    let _ = fs::create_dir_all(work);
    let port = free_port()?;
    let host = text(profile, "address");
    if host.is_empty() || host.starts_with('-') {
        return Err("ping tunnel needs a server address".into());
    }
    let password = {
        let key = text(profile, "key");
        if key.is_empty() { text(profile, "password") } else { key }
    };
    if password.len() < 8 {
        return Err("ping tunnel password must be at least 8 characters".into());
    }
    let log = work.join("ping.log");
    let pidfile = work.join("ping.pid");
    let script = work.join("ping.sh");
    let bind = format!("127.0.0.1:{port}");
    let body = crate::platform::bash_detach_script(
        &bin,
        &["-type", "client", "-l", &bind, "-s", &host, "-socks5", "-password", &password],
        &log,
        &pidfile,
    );
    fs::write(&script, body).map_err(|e| e.to_string())?;
    let _ = crate::platform::cmd("chmod").arg("+x").arg(&script).status();
    match root_script(&script) {
        Err(err) if err == ROOT_DENIED => return Err("ping tunnel permission was denied".into()),
        Err(err) => return Err(err),
        Ok(_) => {}
    }
    thread::sleep(Duration::from_millis(400));
    let pid = fs::read_to_string(&pidfile).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    if pid == 0 {
        return Err("ping tunnel did not start".into());
    }
    let mut running = Running::new();
    running.elevated.push(pid);
    Ok((socks(profile, port), running))
}

/// Remotes with their hosts resolved now, before any tunnel is up.
/// Stored on the profile as `_ovpn_dialed` so the caller can exclude the same addresses.
pub fn openvpn_dial(profile: &mut Value) -> Vec<String> {
    let mut dialed = Vec::new();
    let mut ips = Vec::new();
    for remote in crate::openvpn::remotes(profile) {
        for ip in crate::xray::dial_addresses(&remote.host, remote.port) {
            if ip.parse::<std::net::IpAddr>().is_err() {
                continue;
            }
            dialed.push(json!({"host": ip, "port": remote.port, "proto": remote.proto}));
            if !ips.contains(&ip) {
                ips.push(ip);
            }
        }
    }
    profile["_ovpn_dialed"] = Value::Array(dialed);
    ips
}

/// Stop earlier OpenVPN runs under `base` and remove their folders.
/// A previous run's root script cleans up its own files when it exits; giving each run
/// its own folder keeps that cleanup from deleting the files of the run starting now.
fn reap_openvpn_runs(base: &Path) {
    let Ok(entries) = fs::read_dir(base) else { return };
    let runs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with("run-")).unwrap_or(false)).collect();
    for run in &runs {
        let _ = fs::remove_file(run.join("openvpn.hold"));
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(6);
    for run in &runs {
        loop {
            let pid: u32 = fs::read_to_string(run.join("openvpn.pid")).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
            if pid == 0 || !crate::platform::alive(pid) || std::time::Instant::now() > deadline {
                break;
            }
            thread::sleep(Duration::from_millis(150));
        }
        let _ = fs::remove_dir_all(run);
    }
}

fn openvpn(profile: &Value, singbox: &Path, base: &Path) -> Result<(Value, Running), String> {
    let bin = tool(singbox, "openvpn")?;
    let _ = fs::create_dir_all(base);
    reap_openvpn_runs(base);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let work_dir = base.join(format!("run-{stamp}"));
    let work = work_dir.as_path();
    fs::create_dir_all(work).map_err(|e| e.to_string())?;
    let mut owned = profile.clone();
    if owned.get("_ovpn_dialed").and_then(|v| v.as_array()).map(|a| a.is_empty()).unwrap_or(true) {
        openvpn_dial(&mut owned);
    }
    let dialed: Vec<crate::openvpn::Remote> = owned["_ovpn_dialed"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            Some(crate::openvpn::Remote {
                host: r["host"].as_str()?.to_string(),
                port: r["port"].as_u64().unwrap_or(1194).min(65535) as u16,
                proto: r["proto"].as_str().unwrap_or("udp").to_string(),
            })
        })
        .collect();
    let auth = work.join("auth.txt");
    let _ = fs::remove_file(&auth);
    let user = text(profile, "username");
    let auth_arg = if user.is_empty() {
        None
    } else {
        write_private(&auth, &format!("{user}\n{}\n", text(profile, "password")))?;
        Some(auth.display().to_string())
    };
    let runtime = crate::openvpn::runtime_config(profile, &dialed, auth_arg.as_deref())?;
    let conf = work.join("client.ovpn");
    write_private(&conf, &runtime.config)?;
    let log = work.join("openvpn.log");
    let pidfile = work.join("openvpn.pid");
    let ready = work.join("openvpn.ready");
    let hold = work.join("openvpn.hold");
    let script = work.join("openvpn.sh");
    for path in [&log, &ready] {
        let _ = fs::remove_file(path);
    }
    fs::write(&hold, b"1").map_err(|e| e.to_string())?;
    let mut hosts: Vec<String> = Vec::new();
    for remote in &dialed {
        if !hosts.contains(&remote.host) {
            hosts.push(remote.host.clone());
        }
    }
    let phys = crate::platform::physical_iface().unwrap_or_default();
    let body = openvpn_script(&bin, &conf, &log, &pidfile, &ready, &hold, &auth, &hosts, &phys, std::process::id());
    fs::write(&script, body).map_err(|e| e.to_string())?;
    let _ = crate::platform::cmd("chmod").arg("+x").arg(&script).status();
    let result = root_script(&script);
    let fail = |msg: String| {
        let _ = fs::remove_file(&hold);
        Err(msg)
    };
    match result {
        Err(err) if err == ROOT_DENIED => return fail("OpenVPN permission was denied".into()),
        Err(err) => return fail(err),
        Ok(_) => {}
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(45);
    let device = loop {
        let state = crate::openvpn::read_log(&fs::read_to_string(&log).unwrap_or_default());
        if !state.failure.is_empty() {
            return fail(format!("OpenVPN: {}", state.failure));
        }
        if let Ok(dev) = fs::read_to_string(&ready) {
            let dev = dev.trim().to_string();
            if !dev.is_empty() {
                break dev;
            }
        }
        let pid: u32 = fs::read_to_string(&pidfile).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        if pid > 0 && !crate::platform::alive(pid) || !hold.exists() {
            let detail = fs::read_to_string(&log).unwrap_or_default();
            let last = detail.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("OpenVPN exited");
            return fail(format!("OpenVPN: {}", last.trim()));
        }
        if std::time::Instant::now() > deadline {
            return fail("OpenVPN did not connect within 45 seconds".into());
        }
        thread::sleep(Duration::from_millis(250));
    };
    let state = crate::openvpn::read_log(&fs::read_to_string(&log).unwrap_or_default());
    let dns = state
        .dns
        .iter()
        .find(|ip| state.ipv6 || !ip.contains(':'))
        .cloned()
        .unwrap_or_else(|| "1.1.1.1".into());
    let port = free_port()?;
    let doc = openvpn_bridge_document(&device, &dns, port);
    let cfg = work.join("bridge.json");
    fs::write(&cfg, serde_json::to_string_pretty(&doc).unwrap_or_default()).map_err(|e| e.to_string())?;
    let blog = File::create(work.join("bridge.log")).map_err(|e| e.to_string())?;
    let berr = blog.try_clone().map_err(|e| e.to_string())?;
    let mut child = match crate::platform::cmd(singbox).arg("run").arg("-c").arg(&cfg).arg("-D").arg(work).stdout(Stdio::from(blog)).stderr(Stdio::from(berr)).spawn() {
        Ok(child) => child,
        Err(e) => return fail(e.to_string()),
    };
    if let Err(e) = wait_port(port, &mut child) {
        let _ = child.kill();
        return fail(e);
    }
    let mut running = Running::new();
    running.children.push(child);
    running.holds.push(hold);
    Ok((socks(profile, port), running))
}

/// Local SOCKS/HTTP entry that sends everything, DNS included, out of the OpenVPN utun.
pub fn openvpn_bridge_document(device: &str, dns: &str, port: u16) -> Value {
    json!({
        "log": {"level": "warn", "timestamp": true},
        "dns": {"servers": [{"type": "udp", "tag": "vpn-dns", "server": dns, "bind_interface": device}]},
        "inbounds": [{"type": "mixed", "tag": "in", "listen": "127.0.0.1", "listen_port": port, "users": crate::local_auth::singbox_users()}],
        "outbounds": [{"type": "direct", "tag": "vpn", "bind_interface": device}],
        "route": {"final": "vpn", "default_domain_resolver": "vpn-dns"}
    })
}

fn write_private(path: &Path, body: &str) -> Result<(), String> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|e| e.to_string())?;
    file.write_all(body.as_bytes()).map_err(|e| e.to_string())
}

/// Server addresses that need a host route through the physical gateway.
fn pinnable(host: &str) -> bool {
    match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => !(ip.is_loopback() || ip.is_unspecified() || ip.is_link_local() || ip.is_multicast()),
        Ok(std::net::IpAddr::V6(ip)) => !(ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() || (ip.segments()[0] & 0xffc0) == 0xfe80),
        Err(_) => false,
    }
}

/// Root script: pins the server addresses to the physical gateway, starts OpenVPN,
/// adds interface-scoped default routes once it is up (only sockets bound to the
/// utun use them), then tears everything down when the app or `hold` goes away.
#[allow(clippy::too_many_arguments)]
fn openvpn_script(bin: &Path, conf: &Path, log: &Path, pidfile: &Path, ready: &Path, hold: &Path, auth: &Path, hosts: &[String], phys: &str, app_pid: u32) -> String {
    // Only a plain interface name reaches the root script.
    let phys: String = phys.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let hosts: Vec<String> = hosts.iter().filter(|h| pinnable(h)).cloned().collect();
    let q = crate::platform::sh_path;
    let (bin, conf, log, pidfile, ready, hold, auth) = (q(bin), q(conf), q(log), q(pidfile), q(ready), q(hold), q(auth));
    let phys = crate::platform::sh_quote(&phys);
    format!(
        r#"#!/bin/bash
export NO_COLOR=1 CLICOLOR=0 TERM=dumb
BIN={bin}
CONF={conf}
LOG={log}
PIDFILE={pidfile}
READY={ready}
HOLD={hold}
AUTH={auth}
APP_PID={app_pid}
HOSTS="{hosts}"
PIF={phys}
# The server must be reached over the physical network. While another VPN is up the system
# default route is that VPN's utun (often with no gateway): pinning the server there would send
# this client's handshake through the other tunnel, which dies as soon as the server swaps the
# session, so the connect times out. Take the gateway of the physical interface instead.
tunnel_if() {{ case "$1" in ""|utun*|ipsec*|ppp*|gif*|stf*|tun*|tap*) return 0 ;; esac; return 1; }}
GW4=""; IF4=""; GW6=""; IF6=""
if [ -n "$PIF" ]; then
  GW4=$(route -n get -inet -ifscope "$PIF" default 2>/dev/null | awk '/gateway:/{{print $2}}')
  [ -n "$GW4" ] && IF4="$PIF"
  GW6=$(route -n get -inet6 -ifscope "$PIF" default 2>/dev/null | awk '/gateway:/{{print $2}}')
  [ -n "$GW6" ] && IF6="$PIF"
fi
if [ -z "$IF4" ]; then
  D=$(route -n get -inet default 2>/dev/null | awk '/interface:/{{print $2}}')
  if ! tunnel_if "$D"; then
    IF4="$D"
    GW4=$(route -n get -inet default 2>/dev/null | awk '/gateway:/{{print $2}}')
  fi
fi
if [ -z "$IF6" ]; then
  D=$(route -n get -inet6 default 2>/dev/null | awk '/interface:/{{print $2}}')
  if ! tunnel_if "$D"; then
    IF6="$D"
    GW6=$(route -n get -inet6 default 2>/dev/null | awk '/gateway:/{{print $2}}')
  fi
fi
pin() {{
  for h in $HOSTS; do
    case "$h" in
      *:*) [ -n "$GW6" ] && route -q -n "$1" -inet6 -host "$h" "$GW6" >/dev/null 2>&1 || {{ [ -n "$IF6" ] && route -q -n "$1" -inet6 -host "$h" -interface "$IF6" >/dev/null 2>&1; }} ;;
      *) [ -n "$GW4" ] && route -q -n "$1" -inet -host "$h" "$GW4" >/dev/null 2>&1 || {{ [ -n "$IF4" ] && route -q -n "$1" -inet -host "$h" -interface "$IF4" >/dev/null 2>&1; }} ;;
    esac
  done
}}
if [ -f "$PIDFILE" ]; then
  OLD=$(tr -d '[:space:]' < "$PIDFILE" 2>/dev/null || true)
  case "$(ps -p "$OLD" -o command= 2>/dev/null)" in
    *"$BIN"*) kill -TERM "$OLD" 2>/dev/null; sleep 0.5 ;;
  esac
fi
rm -f "$READY"
pin add
(
  trap '' HUP
  exec </dev/null
  "$BIN" --config "$CONF" >>"$LOG" 2>&1 &
  OV=$!
  echo "$OV" > "$PIDFILE"
  DEV=""
  for _ in $(seq 1 180); do
    kill -0 "$OV" 2>/dev/null || break
    [ -f "$HOLD" ] || break
    if grep -q "Initialization Sequence Completed" "$LOG" 2>/dev/null; then
      DEV=$(grep -o "utun device utun[0-9]*" "$LOG" | tail -n 1 | awk '{{print $3}}')
      break
    fi
    sleep 0.25
  done
  if [ -n "$DEV" ]; then
    route -q -n add -inet 0.0.0.0/0 -interface "$DEV" -ifscope "$DEV" >/dev/null 2>&1 || true
    if grep -q "ifconfig-ipv6" "$LOG" 2>/dev/null; then
      route -q -n add -inet6 ::/0 -interface "$DEV" -ifscope "$DEV" >/dev/null 2>&1 || true
    fi
    echo "$DEV" > "$READY"
    chmod 644 "$READY"
    while kill -0 "$APP_PID" 2>/dev/null && kill -0 "$OV" 2>/dev/null && [ -f "$HOLD" ]; do
      sleep 0.5
    done
  fi
  kill -TERM "$OV" 2>/dev/null || true
  for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
    kill -0 "$OV" 2>/dev/null || break
    sleep 0.2
  done
  kill -KILL "$OV" 2>/dev/null || true
  pin delete
  rm -f "$PIDFILE" "$HOLD" "$READY" "$AUTH"
) >/dev/null 2>&1 &
disown || true
for _ in $(seq 1 30); do
  PID=$(tr -d '[:space:]' < "$PIDFILE" 2>/dev/null || true)
  [ -n "$PID" ] && kill -0 "$PID" 2>/dev/null && exit 0
  sleep 0.1
done
exit 1
"#,
        hosts = hosts.join(" ")
    )
}

fn socks(profile: &Value, port: u16) -> Value {
    json!({
        "protocol": "socks",
        "address": "127.0.0.1",
        "port": port,
        "remark": text(profile, "remark"),
        "username": crate::local_auth::SOCKS_USER,
        "password": crate::local_auth::secret(),
        "tls": "none",
        "network": "tcp"
    })
}

fn tool(singbox: &Path, name: &str) -> Result<PathBuf, String> {
    let dir = singbox.parent().unwrap_or_else(|| Path::new("."));
    // `dnstt.exe` on Windows.
    let path = dir.join(crate::platform::exe_name(name));
    if path.exists() {
        return Ok(path);
    }
    Err(format!("{name} was not found next to the core"))
}

fn free_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    drop(listener);
    Ok(port)
}

fn wait_port(port: u16, child: &mut std::process::Child) -> Result<(), String> {
    for _ in 0..40 {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("helper exited ({status}) before it started listening"));
        }
        if TcpStream::connect_timeout(&format!("127.0.0.1:{port}").parse().unwrap(), Duration::from_millis(150)).is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(150));
    }
    if let Ok(Some(status)) = child.try_wait() {
        return Err(format!("helper exited ({status})"));
    }
    Ok(())
}

fn pubkey_hex(raw: &str) -> Result<String, String> {
    let compact: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.len() == 64 && compact.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(compact.to_ascii_lowercase());
    }
    if let Some(bytes) = b64(&compact) {
        if bytes.len() == 32 {
            return Ok(bytes.iter().map(|b| format!("{b:02x}")).collect());
        }
    }
    Err("DNSTT public key must be 32 bytes, as 64 hex digits or base64".into())
}

fn b64(data: &str) -> Option<Vec<u8>> {
    let mut raw = data.replace('-', "+").replace('_', "/");
    let pad = (4 - raw.len() % 4) % 4;
    raw.push_str(&"=".repeat(pad));
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut map = [255u8; 256];
    for (i, c) in alphabet.iter().enumerate() {
        map[*c as usize] = i as u8;
    }
    let clean: Vec<u8> = raw.bytes().filter(|b| *b != b'=').collect();
    if clean.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < clean.len() {
        let n = (clean.len() - i).min(4);
        let mut buf = [0u8; 4];
        for j in 0..n {
            let v = map[clean[i + j] as usize];
            if v == 255 {
                return None;
            }
            buf[j] = v;
        }
        out.push((buf[0] << 2) | (buf[1] >> 4));
        if n > 2 {
            out.push((buf[1] << 4) | (buf[2] >> 2));
        }
        if n > 3 {
            out.push((buf[2] << 6) | buf[3]);
        }
        i += 4;
    }
    Some(out)
}

fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

pub fn race(ports: &[u16]) -> Result<(u16, Arc<AtomicBool>), String> {
    if ports.len() < 2 {
        return Err("race needs two paths".into());
    }
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let ports = ports.to_vec();
    thread::spawn(move || race_loop(listener, flag, ports));
    Ok((port, stop))
}

fn race_loop(listener: TcpListener, stop: Arc<AtomicBool>, ports: Vec<u16>) {
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((sock, _)) => {
                let _ = sock.set_nonblocking(false);
                let ports = ports.clone();
                thread::spawn(move || {
                    let _ = race_one(sock, &ports);
                });
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(30)),
            Err(_) => break,
        }
    }
}

fn race_one(mut client: TcpStream, ports: &[u16]) -> std::io::Result<()> {
    let _ = client.set_read_timeout(Some(Duration::from_secs(20)));
    let request = read_socks_request(&mut client)?;
    let winner = race_dial(ports, &request).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "both paths failed"))?;
    client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0])?;
    let _ = client.set_read_timeout(None);
    let mut remote = winner;
    let _ = remote.set_read_timeout(None);
    let mut up_client = client.try_clone()?;
    let mut up_remote = remote.try_clone()?;
    thread::spawn(move || {
        let _ = std::io::copy(&mut up_client, &mut up_remote);
    });
    let _ = std::io::copy(&mut remote, &mut client);
    Ok(())
}

fn read_socks_request(stream: &mut TcpStream) -> std::io::Result<Vec<u8>> {
    crate::local_auth::accept_socks5(stream)?;
    let mut req = vec![0u8; 4];
    stream.read_exact(&mut req)?;
    let more = match req[3] {
        1 => 6,
        4 => 18,
        3 => {
            let mut len = [0u8; 1];
            stream.read_exact(&mut len)?;
            req.push(len[0]);
            len[0] as usize + 2
        }
        _ => return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "bad address")),
    };
    let mut tail = vec![0u8; more];
    stream.read_exact(&mut tail)?;
    req.extend(tail);
    Ok(req)
}

fn race_dial(ports: &[u16], request: &[u8]) -> Option<TcpStream> {
    let (tx, rx) = mpsc::channel();
    for port in ports {
        let tx = tx.clone();
        let request = request.to_vec();
        let port = *port;
        thread::spawn(move || {
            let _ = tx.send(dial_socks(port, &request).ok());
        });
    }
    drop(tx);
    let mut found = None;
    while let Ok(item) = rx.recv() {
        if item.is_some() {
            found = item;
            break;
        }
    }
    found
}

fn dial_socks(port: u16, request: &[u8]) -> std::io::Result<TcpStream> {
    let address: std::net::SocketAddr = format!("127.0.0.1:{port}").parse().map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(4))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(6)));
    crate::local_auth::greet_socks5(&mut stream)?;
    stream.write_all(request)?;
    let mut head = [0u8; 4];
    stream.read_exact(&mut head)?;
    if head[1] != 0 { return Err(std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "socks failed")); }
    let more = match head[3] {
        1 => 6,
        4 => 18,
        3 => {
            let mut len = [0u8; 1];
            stream.read_exact(&mut len)?;
            len[0] as usize + 2
        }
        _ => 0,
    };
    let mut tail = vec![0u8; more];
    if more > 0 { stream.read_exact(&mut tail)?; }
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// End to end against a real server; asks for the Mac password.
    /// `V2OPEN_OVPN_IN=a.ovpn V2OPEN_OVPN_USER=u V2OPEN_OVPN_PASS=p V2OPEN_OVPN_PROBE=http://10.8.0.1:8080/ V2OPEN_OVPN_EXPECT=vpn-ok cargo test -- --ignored live_openvpn_connect`
    #[test]
    #[ignore]
    fn live_openvpn_connect() {
        let Ok(input) = std::env::var("V2OPEN_OVPN_IN") else { return };
        let text = fs::read_to_string(input).unwrap();
        let mut profile = crate::openvpn::parse_conf(&text, "live").unwrap();
        profile["username"] = json!(std::env::var("V2OPEN_OVPN_USER").unwrap_or_default());
        profile["password"] = json!(std::env::var("V2OPEN_OVPN_PASS").unwrap_or_default());
        let singbox = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../binaries/macos/sing-box");
        let work = std::env::temp_dir().join("v2open-openvpn-live");
        let (nodes, mut running) = adapt_all(&[profile], &singbox, &work, &json!({})).expect("connect");
        let port = nodes[0]["port"].as_u64().unwrap();
        let probe = std::env::var("V2OPEN_OVPN_PROBE").unwrap_or_else(|_| "http://10.8.0.1:8080/".into());
        let out = Command::new("curl").args(["-s", "--max-time", "10", "--socks5-hostname", &format!("127.0.0.1:{port}"), "--proxy-user", &format!("{}:{}", crate::local_auth::SOCKS_USER, crate::local_auth::secret()), &probe]).output().unwrap();
        let body = String::from_utf8_lossy(&out.stdout).to_string();
        let run = fs::read_dir(work.join("b0")).unwrap().flatten().map(|e| e.path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with("run-")).unwrap();
        let dev = fs::read_to_string(run.join("openvpn.ready")).unwrap_or_default();
        stop(&mut running);
        thread::sleep(Duration::from_secs(4));
        let pid: u32 = fs::read_to_string(run.join("openvpn.pid")).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        println!("device={} body={body:?} pid_after_stop={pid}", dev.trim());
        assert!(body.contains(std::env::var("V2OPEN_OVPN_EXPECT").as_deref().unwrap_or("vpn-ok")), "probe failed: {body:?} {}", String::from_utf8_lossy(&out.stderr));
        assert!(!run.join("openvpn.hold").exists());
        assert!(pid == 0 || !crate::platform::alive(pid), "openvpn still running");
    }

    #[test]
    fn openvpn_runs_in_singbox_on_desktop() {
        assert!(openvpn_in_singbox("windows"));
        assert!(openvpn_in_singbox("linux"));
        assert!(!openvpn_in_singbox("macos"), "the Mac keeps its openvpn helper");
        assert!(!openvpn_in_singbox("android"), "Android sets the flag in mobile_connect");
    }

    #[test]
    fn reap_openvpn_runs_clears_old_runs_only() {
        let base = std::env::temp_dir().join(format!("v2open-reap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let old = base.join("run-1");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("openvpn.hold"), "1").unwrap();
        fs::write(old.join("openvpn.pid"), "999999").unwrap();
        fs::write(base.join("keep.txt"), "x").unwrap();
        reap_openvpn_runs(&base);
        assert!(!old.exists());
        assert!(base.join("keep.txt").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn openvpn_bridge_passes_core_check() {
        let doc = openvpn_bridge_document("utun9", "10.8.0.1", 18091);
        assert_eq!(doc["outbounds"][0]["bind_interface"], "utun9");
        for name in ["sing-box", "sing-box.official"] {
            let bin = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../binaries/macos").join(name);
            if !bin.exists() {
                continue;
            }
            let file = std::env::temp_dir().join(format!("v2open-openvpn-bridge-{name}.json"));
            fs::write(&file, serde_json::to_string_pretty(&doc).unwrap()).unwrap();
            let out = Command::new(&bin).args(["check", "-c"]).arg(&file).output().unwrap();
            assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stderr));
        }
    }

    #[test]
    fn openvpn_script_is_valid_bash_and_skips_loopback() {
        let hosts = vec!["1.2.3.4".to_string(), "127.0.0.1".to_string(), "2001:db8::1".to_string(), "fe80::1".to_string()];
        let body = openvpn_script(Path::new("/A pp/openvpn"), Path::new("/w/c.ovpn"), Path::new("/w/l"), Path::new("/w/p"), Path::new("/w/r"), Path::new("/w/h"), Path::new("/w/a"), &hosts, "en0; rm -rf /", 42);
        assert!(body.contains("HOSTS=\"1.2.3.4 2001:db8::1\""), "{body}");
        // The gateway comes from the physical interface, never a VPN utun that holds the default route.
        assert!(body.contains("PIF='en0rmrf'"), "{body}");
        // Paths are single-quoted: bash never expands anything in them.
        assert!(body.contains("BIN='/A pp/openvpn'"), "{body}");
        assert!(body.contains("route -n get -inet -ifscope \"$PIF\" default"), "{body}");
        let file = std::env::temp_dir().join("v2open-openvpn-script-check.sh");
        fs::write(&file, &body).unwrap();
        let out = Command::new("bash").arg("-n").arg(&file).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }

    #[test]
    fn naive_document_passes_stock_core() {
        let profile = json!({"protocol": "naive", "address": "example.com", "port": 443, "username": "u", "password": "p",
            "sni": "example.com", "naive_quic": "1", "insecure_concurrency": "2", "extra_headers": "X-Test: 1"});
        let doc = naive_document(&profile, 18090);
        assert_eq!(doc["outbounds"][0]["type"], "naive");
        let bin = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../binaries/macos/sing-box.official");
        if !bin.exists() {
            return;
        }
        let file = std::env::temp_dir().join("v2open-naive-check.json");
        fs::write(&file, serde_json::to_string_pretty(&doc).unwrap()).unwrap();
        let out = Command::new(&bin).args(["check", "-c"]).arg(&file).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }
}
