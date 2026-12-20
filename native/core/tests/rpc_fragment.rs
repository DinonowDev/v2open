//! `find_fragment` / `fragment_apply` (app/fragment.rs). Loopback only: a local "server" answers a
//! ClientHello with a TLS handshake byte, and a local "filter" drops any connection whose first
//! read already holds the whole SNI (what a DPI box matching the SNI does).
mod common;

use common::core_harness::{cleanup, import_links, open_core, state, SAMPLE_VLESS};
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpListener;

const SNI: &str = "cdn.example.com";

/// Reads one whole TLS record (5-byte header + length) and answers 0x16; with `filter`, a first
/// read that contains the full SNI gets the connection closed instead.
fn server(filter: bool) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let mut stream = stream;
                let mut got = Vec::new();
                let mut buf = [0u8; 4096];
                let Ok(n) = stream.read(&mut buf) else { return };
                got.extend_from_slice(&buf[..n]);
                if filter && got.windows(SNI.len()).any(|w| w == SNI.as_bytes()) {
                    return;
                }
                while got.len() < 5 || got.len() < 5 + u16::from_be_bytes([got[3], got[4]]) as usize {
                    match stream.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => got.extend_from_slice(&buf[..n]),
                    }
                }
                let _ = stream.write_all(&[0x16, 0x03, 0x03, 0x00, 0x00]);
            });
        }
    });
    port
}

#[test]
fn a_filter_on_the_sni_is_passed_by_fragmenting_the_hello() {
    let (mut core, dir) = open_core();
    let port = server(true);
    let reply = core.call("find_fragment", &json!({"host": "127.0.0.1", "port": port, "sni": SNI, "timeout_ms": 1500})).unwrap();
    assert_eq!(reply["baseline"]["ok"], json!(0), "{reply}");
    assert_eq!(reply["needed"], json!(true));
    assert_eq!(reply["sni"], json!(SNI));
    assert_eq!(reply["results"].as_array().unwrap().len(), 8);
    let best = &reply["best"];
    assert!(best["ok"].as_u64().unwrap() >= 1, "{reply}");

    // Apply turns fragment on with the winner.
    let st = core.call("fragment_apply", &json!({"packets": best["packets"], "length": best["length"], "interval": best["interval"]})).unwrap();
    assert_eq!(st["settings"]["fragment_enabled"], json!(true));
    assert_eq!(st["settings"]["fragment_length"], best["length"]);
    cleanup(&dir);
}

#[test]
fn an_open_network_needs_no_fragment() {
    let (mut core, dir) = open_core();
    let port = server(false);
    let reply = core.call("find_fragment", &json!({"host": "127.0.0.1", "port": port, "sni": SNI, "attempts": 1})).unwrap();
    assert_eq!(reply["baseline"]["ok"], json!(1), "{reply}");
    assert_eq!(reply["needed"], json!(false));
    cleanup(&dir);
}

#[test]
fn errors_for_non_tls_configs_and_bad_values() {
    let (mut core, dir) = open_core();
    let plain = "vless://b1a2c3d4-1111-2222-3333-444455556666@example.com:80?encryption=none&security=none&type=tcp#Plain";
    let ids = import_links(&mut core, &[plain, SAMPLE_VLESS]);
    assert_eq!(core.call("find_fragment", &json!({"id": ids[0]})).unwrap_err(), "fragment needs a TCP config with TLS or REALITY");
    assert_eq!(core.call("find_fragment", &json!({"id": "missing"})).unwrap_err(), "profile not found");
    assert_eq!(core.call("fragment_apply", &json!({"packets": "tlshello", "length": "x", "interval": "1-2"})).unwrap_err(), "invalid fragment value");
    assert_eq!(state(&mut core)["settings"]["fragment_enabled"], json!(false));
    cleanup(&dir);
}
