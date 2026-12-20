//! System notifications and sleep / wake, like the Mac's `ConnectionMonitor` and the
//! `willSleep` / `didWake` handlers in `V2OpenApp.swift`.
//!
//! [`Watcher::step`] is pure: it gets each tick's `runtime` (and, now and then, the core `state`)
//! and returns the notifications to show; the monitor thread in `lib.rs` shows them with
//! `tauri-plugin-notification`, also while the window is hidden in the tray. Texts come from the UI
//! in the current language with the tray labels (`set_tray_labels` → `notices`), English until then.
//!
//! Settings (same keys and defaults as the Mac):
//! - `notify_disconnect` — the tunnel went down without Disconnect (or a config switch) from us;
//! - `notify_errors` — `phase` is `error` / `killswitch` with a new `error`;
//! - `notify_subscription` — a subscription expired, expires in ≤ 3 days, or used ≥ 90 % of its data
//!   (each once; the keys sent are kept in `notices-sent.json` in the data folder);
//! - `stop_on_sleep` / `reconnect_after_wake` — the desktop has no sleep hook here, so a wake is a
//!   wall-clock jump between two monitor ticks ([`woke`]); then a stale tunnel is stopped and, with
//!   `reconnect_after_wake`, connected again.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// A notification to show: `key` identifies it (dedupe), `title` / `body` are final text.
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub key: String,
    pub title: String,
    pub body: String,
}

/// Localized templates from the UI, keyed like the locale files (`notifyDisconnectedTitle`, …).
static TEXTS: Mutex<Option<Value>> = Mutex::new(None);

pub fn set_texts(texts: &Value) {
    if texts.is_object() {
        *TEXTS.lock().unwrap_or_else(|e| e.into_inner()) = Some(texts.clone());
    }
}

fn english(key: &str) -> &'static str {
    match key {
        "notifyDisconnectedTitle" => "Disconnected",
        "notifyDisconnectedBody" => "V2Open lost the tunnel connection.",
        "notifyErrorTitle" => "Connection problem",
        "notifyErrorBody" => "{error}",
        "notifyExpireTitle" => "Subscription expiring",
        "notifyExpireBody" => "{name} expires in {days} days.",
        "notifyExpiredTitle" => "Subscription expired",
        "notifyExpiredBody" => "{name} has expired.",
        "notifyQuotaTitle" => "Data nearly used",
        "notifyQuotaBody" => "{name} has used {percent}% of its quota.",
        "remoteGroup" => "Subscription",
        _ => "",
    }
}

/// Template `key` in the UI's language with `{var}` filled in.
fn text(texts: &Value, key: &str, vars: &[(&str, String)]) -> String {
    let mut out = texts[key].as_str().filter(|s| !s.is_empty()).unwrap_or_else(|| english(key)).to_string();
    for (name, value) in vars {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

fn flag(settings: &Value, key: &str, default: bool) -> bool {
    settings[key].as_bool().unwrap_or(default)
}

fn uint(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)).or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).unwrap_or(0)
}

/// Whether the machine slept between two ticks: the wall clock moved much more than the monitor
/// slept (a suspended process does not run its sleep, but the clock keeps going).
pub fn woke(expected_ms: u64, elapsed_ms: u64) -> bool {
    elapsed_ms > expected_ms + 20_000
}

#[derive(Default)]
pub struct Watcher {
    was_connected: bool,
    user_stop: bool,
    last_error: String,
    sent: Vec<String>,
    sent_file: Option<PathBuf>,
}

impl Watcher {
    pub fn new(data_dir: Option<&Path>) -> Self {
        let sent_file = data_dir.map(|d| d.join("notices-sent.json"));
        let sent = sent_file
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
            .unwrap_or_default();
        Watcher { sent, sent_file, ..Default::default() }
    }

    /// Disconnect, a config switch or a wake-up stop from V2Open itself: the next drop is expected.
    pub fn user_stop(&mut self) {
        self.user_stop = true;
    }

    /// Connection notifications for this tick's `runtime`.
    pub fn step(&mut self, runtime: &Value, settings: &Value) -> Vec<Note> {
        let texts = TEXTS.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or(Value::Null);
        self.step_with(runtime, settings, &texts)
    }

    fn step_with(&mut self, runtime: &Value, settings: &Value, texts: &Value) -> Vec<Note> {
        let mut notes = Vec::new();
        let connected = runtime["connected"].as_bool().unwrap_or(false);
        let phase = runtime["phase"].as_str().unwrap_or("");
        let error = runtime["error"].as_str().unwrap_or("").trim().to_string();
        if self.was_connected && !connected {
            if self.user_stop {
                self.user_stop = false;
            } else if flag(settings, "notify_disconnect", true) {
                notes.push(Note {
                    key: "disconnect".into(),
                    title: text(texts, "notifyDisconnectedTitle", &[]),
                    body: text(texts, "notifyDisconnectedBody", &[]),
                });
            }
        }
        if connected {
            self.user_stop = false;
        }
        self.was_connected = connected;
        if flag(settings, "notify_errors", true) && !error.is_empty() && matches!(phase, "error" | "killswitch") && error != self.last_error {
            self.last_error = error.clone();
            notes.push(Note {
                key: format!("error:{error}"),
                title: text(texts, "notifyErrorTitle", &[]),
                body: text(texts, "notifyErrorBody", &[("error", error.clone())]),
            });
        }
        if error.is_empty() {
            self.last_error.clear();
        }
        notes
    }

    /// Subscription warnings for the core `state` (`settings`, `groups`) at unix time `now`.
    pub fn subscriptions(&mut self, state: &Value, now: u64) -> Vec<Note> {
        let texts = TEXTS.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or(Value::Null);
        self.subscriptions_with(state, now, &texts)
    }

    fn subscriptions_with(&mut self, state: &Value, now: u64, texts: &Value) -> Vec<Note> {
        if !flag(&state["settings"], "notify_subscription", true) {
            return Vec::new();
        }
        let mut notes = Vec::new();
        for group in state["groups"].as_array().into_iter().flatten() {
            if group["url"].as_str().unwrap_or("").trim().is_empty() {
                continue;
            }
            let gid = group["id"].as_str().unwrap_or("");
            let name = group["name"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| text(texts, "remoteGroup", &[]));
            let expire = uint(&group["expire"]);
            if expire > 0 {
                if expire <= now {
                    self.push_once(&mut notes, format!("exp:{gid}"), text(texts, "notifyExpiredTitle", &[]), text(texts, "notifyExpiredBody", &[("name", name.clone())]));
                } else {
                    let days = (expire - now) / 86_400;
                    if days <= 3 {
                        self.push_once(
                            &mut notes,
                            format!("soon:{gid}:{days}"),
                            text(texts, "notifyExpireTitle", &[]),
                            text(texts, "notifyExpireBody", &[("name", name.clone()), ("days", days.to_string())]),
                        );
                    }
                }
            }
            let total = uint(&group["total"]);
            if total > 0 {
                let used = uint(&group["upload"]).saturating_add(uint(&group["download"]));
                let percent = (used.saturating_mul(100) / total).min(100);
                if percent >= 90 {
                    self.push_once(
                        &mut notes,
                        format!("quota:{gid}:{}", percent / 10),
                        text(texts, "notifyQuotaTitle", &[]),
                        text(texts, "notifyQuotaBody", &[("name", name.clone()), ("percent", percent.to_string())]),
                    );
                }
            }
        }
        if !notes.is_empty() {
            if self.sent.len() > 200 {
                self.sent.drain(..self.sent.len() - 120);
            }
            if let Some(file) = &self.sent_file {
                let _ = std::fs::write(file, json!(self.sent).to_string());
            }
        }
        notes
    }

    fn push_once(&mut self, notes: &mut Vec<Note>, key: String, title: String, body: String) {
        if !self.sent.contains(&key) {
            self.sent.push(key.clone());
            notes.push(Note { key, title, body });
        }
    }
}

/// What to do after a wake-up (Mac `willSleep` / `didWake`): `(stop, connect)`.
pub fn wake_actions(settings: &Value, connected: bool) -> (bool, bool) {
    let stop = connected && flag(settings, "stop_on_sleep", true);
    let connect = flag(settings, "reconnect_after_wake", false) && (stop || !connected);
    (stop, connect)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rt(connected: bool, phase: &str, error: &str) -> Value {
        json!({"connected": connected, "phase": phase, "error": error})
    }

    #[test]
    fn unexpected_drop_notifies_but_our_disconnect_does_not() {
        let mut w = Watcher::default();
        let on = json!({});
        assert!(w.step_with(&rt(true, "connected", ""), &on, &Value::Null).is_empty());
        let notes = w.step_with(&rt(false, "idle", ""), &on, &Value::Null);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].title, "Disconnected");

        w.step_with(&rt(true, "connected", ""), &on, &Value::Null);
        w.user_stop();
        assert!(w.step_with(&rt(false, "idle", ""), &on, &Value::Null).is_empty());
        // The flag is used once: the next drop notifies again.
        w.step_with(&rt(true, "connected", ""), &on, &Value::Null);
        assert_eq!(w.step_with(&rt(false, "reconnecting", ""), &on, &Value::Null).len(), 1);
    }

    #[test]
    fn settings_turn_notifications_off() {
        let mut w = Watcher::default();
        let off = json!({"notify_disconnect": false, "notify_errors": false});
        w.step_with(&rt(true, "connected", ""), &off, &Value::Null);
        assert!(w.step_with(&rt(false, "error", "boom"), &off, &Value::Null).is_empty());
    }

    #[test]
    fn an_error_is_sent_once_until_it_clears() {
        let mut w = Watcher::default();
        let texts = json!({"notifyErrorTitle": "مشکل اتصال", "notifyErrorBody": "خطا: {error}"});
        let first = w.step_with(&rt(false, "error", "sing-box exited"), &json!({}), &texts);
        assert_eq!(first, vec![Note { key: "error:sing-box exited".into(), title: "مشکل اتصال".into(), body: "خطا: sing-box exited".into() }]);
        assert!(w.step_with(&rt(false, "error", "sing-box exited"), &json!({}), &texts).is_empty());
        w.step_with(&rt(false, "idle", ""), &json!({}), &texts);
        assert_eq!(w.step_with(&rt(false, "killswitch", "sing-box exited"), &json!({}), &texts).len(), 1);
        // Errors outside error / killswitch (e.g. a failed ping) are not connection problems.
        assert!(w.step_with(&rt(false, "idle", "other"), &json!({}), &texts).is_empty());
    }

    #[test]
    fn subscription_expiry_and_quota_warn_once_and_persist() {
        let dir = std::env::temp_dir().join(format!("v2open-notify-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let now = 1_800_000_000u64;
        let state = json!({"settings": {}, "groups": [
            {"id": "a", "name": "Work", "url": "https://example.com/a", "expire": now + 2 * 86_400 + 60},
            {"id": "b", "name": "", "url": "https://example.com/b", "expire": now - 1, "total": 100, "upload": 40, "download": 55},
            {"id": "c", "name": "Local", "url": "", "expire": now - 1},
        ]});
        let mut w = Watcher::new(Some(&dir));
        let notes = w.subscriptions_with(&state, now, &Value::Null);
        let bodies: Vec<&str> = notes.iter().map(|n| n.body.as_str()).collect();
        assert_eq!(bodies, vec!["Work expires in 2 days.", "Subscription has expired.", "Subscription has used 95% of its quota."]);
        assert!(w.subscriptions_with(&state, now, &Value::Null).is_empty());
        // A restart remembers what was sent.
        assert!(Watcher::new(Some(&dir)).subscriptions_with(&state, now, &Value::Null).is_empty());
        let off = json!({"settings": {"notify_subscription": false}, "groups": state["groups"]});
        assert!(Watcher::default().subscriptions_with(&off, now, &Value::Null).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wake_detection_and_actions() {
        assert!(!woke(4_000, 4_900));
        assert!(woke(1_000, 60_000));
        assert_eq!(wake_actions(&json!({}), true), (true, false));
        assert_eq!(wake_actions(&json!({"reconnect_after_wake": true}), true), (true, true));
        assert_eq!(wake_actions(&json!({"reconnect_after_wake": true}), false), (false, true));
        assert_eq!(wake_actions(&json!({"stop_on_sleep": false, "reconnect_after_wake": true}), true), (false, false));
        assert_eq!(wake_actions(&json!({}), false), (false, false));
    }
}
