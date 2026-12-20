//! `scan_clean_ips` and `clean_ip_apply` (app/scanner.rs). Loopback only: the "edge" is a local
//! TCP listener plus a local HTTP server that answers `/cdn-cgi/trace` like Cloudflare.
mod common;

use common::core_harness::{cleanup, import_links, open_core, state};
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpListener;

/// A local `/cdn-cgi/trace` that answers every request with `colo=TST`.
fn trace_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let body = "fl=1\nip=127.0.0.1\ncolo=TST\n";
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    port
}

#[test]
fn scan_finds_a_working_edge_with_its_colo() {
    let (mut core, dir) = open_core();
    let edge = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = edge.local_addr().unwrap().port();
    let trace = trace_server();
    let reply = core
        .call("scan_clean_ips", &json!({"ranges": "127.0.0.1/32", "port": port, "trace_port": trace, "timeout_ms": 1000}))
        .unwrap();
    assert_eq!(reply["tested"], json!(1), "{reply}");
    assert_eq!(reply["ok"], json!(1));
    let first = &reply["results"][0];
    assert_eq!(first["ip"], json!("127.0.0.1"));
    assert_eq!(first["colo"], json!("TST"));
    assert!(first["ms"].as_u64().unwrap() >= 1);
    drop(edge);
    cleanup(&dir);
}

#[test]
fn scan_leaves_out_closed_ports_and_ips_that_are_no_edge() {
    let (mut core, dir) = open_core();
    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let reply = core.call("scan_clean_ips", &json!({"ranges": "127.0.0.1", "port": closed, "trace": false})).unwrap();
    assert_eq!(reply["ok"], json!(0), "{reply}");
    assert_eq!(reply["results"], json!([]));

    // TCP answers but the trace does not: not a working edge.
    let edge = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = edge.local_addr().unwrap().port();
    let reply = core.call("scan_clean_ips", &json!({"ranges": "127.0.0.1", "port": port, "trace_port": closed, "timeout_ms": 500})).unwrap();
    assert_eq!(reply["ok"], json!(0), "{reply}");

    // Without the trace an open port is enough.
    let reply = core.call("scan_clean_ips", &json!({"ranges": "127.0.0.1", "port": port, "trace": false})).unwrap();
    assert_eq!(reply["ok"], json!(1), "{reply}");
    assert_eq!(reply["results"][0]["colo"], json!(""));

    assert_eq!(core.call("scan_clean_ips", &json!({"ranges": "not a range\n::1/128"})).unwrap_err(), "no valid IPv4 range to scan");
    cleanup(&dir);
}

#[test]
fn applying_a_clean_ip_keeps_the_domain_as_sni_and_host() {
    let (mut core, dir) = open_core();
    let link = "vless://b1a2c3d4-1111-2222-3333-444455556666@cdn.example.com:443?encryption=none&security=tls&type=ws&path=%2Fws#CDN";
    let ids = import_links(&mut core, &[link]);
    core.call("clean_ip_apply", &json!({"id": ids[0], "ip": "104.16.1.2"})).unwrap();
    let st = state(&mut core);
    let profile = st["groups"].as_array().unwrap().iter().flat_map(|g| g["profiles"].as_array().cloned().unwrap_or_default()).find(|p| p["id"] == json!(ids[0])).unwrap();
    assert_eq!(profile["address"], json!("104.16.1.2"), "{profile}");
    assert_eq!(profile["data"]["sni"], json!("cdn.example.com"));
    assert_eq!(profile["data"]["host"], json!("cdn.example.com"));
    let new_link = profile["link"].as_str().unwrap();
    assert!(new_link.contains("@104.16.1.2:443"), "{new_link}");
    assert!(new_link.contains("sni=cdn.example.com"), "{new_link}");

    assert_eq!(core.call("clean_ip_apply", &json!({"id": ids[0], "ip": "nope"})).unwrap_err(), "invalid IP address");
    assert_eq!(core.call("clean_ip_apply", &json!({"id": "missing", "ip": "1.1.1.1"})).unwrap_err(), "profile not found");
    cleanup(&dir);
}
