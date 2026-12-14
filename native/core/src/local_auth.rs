//! Credentials for the listeners the tunnel opens on 127.0.0.1: the sing-box Clash API, the xray
//! front, the Naive / OpenVPN helper `mixed` inbounds, the SSR and race SOCKS servers.
//!
//! On a phone every app shares loopback, and on a Mac every local process does. Without a secret
//! any of them could list the user's connections, switch the route to `direct`, or proxy through
//! the user's server around the per-app rules. The secret is random, kept in the data folder
//! (0600) so a running tunnel and a restarted app agree, and never leaves the device.

use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::OnceLock;

static SECRET: OnceLock<String> = OnceLock::new();

/// SOCKS user name of the local listeners; the password is [`secret`].
pub const SOCKS_USER: &str = "v2open";

fn random_hex() -> String {
    let mut bytes = [0u8; 24];
    let _ = getrandom::getrandom(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Loads (or creates) `local.secret` in the data folder. First call wins for the process.
pub fn init(data_dir: &Path) {
    SECRET.get_or_init(|| {
        let path = data_dir.join("local.secret");
        if let Ok(text) = fs::read_to_string(&path) {
            let text = text.trim().to_string();
            if text.len() >= 32 && text.chars().all(|c| c.is_ascii_hexdigit()) {
                return text;
            }
        }
        let secret = random_hex();
        let _ = write_private(&path, &secret);
        secret
    });
}

/// The secret (random for the process when [`init`] was never called).
pub fn secret() -> &'static str {
    SECRET.get_or_init(random_hex)
}

fn write_private(path: &Path, body: &str) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
        file.write_all(body.as_bytes())
    }
    #[cfg(not(unix))]
    {
        fs::write(path, body)
    }
}

/// `users` for a sing-box `mixed` / `socks` inbound.
pub fn singbox_users() -> serde_json::Value {
    serde_json::json!([{"username": SOCKS_USER, "password": secret()}])
}

/// Server side of the SOCKS5 greeting: only user/password (RFC 1929) with our credentials.
pub fn accept_socks5(stream: &mut TcpStream) -> std::io::Result<()> {
    let mut head = [0u8; 2];
    stream.read_exact(&mut head)?;
    if head[0] != 5 {
        return Err(invalid("not socks5"));
    }
    let mut methods = vec![0u8; head[1] as usize];
    stream.read_exact(&mut methods)?;
    if !methods.contains(&2) {
        stream.write_all(&[5, 0xff])?;
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "socks auth required"));
    }
    stream.write_all(&[5, 2])?;
    let mut ver = [0u8; 2];
    stream.read_exact(&mut ver)?;
    let mut user = vec![0u8; ver[1] as usize];
    stream.read_exact(&mut user)?;
    let mut len = [0u8; 1];
    stream.read_exact(&mut len)?;
    let mut pass = vec![0u8; len[0] as usize];
    stream.read_exact(&mut pass)?;
    if ver[0] != 1 || !same(&user, SOCKS_USER.as_bytes()) || !same(&pass, secret().as_bytes()) {
        stream.write_all(&[1, 1])?;
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "socks auth failed"));
    }
    stream.write_all(&[1, 0])
}

/// Client side: greets a local listener with our credentials.
pub fn greet_socks5(stream: &mut TcpStream) -> std::io::Result<()> {
    stream.write_all(&[5, 1, 2])?;
    let mut greet = [0u8; 2];
    stream.read_exact(&mut greet)?;
    if greet[1] != 2 {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "socks auth"));
    }
    let user = SOCKS_USER.as_bytes();
    let pass = secret().as_bytes();
    let mut msg = vec![1, user.len() as u8];
    msg.extend_from_slice(user);
    msg.push(pass.len() as u8);
    msg.extend_from_slice(pass);
    stream.write_all(&msg)?;
    let mut reply = [0u8; 2];
    stream.read_exact(&mut reply)?;
    if reply[1] != 0 {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "socks auth failed"));
    }
    Ok(())
}

/// Constant-time compare, so the password cannot be guessed byte by byte from timing.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn invalid(msg: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, msg.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn secret_is_long_hex_and_stable() {
        let a = secret();
        assert!(a.len() >= 32 && a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(a, secret());
    }

    #[test]
    fn socks_auth_accepts_our_credentials_only() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let mut results = Vec::new();
            for _ in 0..2 {
                let (mut sock, _) = listener.accept().unwrap();
                results.push(accept_socks5(&mut sock).is_ok());
            }
            results
        });
        let mut good = TcpStream::connect(("127.0.0.1", port)).unwrap();
        assert!(greet_socks5(&mut good).is_ok());
        // A client without credentials (another app on the phone) is turned away.
        let mut anon = TcpStream::connect(("127.0.0.1", port)).unwrap();
        anon.write_all(&[5, 1, 0]).unwrap();
        let mut reply = [0u8; 2];
        anon.read_exact(&mut reply).unwrap();
        assert_eq!(reply, [5, 0xff]);
        assert_eq!(server.join().unwrap(), vec![true, false]);
    }
}
