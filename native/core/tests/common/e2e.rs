#![allow(dead_code)]
//! Loopback-only E2E fixtures: a local HTTP target, a local sing-box Shadowsocks server,
//! and tiny SOCKS5 / HTTP-proxy clients. Nothing here touches the internet, system proxy or root.
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::core_harness::workspace_root;

pub const SS_METHOD: &str = "aes-128-gcm";
pub const SS_PASSWORD: &str = "e2e-local-pass";
pub const TARGET_BODY: &str = "v2open-e2e-ok";

pub fn singbox_bin() -> PathBuf {
    workspace_root().join("binaries/macos/sing-box")
}

pub fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

/// Serves `TARGET_BODY` to every request until the process exits.
pub fn start_http_target() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind target");
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || {
                let mut stream = stream;
                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    TARGET_BODY.len(),
                    TARGET_BODY
                );
                let _ = stream.write_all(resp.as_bytes());
            });
        }
    });
    port
}

/// A sing-box Shadowsocks server on loopback. Killed on drop.
pub struct SsServer {
    pub port: u16,
    pub log: PathBuf,
    child: Child,
}

impl Drop for SsServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl SsServer {
    pub fn start(dir: &Path) -> SsServer {
        let port = free_port();
        let log = dir.join("ss-server.log");
        let cfg = dir.join("ss-server.json");
        let body = serde_json::json!({
            "log": {"level": "info", "output": log.display().to_string()},
            "inbounds": [{"type": "shadowsocks", "tag": "ss-in", "listen": "127.0.0.1", "listen_port": port, "method": SS_METHOD, "password": SS_PASSWORD}],
            "outbounds": [{"type": "direct", "tag": "direct"}]
        });
        std::fs::write(&cfg, body.to_string()).unwrap();
        let child = Command::new(singbox_bin())
            .args(["run", "-c"])
            .arg(&cfg)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start ss server");
        wait_port(port, Duration::from_secs(10));
        SsServer { port, log, child }
    }

    pub fn link(&self, remark: &str) -> String {
        format!("ss://{}@127.0.0.1:{}#{}", b64(&format!("{SS_METHOD}:{SS_PASSWORD}")), self.port, remark)
    }

    /// Number of client connections the server has accepted so far.
    pub fn accepted(&self) -> usize {
        std::fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .filter(|l| l.contains("inbound connection"))
            .count()
    }
}

pub fn wait_port(port: u16, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return true;
        }
        thread::sleep(Duration::from_millis(100));
    }
    false
}

/// SOCKS5 CONNECT to `host:port` and a plain HTTP GET; returns the response text.
pub fn socks5_get(socks_port: u16, host: &str, port: u16) -> Result<String, String> {
    let mut s = TcpStream::connect(("127.0.0.1", socks_port)).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(Duration::from_secs(8))).ok();
    s.write_all(&[5, 1, 0]).map_err(|e| e.to_string())?;
    let mut hello = [0u8; 2];
    s.read_exact(&mut hello).map_err(|e| e.to_string())?;
    if hello != [5, 0] {
        return Err(format!("socks hello {hello:?}"));
    }
    let mut req = vec![5, 1, 0, 3, host.len() as u8];
    req.extend_from_slice(host.as_bytes());
    req.extend_from_slice(&port.to_be_bytes());
    s.write_all(&req).map_err(|e| e.to_string())?;
    let mut head = [0u8; 4];
    s.read_exact(&mut head).map_err(|e| e.to_string())?;
    if head[1] != 0 {
        return Err(format!("socks connect refused: {}", head[1]));
    }
    let skip = match head[3] {
        1 => 4 + 2,
        4 => 16 + 2,
        3 => {
            let mut n = [0u8; 1];
            s.read_exact(&mut n).map_err(|e| e.to_string())?;
            n[0] as usize + 2
        }
        other => return Err(format!("socks atyp {other}")),
    };
    let mut rest = vec![0u8; skip];
    s.read_exact(&mut rest).map_err(|e| e.to_string())?;
    http_over(s, host, port)
}

/// GET through an HTTP proxy (absolute-form request).
pub fn http_proxy_get(proxy_port: u16, host: &str, port: u16) -> Result<String, String> {
    let mut s = TcpStream::connect(("127.0.0.1", proxy_port)).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(Duration::from_secs(8))).ok();
    let req = format!("GET http://{host}:{port}/ HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    if out.is_empty() {
        return Err("empty response".into());
    }
    Ok(out)
}

fn http_over(mut s: TcpStream, host: &str, port: u16) -> Result<String, String> {
    let req = format!("GET / HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    if out.is_empty() {
        return Err("empty response".into());
    }
    Ok(out)
}

/// Retries while the freshly started core finishes binding its inbounds.
pub fn retry<T>(mut f: impl FnMut() -> Result<T, String>) -> Result<T, String> {
    let mut last = String::new();
    for _ in 0..30 {
        match f() {
            Ok(v) => return Ok(v),
            Err(e) => last = e,
        }
        thread::sleep(Duration::from_millis(200));
    }
    Err(last)
}

pub fn b64(input: &str) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = input.as_bytes();
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// E2E tests start real cores on "free" ports; run them one at a time so two tests
/// never race for the same port between `free_port()` and the core binding it.
pub fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|p| p.into_inner())
}
