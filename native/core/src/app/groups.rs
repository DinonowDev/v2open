//! Config groups: the Local group, subscriptions (fetch, refresh, url inference), clear/restore.

use super::*;

pub(crate) struct GroupFetch {
    pub(super) body: String,
    pub(super) info: String,
    pub(super) title: String,
    pub(super) announce: String,
    pub(super) moved_to: String,
    pub(super) refresh_hours: u64,
    pub(super) web_page: String,
    pub(super) support_url: String,
}

/// What a subscription fetch needs from settings, so it can run without the core lock.
#[derive(Clone)]
pub(crate) struct FetchAgent {
    pub(super) user_agent: String,
    pub(super) hwid: Option<String>,
}

pub(super) fn fetch_group(url: &str, agent: &FetchAgent) -> Result<GroupFetch, String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("group url must be http or https".into());
    }
    let mut req = ureq::get(url)
        .timeout(Duration::from_secs(30))
        .set("User-Agent", &agent.user_agent);
    if let Some(hwid) = &agent.hwid {
        req = req.set("X-HWID", hwid);
    }
    let response = req.call().map_err(|e| e.to_string())?;
    let info = response.header("subscription-userinfo").unwrap_or("").to_string();
    let title_hdr = response.header("profile-title").unwrap_or("").to_string();
    let disposition = response.header("content-disposition").unwrap_or("").to_string();
    let title = crate::parser::profile_title_from_headers(&title_hdr, &disposition, url);
    let announce = response.header("announce").unwrap_or("").to_string();
    let mut moved_to = response.header("moved-permanently-to").unwrap_or("").to_string();
    if moved_to.is_empty() {
        moved_to = response.header("Moved-Permanently-To").unwrap_or("").to_string();
    }
    let refresh_hours = response
        .header("profile-update-interval")
        .unwrap_or("")
        .trim()
        .parse::<u64>()
        .unwrap_or(0);
    let web_page = response.header("profile-web-page-url").unwrap_or("").to_string();
    let support_url = response.header("support-url").unwrap_or("").to_string();
    let body = response.into_string().map_err(|e| e.to_string())?;
    Ok(GroupFetch {
        body,
        info,
        title,
        announce,
        moved_to,
        refresh_hours,
        web_page,
        support_url,
    })
}

/// The group's profiles after a refresh. A config that is still there keeps its id (so the
/// selection, Smart Connect's pick and pinned rows survive a refresh, which runs at every app
/// launch), its ping and speed results and its lock; it is matched by link, then by protocol,
/// address, port and name (servers often rotate a UUID or path). Duplicate links are dropped.
pub(crate) fn refreshed_profiles(old: &[Value], nodes: Vec<Value>) -> Vec<Value> {
    let key = |p: &Value| {
        let s = |k: &str| p[k].as_str().map(str::to_string).unwrap_or_else(|| p[k].to_string());
        format!("{}|{}|{}|{}", s("protocol"), s("address"), s("port"), s("remark"))
    };
    let mut used = std::collections::HashSet::new();
    let mut out: Vec<Value> = Vec::new();
    for node in nodes {
        let mut profile = super::new_profile(node);
        let link = profile["link"].as_str().unwrap_or("").to_string();
        if !link.is_empty() && out.iter().any(|p| p["link"].as_str() == Some(link.as_str())) {
            continue;
        }
        let same = old
            .iter()
            .enumerate()
            .find(|(i, p)| !used.contains(i) && !link.is_empty() && p["link"].as_str() == Some(link.as_str()))
            .or_else(|| old.iter().enumerate().find(|(i, p)| !used.contains(i) && key(p) == key(&profile)));
        if let Some((i, prev)) = same {
            used.insert(i);
            for field in ["id", "ping", "download_bps", "upload_bps", "locked", "created_at"] {
                if !prev[field].is_null() {
                    profile[field] = prev[field].clone();
                }
            }
        }
        out.push(profile);
    }
    out
}

/// Links a subscription server sends in its headers (user page, support, new address) are kept
/// only when they are web links: the apps open them, and `smb://` or `file://` would not be safe.
pub(crate) fn web_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://")) && lower.len() > 8 && !url.chars().any(char::is_whitespace)
}

impl Core {
    pub(super) fn local_group_index(&self) -> usize {
        self.groups.iter().position(|g| g["kind"].as_str() == Some("local")).unwrap_or(0)
    }

    pub(super) fn ensure_local_group(&mut self) {
        if self.groups.iter().any(|g| g["kind"].as_str() == Some("local")) {
            return;
        }
        self.groups.insert(
            0,
            json!({
                "id": id(), "name": "Local", "kind": "local", "url": "", "pinned": false,
                "expanded": true, "locked": false, "announcement": "", "expire": 0,
                "upload": 0, "download": 0, "total": 0, "updated_at": 0, "profiles": []
            }),
        );
    }

    /// The group OpenVPN profiles land in when no group is chosen; created on first use.
    pub(super) fn openvpn_group_id(&mut self) -> String {
        if let Some(g) = self.groups.iter().find(|g| g["kind"].as_str() == Some("openvpn")) {
            return g["id"].as_str().unwrap_or("").to_string();
        }
        let gid = id();
        let at = self.groups.iter().position(|g| g["kind"].as_str() == Some("local")).map(|i| i + 1).unwrap_or(0);
        self.groups.insert(
            at,
            json!({
                "id": gid, "name": "OpenVPN", "kind": "openvpn", "url": "", "pinned": false,
                "expanded": true, "locked": false, "announcement": "", "expire": 0,
                "upload": 0, "download": 0, "total": 0, "updated_at": 0, "profiles": []
            }),
        );
        gid
    }

    /// Older builds put imported OpenVPN profiles in the Local group; move them to the OpenVPN group.
    pub(super) fn move_openvpn_out_of_local(&mut self) -> bool {
        let Some(local) = self.groups.iter().position(|g| g["kind"].as_str() == Some("local")) else { return false };
        let is_ovpn = |p: &Value| p["protocol"].as_str() == Some("openvpn");
        let moved: Vec<Value> = match self.groups[local]["profiles"].as_array_mut() {
            Some(arr) if arr.iter().any(is_ovpn) => {
                let (ovpn, rest): (Vec<Value>, Vec<Value>) = arr.drain(..).partition(is_ovpn);
                *arr = rest;
                ovpn
            }
            _ => return false,
        };
        let gid = self.openvpn_group_id();
        if let Some(arr) = self.groups.iter_mut().find(|g| g["id"].as_str() == Some(gid.as_str())).and_then(|g| g["profiles"].as_array_mut()) {
            arr.extend(moved);
        }
        true
    }

    pub(super) fn clear_selected_if_in_group(&mut self, group: &Value) {
        let selected = self.settings["selected_id"].as_str().unwrap_or("");
        if selected.is_empty() {
            return;
        }
        let drop_selected = group["profiles"]
            .as_array()
            .map(|arr| arr.iter().any(|p| p["id"].as_str() == Some(selected)))
            .unwrap_or(false);
        if drop_selected {
            self.settings["selected_id"] = json!("");
        }
    }

    pub(super) fn restore_group(&mut self, group: Value) -> Result<(), String> {
        let id = group["id"].as_str().ok_or("missing group id")?;
        if self.groups.iter().any(|g| g["id"].as_str() == Some(id)) {
            return Err("group already exists".into());
        }
        let pinned = group["pinned"].as_bool().unwrap_or(false);
        let at = if pinned { 0 } else { self.groups.len() };
        self.groups.insert(at.min(self.groups.len()), group.clone());
        if group["kind"].as_str() == Some("local") {
            self.groups.retain(|g| {
                if g["id"].as_str() == Some(id) {
                    return true;
                }
                let placeholder = g["kind"].as_str() == Some("local")
                    && g["name"].as_str() == Some("Local")
                    && g["profiles"].as_array().map(|p| p.is_empty()).unwrap_or(true);
                !placeholder
            });
        }
        self.save();
        Ok(())
    }

    pub(super) fn clear_group(&mut self, group_id: &str) -> Result<(), String> {
        let idx = self
            .groups
            .iter()
            .position(|g| g["id"].as_str() == Some(group_id))
            .ok_or_else(|| "group not found".to_string())?;
        let group = self.groups[idx].clone();
        self.clear_selected_if_in_group(&group);
        self.groups.remove(idx);
        self.ensure_local_group();
        self.save();
        Ok(())
    }

    pub(super) fn fetch_agent(&self) -> FetchAgent {
        FetchAgent {
            user_agent: self.settings["user_agent"].as_str().unwrap_or("V2Open").to_string(),
            hwid: self.settings["send_hwid"].as_bool().unwrap_or(false).then(|| self.settings["hwid"].as_str().unwrap_or("").to_string()),
        }
    }

    pub(super) fn fetch_group_body(&self, url: &str) -> Result<GroupFetch, String> {
        fetch_group(url, &self.fetch_agent())
    }

    pub(super) fn apply_group_fetch(&mut self, group_id: &str, fetch: &GroupFetch) -> Result<(), String> {
        let info = parse_userinfo(&fetch.info);
        let nodes = parse_text(&fetch.body);
        let nodes: Vec<Value> = nodes.into_iter().filter(|n| n["protocol"].as_str() != Some("subscription")).collect();
        if nodes.is_empty() {
            return Err("the group url did not include any configs".into());
        }
        let selected = self.settings["selected_id"].as_str().unwrap_or("").to_string();
        let mut keep_selected = None;
        if let Some(group) = self.groups.iter_mut().find(|g| g["id"].as_str() == Some(group_id)) {
            let old = group["profiles"].as_array().cloned().unwrap_or_default();
            let fresh = refreshed_profiles(&old, nodes);
            let had_selected = old.iter().any(|p| p["id"].as_str() == Some(selected.as_str()));
            if had_selected && !fresh.iter().any(|p| p["id"].as_str() == Some(selected.as_str())) {
                // The selected config left the subscription: stay on this group instead of
                // leaving nothing selected ("no config selected" at the next Connect).
                keep_selected = fresh.first().and_then(|p| p["id"].as_str()).map(str::to_string);
            }
            group["profiles"] = json!(fresh);
            group["updated_at"] = json!(now());
            group["kind"] = json!("remote");
            if !fetch.title.is_empty() && !group["custom_name"].as_bool().unwrap_or(false) {
                group["name"] = json!(fetch.title.clone());
            }
            if !fetch.announce.is_empty() {
                group["announcement"] = json!(fetch.announce.clone());
            }
            if !fetch.info.is_empty() {
                group["expire"] = json!(info.3);
                group["upload"] = json!(info.0);
                group["download"] = json!(info.1);
                group["total"] = json!(info.2);
            }
            if web_url(fetch.moved_to.trim()) {
                group["url"] = json!(fetch.moved_to.trim());
            }
            if fetch.refresh_hours > 0 {
                group["refresh_hours"] = json!(fetch.refresh_hours);
                self.settings["sub_auto_update"] = json!(true);
                let global = self.settings["sub_auto_interval_hours"].as_u64().unwrap_or(24);
                if fetch.refresh_hours < global || global == 24 {
                    self.settings["sub_auto_interval_hours"] = json!(fetch.refresh_hours);
                }
            }
            if web_url(&fetch.web_page) {
                group["web_page"] = json!(fetch.web_page.clone());
            }
            if web_url(&fetch.support_url) {
                group["support_url"] = json!(fetch.support_url.clone());
            }
        }
        if let Some(id) = keep_selected {
            self.settings["selected_id"] = json!(id);
        }
        // One write for the whole refresh (it used to write the library once per config).
        self.save();
        Ok(())
    }

    pub(super) fn subscribe(&mut self, name: &str, url: &str) -> Result<(), String> {
        let url = url.trim();
        if let Some(gid) = self
            .groups
            .iter()
            .find(|g| g["url"].as_str() == Some(url))
            .and_then(|g| g["id"].as_str().map(|s| s.to_string()))
        {
            return self.update_group(&gid);
        }
        let fetch = self.fetch_group_body(url)?;
        let preview = parse_text(&fetch.body);
        if preview.iter().all(|n| n["protocol"].as_str() == Some("subscription")) {
            return Err("the group url did not include any configs".into());
        }
        let gid = id();
        let sub_url = if fetch.moved_to.trim().is_empty() {
            url.to_string()
        } else {
            fetch.moved_to.trim().to_string()
        };
        self.groups.push(json!({
            "id": gid,
            "name": if fetch.title.is_empty() { name.to_string() } else { fetch.title.clone() },
            "kind": "remote",
            "url": sub_url,
            "pinned": false,
            "expanded": true,
            "locked": false,
            "announcement": fetch.announce,
            "expire": 0,
            "upload": 0,
            "download": 0,
            "total": 0,
            "updated_at": now(),
            "profiles": []
        }));
        self.apply_group_fetch(&gid, &fetch)
    }

    pub(super) fn rename_group(&mut self, group_id: &str, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("name required".into());
        }
        let Some(group) = self.groups.iter_mut().find(|g| g["id"].as_str() == Some(group_id)) else {
            return Err("group not found".into());
        };
        group["name"] = json!(name);
        // A refresh no longer puts the server's `profile-title` back over the user's name.
        group["custom_name"] = json!(true);
        group["updated_at"] = json!(now());
        self.save();
        Ok(())
    }

    pub(super) fn update_group(&mut self, group_id: &str) -> Result<(), String> {
        let url = self.group_update_url(group_id)?;
        let fetch = self.fetch_group_body(&url)?;
        self.apply_group_fetch(group_id, &fetch)
    }

    /// The url to refresh a group from; infers and saves one for groups imported without it.
    pub(super) fn group_update_url(&mut self, group_id: &str) -> Result<String, String> {
        let mut url = self
            .groups
            .iter()
            .find(|g| g["id"].as_str() == Some(group_id))
            .and_then(|g| g["url"].as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if url.is_empty() {
            if let Some(group) = self.groups.iter().find(|g| g["id"].as_str() == Some(group_id)) {
                if let Some(inferred) = self.infer_group_update_url(group) {
                    url = inferred.clone();
                    if let Some(group) = self.groups.iter_mut().find(|g| g["id"].as_str() == Some(group_id)) {
                        group["url"] = json!(url.clone());
                        group["kind"] = json!("remote");
                        self.save();
                    }
                }
            }
        }
        if url.is_empty() {
            return Err("this group has no update url".into());
        }
        Ok(url)
    }

    pub(super) fn infer_group_update_url(&self, group: &Value) -> Option<String> {
        if let Some(url) = group["url"].as_str().filter(|u| crate::parser::looks_like_subscription_url(u)) {
            return Some(url.to_string());
        }
        for key in ["subscription_url", "sub_url", "update_url", "remote_url"] {
            if let Some(url) = group.get(key).and_then(|v| v.as_str()) {
                if crate::parser::looks_like_subscription_url(url) {
                    return Some(url.to_string());
                }
            }
        }
        if let Some(profiles) = group["profiles"].as_array() {
            for profile in profiles {
                if let Some(data) = profile.get("data") {
                    if let Some(url) = crate::parser::find_subscription_url_in_value(data) {
                        return Some(url);
                    }
                }
                if let Some(link) = profile["link"].as_str() {
                    if let Some(url) = crate::parser::extract_subscription_url(link) {
                        return Some(url);
                    }
                }
            }
        }
        if let Some(text) = group["announcement"].as_str() {
            if let Some(url) = crate::parser::extract_subscription_url(text) {
                return Some(url);
            }
        }
        None
    }

    pub(super) fn set_group_url(&mut self, group_id: &str, url: &str) -> Result<(), String> {
        let url = url.trim().to_string();
        {
            let group = self
                .groups
                .iter_mut()
                .find(|g| g["id"].as_str() == Some(group_id))
                .ok_or_else(|| "group not found".to_string())?;
            group["url"] = json!(url.clone());
            group["kind"] = json!(if url.is_empty() { "local" } else { "remote" });
        }
        self.save();
        if url.is_empty() {
            return Ok(());
        }
        self.update_group(group_id)
    }

    pub(super) fn refresh_remote_groups(&mut self) -> Result<(), String> {
        let urls = self.remote_group_urls()?;
        let agent = self.fetch_agent();
        let results = urls.into_iter().map(|(id, url)| { let r = fetch_group(&url, &agent); (id, r) }).collect();
        self.apply_group_results(results)
    }

    /// Every group that has an update url, as `(group id, url)`.
    pub(super) fn remote_group_urls(&self) -> Result<Vec<(String, String)>, String> {
        let urls: Vec<(String, String)> = self
            .groups
            .iter()
            .filter_map(|g| {
                let url = g["url"].as_str().unwrap_or("").trim();
                let id = g["id"].as_str()?;
                (!url.is_empty()).then(|| (id.to_string(), url.to_string()))
            })
            .collect();
        if urls.is_empty() {
            return Err("no groups with an update url".into());
        }
        Ok(urls)
    }

    pub(super) fn apply_group_results(&mut self, results: Vec<(String, Result<GroupFetch, String>)>) -> Result<(), String> {
        let mut last_err = String::new();
        let mut ok = 0u32;
        for (id, fetched) in results {
            match fetched.and_then(|fetch| self.apply_group_fetch(&id, &fetch)) {
                Ok(()) => ok += 1,
                Err(err) => last_err = err,
            }
        }
        self.settings["sub_last_auto_update"] = json!(now());
        self.settings["sub_last_error"] = json!(last_err.clone());
        self.save();
        if ok == 0 {
            return Err(if last_err.is_empty() { "group update failed".into() } else { last_err });
        }
        Ok(())
    }
}

/// Usage summary of a subscription group, built from the `subscription-userinfo`
/// numbers stored on it (`upload`, `download`, `total` bytes and `expire` unix time).
/// `total = 0` means unlimited traffic and `expire = 0` means no expiry; `has_info` is
/// false when the panel never sent any of them, so the UI can hide the usage view.
pub(crate) fn group_usage(group: &Value, now: u64) -> Value {
    let upload = group["upload"].as_u64().unwrap_or(0);
    let download = group["download"].as_u64().unwrap_or(0);
    let total = group["total"].as_u64().unwrap_or(0);
    let expire = group["expire"].as_u64().unwrap_or(0);
    let used = upload.saturating_add(download);
    let unlimited = total == 0;
    let remaining = if unlimited { 0 } else { total.saturating_sub(used) };
    let used_ratio = if unlimited { 0.0 } else { (used as f64 / total as f64).clamp(0.0, 1.0) };
    let no_expiry = expire == 0;
    let seconds_left = if no_expiry { 0 } else { expire as i64 - now as i64 };
    let expired = !no_expiry && seconds_left <= 0;
    let days_left = if no_expiry || expired { 0 } else { seconds_left / 86_400 };
    json!({
        "has_info": upload > 0 || download > 0 || total > 0 || expire > 0,
        "upload": upload,
        "download": download,
        "used": used,
        "total": total,
        "remaining": remaining,
        "unlimited": unlimited,
        "used_ratio": used_ratio,
        "exhausted": !unlimited && used >= total,
        "expire": expire,
        "no_expiry": no_expiry,
        "expired": expired,
        "seconds_left": seconds_left.max(0),
        "days_left": days_left,
    })
}

#[cfg(test)]
mod usage_tests {
    use super::group_usage;
    use serde_json::json;

    const GB: u64 = 1 << 30;
    const NOW: u64 = 1_800_000_000;

    #[test]
    fn limited_with_expiry() {
        let u = group_usage(&json!({"upload": GB, "download": 4 * GB, "total": 20 * GB, "expire": NOW + 10 * 86_400 + 60}), NOW);
        assert_eq!(u["has_info"], true);
        assert_eq!(u["used"].as_u64(), Some(5 * GB));
        assert_eq!(u["remaining"].as_u64(), Some(15 * GB));
        assert_eq!(u["used_ratio"].as_f64(), Some(0.25));
        assert_eq!(u["unlimited"], false);
        assert_eq!(u["exhausted"], false);
        assert_eq!(u["days_left"].as_i64(), Some(10));
        assert_eq!(u["expired"], false);
        assert_eq!(u["no_expiry"], false);
    }

    #[test]
    fn unlimited_and_no_expiry() {
        let u = group_usage(&json!({"upload": 0, "download": 3 * GB, "total": 0, "expire": 0}), NOW);
        assert_eq!(u["has_info"], true);
        assert_eq!(u["unlimited"], true);
        assert_eq!(u["remaining"].as_u64(), Some(0));
        assert_eq!(u["used_ratio"].as_f64(), Some(0.0));
        assert_eq!(u["exhausted"], false);
        assert_eq!(u["no_expiry"], true);
        assert_eq!(u["expired"], false);
        assert_eq!(u["days_left"].as_i64(), Some(0));
    }

    #[test]
    fn expired_and_over_quota() {
        let u = group_usage(&json!({"upload": 0, "download": 30 * GB, "total": 20 * GB, "expire": NOW - 5}), NOW);
        assert_eq!(u["expired"], true);
        assert_eq!(u["seconds_left"].as_i64(), Some(0));
        assert_eq!(u["exhausted"], true);
        assert_eq!(u["remaining"].as_u64(), Some(0));
        assert_eq!(u["used_ratio"].as_f64(), Some(1.0));
    }

    #[test]
    fn no_info_and_missing_fields() {
        let u = group_usage(&json!({"name": "Local"}), NOW);
        assert_eq!(u["has_info"], false);
        assert_eq!(u["unlimited"], true);
        assert_eq!(u["no_expiry"], true);
    }
}

#[cfg(test)]
mod header_url_tests {
    use super::web_url;

    #[test]
    fn header_links_must_be_web_links() {
        assert!(web_url("https://panel.example.com/user"));
        assert!(web_url("http://example.com"));
        for bad in ["smb://attacker/share", "file:///etc/passwd", "javascript:alert(1)", "", "https://", "https://a b"] {
            assert!(!web_url(bad), "{bad}");
        }
    }
}
