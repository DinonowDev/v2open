//! `tunnel_dropped` / `tunnel_health`: the auto-reconnect streak for a tunnel that runs outside the
//! core (Android's libbox). Same schedule as the Mac's `tick`: at once, then 5, 10, 20, 40 s, then
//! give up with "the tunnel stopped unexpectedly".
mod common;

use common::core_harness::{cleanup, import_links, open_core, state, SAMPLE_VLESS};
use serde_json::json;

#[test]
fn a_dropped_tunnel_reconnects_on_the_mac_schedule_then_gives_up() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    core.call("mark_connected", &json!({"id": ids[0]})).unwrap();

    // The tunnel was up: first try at once.
    let first = core.call("tunnel_dropped", &json!({"reason": "sing-box stopped"})).unwrap();
    assert_eq!(first["reconnect"], json!(true), "{first}");
    assert_eq!(first["try"], json!(1));
    assert_eq!(first["max"], json!(5));
    assert_eq!(first["delay_ms"], json!(0));
    let runtime = state(&mut core)["runtime"].clone();
    assert_eq!(runtime["connected"], json!(false));
    assert_eq!(runtime["phase"], json!("reconnecting"));
    assert!(runtime["error"].as_str().unwrap().starts_with("the tunnel stopped; reconnecting (1/5): sing-box stopped"), "{runtime}");

    // The try worked, then the tunnel died again within 2 min: the streak goes on.
    core.call("mark_connected", &json!({"id": ids[0]})).unwrap();
    let second = core.call("tunnel_dropped", &json!({})).unwrap();
    assert_eq!(second["try"], json!(2));
    assert_eq!(second["delay_ms"], json!(5000));

    // Failed tries (the tunnel never came up) keep counting with longer waits.
    for (try_no, delay) in [(3, 10_000), (4, 20_000), (5, 40_000)] {
        let next = core.call("tunnel_dropped", &json!({"reason": "start failed"})).unwrap();
        assert_eq!(next["reconnect"], json!(true), "{next}");
        assert_eq!(next["try"], json!(try_no));
        assert_eq!(next["delay_ms"], json!(delay));
    }

    let last = core.call("tunnel_dropped", &json!({"reason": "start failed"})).unwrap();
    assert_eq!(last["reconnect"], json!(false), "{last}");
    assert_eq!(last["error"], json!("the tunnel stopped unexpectedly: start failed"));
    let runtime = state(&mut core)["runtime"].clone();
    assert_eq!(runtime["phase"], json!("error"));
    cleanup(&dir);
}

#[test]
fn a_failed_first_connect_and_auto_reconnect_off_do_not_retry() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);

    // Never connected: a start error is not a drop.
    let reply = core.call("tunnel_dropped", &json!({"reason": "start failed"})).unwrap();
    assert_eq!(reply["reconnect"], json!(false), "{reply}");
    assert_eq!(state(&mut core)["runtime"]["phase"].as_str() == Some("reconnecting"), false);

    core.call("set", &json!({"key": "auto_reconnect", "value": false})).unwrap();
    core.call("mark_connected", &json!({"id": ids[0]})).unwrap();
    let reply = core.call("tunnel_dropped", &json!({})).unwrap();
    assert_eq!(reply["reconnect"], json!(false), "{reply}");
    assert_eq!(reply["error"], json!("the tunnel stopped unexpectedly"));
    cleanup(&dir);
}

#[test]
fn disconnect_ends_the_streak_and_health_reports_no_dead_helpers() {
    let (mut core, dir) = open_core();
    let ids = import_links(&mut core, &[SAMPLE_VLESS]);
    core.call("mark_connected", &json!({"id": ids[0]})).unwrap();
    assert_eq!(core.call("tunnel_dropped", &json!({})).unwrap()["try"], json!(1));
    core.call("disconnect", &json!({})).unwrap();
    // After Disconnect a later failure is a first connect again, not try 2.
    assert_eq!(core.call("tunnel_dropped", &json!({})).unwrap()["reconnect"], json!(false));

    let health = core.call("tunnel_health", &json!({})).unwrap();
    assert_eq!(health["helpers_alive"], json!(true), "{health}");
    assert_eq!(health["dead"], json!(""));
    cleanup(&dir);
}
