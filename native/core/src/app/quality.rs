//! Connection quality history per server: how often its pings answer, how fast (a moving average),
//! how often a connect works and how often the tunnel dropped. Kept in `quality.json` next to the
//! library, keyed by `protocol|address|port` (not the config id: a subscription refresh can give a
//! config a new id, and two configs on one server share its quality). Smart Connect and "Auto
//! connect to best server" weigh live pings with it, so a server that answers fast but keeps failing
//! loses to a slightly slower one that works.
use serde_json::{json, Map, Value};
use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::{node_data, now, Core};

/// Past this many ping samples (ok + failed) both counts are halved, so recent results weigh more.
const DECAY_AT: u32 = 40;
/// Most servers kept; the ones seen longest ago go first.
const MAX_ENTRIES: usize = 3000;
/// Fewest samples before a reliability is shown or used.
const MIN_SAMPLES: u32 = 3;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Stat {
    pub ok: u32,
    pub fail: u32,
    /// Moving average of the answered pings, ms (0: none yet).
    pub ema: f64,
    pub last_ok: u64,
    pub last_fail: u64,
    pub connects: u32,
    pub connect_fails: u32,
    pub drops: u32,
    pub seen: u64,
}

impl Stat {
    fn from_json(v: &Value) -> Self {
        let n = |k: &str| v[k].as_u64().unwrap_or(0);
        Self {
            ok: n("ok") as u32,
            fail: n("fail") as u32,
            ema: v["ema"].as_f64().unwrap_or(0.0),
            last_ok: n("last_ok"),
            last_fail: n("last_fail"),
            connects: n("connects") as u32,
            connect_fails: n("connect_fails") as u32,
            drops: n("drops") as u32,
            seen: n("seen"),
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "ok": self.ok, "fail": self.fail, "ema": (self.ema * 10.0).round() / 10.0,
            "last_ok": self.last_ok, "last_fail": self.last_fail,
            "connects": self.connects, "connect_fails": self.connect_fails, "drops": self.drops,
            "seen": self.seen,
        })
    }

    fn decay(&mut self) {
        if self.ok + self.fail > DECAY_AT {
            self.ok = (self.ok + 1) / 2;
            self.fail /= 2;
        }
        let sessions = self.connects + self.connect_fails + self.drops;
        if sessions > DECAY_AT {
            self.connects = (self.connects + 1) / 2;
            self.connect_fails /= 2;
            self.drops /= 2;
        }
    }

    pub fn record_ping(&mut self, ms: i64, at: u64) {
        self.seen = at;
        if ms > 0 {
            self.ok += 1;
            self.last_ok = at;
            self.ema = if self.ema <= 0.0 { ms as f64 } else { self.ema * 0.7 + ms as f64 * 0.3 };
        } else {
            self.fail += 1;
            self.last_fail = at;
        }
        self.decay();
    }

    /// 0.0–1.0, or None with too few samples. Pings weigh 60 %, connect/drop history 40 % (when there is any).
    pub fn reliability(&self) -> Option<f64> {
        let pings = self.ok + self.fail;
        let sessions = self.connects + self.connect_fails + self.drops;
        let ping_rate = (pings >= MIN_SAMPLES).then(|| self.ok as f64 / pings as f64);
        let session_rate = (sessions > 0).then(|| self.connects as f64 / sessions as f64);
        match (ping_rate, session_rate) {
            (Some(p), Some(s)) => Some(p * 0.6 + s * 0.4),
            (Some(p), None) => Some(p),
            (None, Some(s)) if sessions >= MIN_SAMPLES => Some(s),
            _ => None,
        }
    }

    /// A live ping weighed with the history: an unreliable server's ping counts up to 3× longer.
    pub fn adjusted_ping(&self, ping: i64) -> i64 {
        if ping <= 0 {
            return ping;
        }
        match self.reliability() {
            Some(r) => (ping as f64 * (1.0 + 2.0 * (1.0 - r))).round() as i64,
            None => ping,
        }
    }
}

/// `protocol|address|port` of a stored profile (empty for subscription placeholders and configs with no server).
pub(crate) fn server_key(profile: &Value) -> String {
    let data = node_data(profile);
    let protocol = data["protocol"].as_str().unwrap_or("");
    let address = data["address"].as_str().unwrap_or("").trim().to_ascii_lowercase();
    if protocol.is_empty() || protocol == "subscription" || address.is_empty() {
        return String::new();
    }
    let port = data["port"].as_u64().or_else(|| data["port"].as_str().and_then(|p| p.parse().ok())).unwrap_or(0);
    format!("{protocol}|{address}|{port}")
}

pub(crate) struct Store {
    path: PathBuf,
    stats: HashMap<String, Stat>,
    dirty: Cell<bool>,
}

impl Store {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("quality.json");
        let mut stats = HashMap::new();
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text) {
                for (key, value) in map {
                    stats.insert(key, Stat::from_json(&value));
                }
            }
        }
        Self { path, stats, dirty: Cell::new(false) }
    }

    pub fn get(&self, key: &str) -> Option<&Stat> {
        self.stats.get(key)
    }

    fn entry(&mut self, key: &str) -> Option<&mut Stat> {
        if key.is_empty() {
            return None;
        }
        self.dirty.set(true);
        if !self.stats.contains_key(key) && self.stats.len() >= MAX_ENTRIES {
            if let Some(oldest) = self.stats.iter().min_by_key(|(_, s)| s.seen).map(|(k, _)| k.clone()) {
                self.stats.remove(&oldest);
            }
        }
        Some(self.stats.entry(key.to_string()).or_default())
    }

    pub fn record_ping(&mut self, key: &str, ms: i64) {
        let at = now();
        if let Some(stat) = self.entry(key) {
            stat.record_ping(ms, at);
        }
    }

    pub fn record_session(&mut self, key: &str, event: &str) {
        let at = now();
        if let Some(stat) = self.entry(key) {
            stat.seen = at;
            match event {
                "connect" => {
                    stat.connects += 1;
                    stat.last_ok = at;
                }
                "connect_fail" => {
                    stat.connect_fails += 1;
                    stat.last_fail = at;
                }
                _ => {
                    stat.drops += 1;
                    stat.last_fail = at;
                }
            }
            stat.decay();
        }
    }

    pub fn clear(&mut self) {
        self.stats.clear();
        self.dirty.set(true);
        self.flush();
    }

    /// Writes `quality.json` if anything changed since the last write.
    pub fn flush(&self) {
        if !self.dirty.replace(false) {
            return;
        }
        let map: Map<String, Value> = self.stats.iter().map(|(k, s)| (k.clone(), s.to_json())).collect();
        let _ = std::fs::write(&self.path, serde_json::to_string(&Value::Object(map)).unwrap_or_else(|_| "{}".into()));
    }
}

impl Core {
    fn quality_key(&self, id: &str) -> String {
        self.find_profile(id).map(|p| server_key(&p)).unwrap_or_default()
    }

    pub(super) fn quality_ping(&mut self, id: &str, ms: i64) {
        let key = self.quality_key(id);
        self.quality.record_ping(&key, ms);
    }

    /// `event`: `connect`, `connect_fail` or `drop`, for the config the tunnel runs (not Smart Connect's pool).
    pub(super) fn quality_session(&mut self, id: &str, event: &str) {
        let id = if id.is_empty() { self.settings["selected_id"].as_str().unwrap_or("").to_string() } else { id.to_string() };
        if self.runtime.smart || id.is_empty() {
            return;
        }
        let key = self.quality_key(&id);
        self.quality.record_session(&key, event);
        self.quality.flush();
    }

    /// Whether Smart Connect and "best server" weigh pings with the history (`smart_use_history`).
    pub(super) fn use_history(&self) -> bool {
        self.settings["smart_use_history"].as_bool().unwrap_or(true)
    }

    /// The ping Smart Connect sorts by: the live one, weighed with the server's history.
    pub(super) fn ranked_ping(&self, profile: &Value) -> i64 {
        let ping = profile["ping"].as_i64().unwrap_or(-1);
        if !self.use_history() {
            return ping;
        }
        let key = server_key(profile);
        self.quality.get(&key).map(|s| s.adjusted_ping(ping)).unwrap_or(ping)
    }

    /// Reliability in percent for the config rows (`profile.reliability`), or null.
    pub(super) fn reliability_of(&self, profile: &Value) -> Value {
        let key = server_key(profile);
        match self.quality.get(&key).and_then(|s| s.reliability()) {
            Some(r) => json!((r * 100.0).round() as i64),
            None => Value::Null,
        }
    }

    /// `quality {id}` → the server's history and its `reliability` (percent or null);
    /// errors "profile not found".
    pub(super) fn quality_info(&self, id: &str) -> Result<Value, String> {
        let profile = self.find_profile(id).ok_or("profile not found")?;
        let key = server_key(&profile);
        let stat = self.quality.get(&key).cloned().unwrap_or_default();
        let mut out = stat.to_json();
        out["server"] = json!(key);
        out["reliability"] = self.reliability_of(&profile);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reliability_needs_samples_and_mixes_pings_with_sessions() {
        let mut s = Stat::default();
        s.record_ping(100, 1);
        s.record_ping(-1, 2);
        assert_eq!(s.reliability(), None);
        s.record_ping(120, 3);
        s.record_ping(110, 4);
        assert_eq!(s.reliability(), Some(0.75));
        s.connects = 1;
        s.drops = 1;
        assert!((s.reliability().unwrap() - (0.75 * 0.6 + 0.5 * 0.4)).abs() < 1e-9);
    }

    #[test]
    fn ema_follows_answered_pings_only() {
        let mut s = Stat::default();
        s.record_ping(100, 1);
        s.record_ping(-1, 2);
        s.record_ping(200, 3);
        assert!((s.ema - 130.0).abs() < 1e-9, "{}", s.ema);
    }

    #[test]
    fn unreliable_servers_rank_behind_slightly_slower_reliable_ones() {
        let mut flaky = Stat::default();
        for i in 0..10 {
            flaky.record_ping(if i % 2 == 0 { 50 } else { -1 }, i);
        }
        let mut steady = Stat::default();
        for i in 0..10 {
            steady.record_ping(80, i);
        }
        assert!(flaky.adjusted_ping(50) > steady.adjusted_ping(80));
        assert_eq!(steady.adjusted_ping(80), 80);
        assert_eq!(flaky.adjusted_ping(-1), -1);
    }

    #[test]
    fn counters_decay_so_recent_results_weigh_more() {
        let mut s = Stat::default();
        for i in 0..41 {
            s.record_ping(-1, i);
        }
        assert!(s.fail <= DECAY_AT / 2 + 1, "{}", s.fail);
    }

    #[test]
    fn server_key_ignores_placeholders_and_case() {
        let p = json!({"id": "a", "protocol": "vless", "address": "Example.COM", "port": 443});
        assert_eq!(server_key(&p), "vless|example.com|443");
        assert_eq!(server_key(&json!({"protocol": "subscription", "address": "x"})), "");
        assert_eq!(server_key(&json!({"protocol": "vless", "address": "example.com", "port": "8443"})), "vless|example.com|8443");
    }
}
