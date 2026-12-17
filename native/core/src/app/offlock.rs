//! RPCs that wait on the network run their I/O outside the global core lock.
//!
//! The FFI layer (`lib.rs::v2_call`) keeps every RPC behind one `Mutex<Core>`. A slow method
//! (ping all, subscription refresh, a 120 s geo download, the MTU search) used to hold that lock the whole
//! time, so every other call — including the UI's synchronous ones on the main thread —
//! waited and the app froze. Such methods are now split in three:
//!
//! 1. [`Core::plan`] — under the lock: validate args and copy out what the I/O needs.
//! 2. [`Job::run`] — no lock: the network work.
//! 3. [`Core::finish`] — under the lock again: store results and return the new state.
//!
//! `Core::call` runs the three back to back, so RPC tests exercise the same code as the app.

use super::*;

/// What `plan` decided for a method.
pub(crate) enum Plan {
    /// Not split: run `dispatch` under the lock as before.
    Normal,
    /// Already answered while planning (nothing slow to do).
    Done(Value),
    /// Slow work to run without the lock, then hand to `finish`.
    Job(Job),
}

pub(crate) enum Job {
    Ping { targets: Vec<PingTarget>, prefer_ipv6: bool },
    /// `pick_best`: the same probes as "Ping all", then the lowest ping becomes the selection.
    PickBest { targets: Vec<PingTarget>, prefer_ipv6: bool },
    Groups { fetches: Vec<(String, String)>, agent: FetchAgent, all: bool },
    Geo(Vec<Result<GeoDownload, String>>),
    Scheduled { geo: Option<Vec<Result<GeoDownload, String>>>, groups: Option<Vec<(String, String)>>, agent: FetchAgent },
    /// `optimize_mtu`, or the same search after `mark_connected` (`on_connect`: answer with plain state).
    Mtu { probe: MtuProbe, on_connect: bool },
    /// `clash_*`: loopback HTTP to the running core's Clash API (`clash_delay` waits up to 4 s).
    Clash(super::clash::ClashCall),
    /// `reload_routing`: `sing-box check`, then SIGHUP and (TUN) up to 3 s waiting for the supervisor.
    Reload(ReloadJob),
    /// `scan_clean_ips`: TCP + trace probes of sampled CDN edge IPs (app/scanner.rs).
    Scan(super::scanner::ScanJob),
    /// `find_fragment`: TLS handshakes with each fragment candidate (app/fragment.rs).
    Fragment(super::fragment::FragmentJob),
}

pub(crate) enum Done {
    Ping(Vec<(String, i64)>),
    PickBest(Vec<(String, i64)>),
    Groups { results: Vec<(String, Result<GroupFetch, String>)>, all: bool },
    Geo(Result<(), String>),
    Scheduled { geo: Option<Result<(), String>>, groups: Option<Vec<(String, Result<GroupFetch, String>)>> },
    Mtu { best: Option<usize>, on_connect: bool },
    Clash(Result<Value, String>),
    Reload(Result<(), String>),
    Scan(Value),
    Fragment(Value),
}

/// At most this many TCP/ICMP probes run at once.
const PING_PARALLEL: usize = 16;

fn ping_all(targets: &[PingTarget], prefer_ipv6: bool) -> Vec<(String, i64)> {
    let mut out = Vec::with_capacity(targets.len());
    for chunk in targets.chunks(PING_PARALLEL) {
        thread::scope(|scope| {
            let handles: Vec<_> = chunk.iter().map(|t| scope.spawn(move || (t.id.clone(), t.probe(prefer_ipv6)))).collect();
            out.extend(handles.into_iter().filter_map(|h| h.join().ok()));
        });
    }
    out
}

fn fetch_all(fetches: &[(String, String)], agent: &FetchAgent) -> Vec<(String, Result<GroupFetch, String>)> {
    fetches.iter().map(|(id, url)| (id.clone(), fetch_group(url, agent))).collect()
}

fn download_all(items: &[Result<GeoDownload, String>]) -> Result<(), String> {
    let mut last_err = None;
    for item in items {
        if let Err(err) = item.as_ref().map_err(|e| e.clone()).and_then(|d| download_geo_file(&d.url, &d.path)) {
            last_err = Some(err);
        }
    }
    last_err.map_or(Ok(()), Err)
}

impl Job {
    /// The slow part. Must not touch `Core`.
    pub(crate) fn run(self) -> Done {
        match self {
            Job::Ping { targets, prefer_ipv6 } => Done::Ping(ping_all(&targets, prefer_ipv6)),
            Job::PickBest { targets, prefer_ipv6 } => Done::PickBest(ping_all(&targets, prefer_ipv6)),
            Job::Groups { fetches, agent, all } => Done::Groups { results: fetch_all(&fetches, &agent), all },
            Job::Geo(items) => Done::Geo(download_all(&items)),
            Job::Scheduled { geo, groups, agent } => Done::Scheduled {
                geo: geo.map(|items| download_all(&items)),
                groups: groups.map(|fetches| fetch_all(&fetches, &agent)),
            },
            Job::Mtu { probe, on_connect } => Done::Mtu { best: run_mtu_probe(&probe), on_connect },
            Job::Clash(call) => Done::Clash(call.run()),
            Job::Reload(job) => Done::Reload(job.run()),
            Job::Scan(job) => Done::Scan(job.run()),
            Job::Fragment(job) => Done::Fragment(job.run()),
        }
    }
}

impl Core {
    pub(crate) fn plan(&mut self, method: &str, args: &Value) -> Result<Plan, String> {
        match method {
            "ping" if !args["throughput"].as_bool().unwrap_or(false) => {
                let ids: Vec<String> = if let Some(group) = args["group_id"].as_str() {
                    self.groups
                        .iter()
                        .find(|g| g["id"].as_str() == Some(group))
                        .and_then(|g| g["profiles"].as_array())
                        .map(|a| a.iter().filter_map(|p| p["id"].as_str().map(str::to_string)).collect())
                        .unwrap_or_default()
                } else if let Some(id) = args["id"].as_str() {
                    vec![id.to_string()]
                } else {
                    self.groups
                        .iter()
                        .flat_map(|g| g["profiles"].as_array())
                        .flat_map(|a| a.iter().filter_map(|p| p["id"].as_str().map(str::to_string)))
                        .collect()
                };
                let targets = ids.iter().filter_map(|id| self.ping_target(id)).collect();
                let prefer_ipv6 = self.settings["prefer_ipv6"].as_bool().unwrap_or(false);
                Ok(Plan::Job(Job::Ping { targets, prefer_ipv6 }))
            }
            // Android runs it on every connect with "Auto connect to best server": its pings held
            // the core lock (UI, tile, widget and notification waited) for seconds.
            "pick_best" => {
                let ids = self.pick_best_ids();
                if ids.is_empty() {
                    return Err("no profile".into());
                }
                let targets = ids.iter().filter_map(|id| self.ping_target(id)).collect();
                let prefer_ipv6 = self.settings["prefer_ipv6"].as_bool().unwrap_or(false);
                Ok(Plan::Job(Job::PickBest { targets, prefer_ipv6 }))
            }
            "update_group" => {
                let id = args["id"].as_str().unwrap_or("");
                let (fetches, all) = if id.is_empty() {
                    (self.remote_group_urls()?, true)
                } else {
                    (vec![(id.to_string(), self.group_update_url(id)?)], false)
                };
                Ok(Plan::Job(Job::Groups { fetches, agent: self.fetch_agent(), all }))
            }
            "update_geo_asset" => {
                let name = args["name"].as_str().unwrap_or("");
                Ok(Plan::Job(Job::Geo(vec![Ok(self.geo_download(name)?)])))
            }
            "update_all_geo_assets" => {
                let items = self.catalog_geo().iter().filter_map(|a| a["name"].as_str()).map(|n| self.geo_download(n)).collect();
                Ok(Plan::Job(Job::Geo(items)))
            }
            "reload_routing" => Ok(Plan::Job(Job::Reload(self.reload_plan()?))),
            "scan_clean_ips" => Ok(Plan::Job(Job::Scan(self.scan_plan(args)?))),
            "find_fragment" => Ok(Plan::Job(Job::Fragment(self.fragment_plan(args)?))),
            "optimize_mtu" => Ok(Plan::Job(Job::Mtu { probe: self.mtu_probe(), on_connect: false })),
            "clash_status" | "clash_select" | "clash_close" | "clash_delay" => Ok(Plan::Job(Job::Clash(self.clash_call(method, args)?))),
            "mark_connected" if self.mtu_on_connect() => {
                self.dispatch(method, args)?;
                Ok(Plan::Job(Job::Mtu { probe: self.mtu_probe(), on_connect: true }))
            }
            "tick" => {
                if self.tick()? {
                    if let Some(job) = self.scheduled_job() {
                        return Ok(Plan::Job(job));
                    }
                }
                Ok(Plan::Done(self.state()))
            }
            _ => Ok(Plan::Normal),
        }
    }

    pub(crate) fn finish(&mut self, done: Done) -> Result<Value, String> {
        match done {
            // Nothing to store: the Clash API answer is the result.
            Done::Clash(result) => return result,
            Done::Scan(result) | Done::Fragment(result) => return Ok(result),
            Done::Ping(results) => {
                for (id, ms) in results {
                    self.set_ping(&id, ms);
                }
                self.save();
            }
            Done::PickBest(results) => {
                for (id, ms) in results {
                    self.set_ping(&id, ms);
                }
                let id = self.pick_best_profile(false)?;
                self.settings["selected_id"] = json!(id);
                self.save();
                return Ok(json!({"id": id}));
            }
            Done::Groups { results, all } => {
                if all {
                    self.apply_group_results(results)?;
                } else {
                    for (id, fetched) in results {
                        self.apply_group_fetch(&id, &fetched?)?;
                    }
                }
            }
            Done::Geo(result) => result?,
            Done::Reload(result) => result?,
            // After connect a failed search just keeps the MTU; the explicit test reports it.
            Done::Mtu { best: None, on_connect } => {
                if !on_connect {
                    return Err(ERR_MTU_NO_ANSWER.into());
                }
            }
            Done::Mtu { best: Some(best), on_connect } => {
                let result = self.store_mtu(best);
                if !on_connect {
                    return Ok(json!({"result": result, "state": self.state()}));
                }
            }
            Done::Scheduled { geo, groups } => {
                self.scheduler_busy = false;
                if let Some(Ok(())) = geo {
                    self.settings["geo_last_auto_update"] = json!(now());
                    self.save();
                }
                if let Some(results) = groups {
                    let _ = self.apply_group_results(results);
                }
            }
        }
        Ok(self.state())
    }

    /// Geo / subscription auto-updates that are due. Marks them busy so overlapping ticks
    /// don't start a second download while the first runs outside the lock.
    fn scheduled_job(&mut self) -> Option<Job> {
        if self.scheduler_busy {
            return None;
        }
        let geo_due = self.geo_auto_enabled()
            && Self::scheduler_due(
                self.settings["geo_last_auto_update"].as_u64().unwrap_or(0),
                self.settings["geo_auto_interval_hours"].as_u64().unwrap_or(24),
            );
        let groups_due = self.settings["sub_auto_update"].as_bool().unwrap_or(false)
            && Self::scheduler_due(
                self.settings["sub_last_auto_update"].as_u64().unwrap_or(0),
                self.settings["sub_auto_interval_hours"].as_u64().unwrap_or(24),
            );
        let geo = geo_due.then(|| self.catalog_geo().iter().filter_map(|a| a["name"].as_str()).map(|n| self.geo_download(n)).collect());
        let groups = if groups_due { self.remote_group_urls().ok() } else { None };
        if geo.is_none() && groups.is_none() {
            return None;
        }
        self.scheduler_busy = true;
        Some(Job::Scheduled { geo, groups, agent: self.fetch_agent() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn ping_all_runs_in_parallel_and_keeps_ids() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut targets: Vec<PingTarget> = (0..40)
            .map(|i| PingTarget { id: format!("p{i}"), host: "127.0.0.1".into(), port, openvpn: None })
            .collect();
        targets.push(PingTarget { id: "empty".into(), host: String::new(), port: 443, openvpn: None });
        let results = ping_all(&targets, false);
        assert_eq!(results.len(), 41);
        assert!(results.iter().filter(|(id, _)| id.starts_with('p')).all(|(_, ms)| *ms > 0));
        assert_eq!(results.iter().find(|(id, _)| id == "empty").map(|r| r.1), Some(0));
    }

    #[test]
    fn download_all_reports_plan_errors() {
        let items = vec![Err("unknown geo asset".to_string())];
        assert_eq!(download_all(&items), Err("unknown geo asset".into()));
        assert_eq!(download_all(&[]), Ok(()));
    }
}
