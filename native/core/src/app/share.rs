//! Group sharing: subscription URL, current links, and the original imported files.

use std::collections::HashMap;
use std::fs;

use serde_json::{json, Value};

use super::Core;

/// Keep at most this many original files per group; older ones drop off.
const MAX_SOURCE_FILES: usize = 20;

/// The kind of config a profile is, shown as a badge: `npv` for anything read from an NPV file,
/// otherwise by protocol (`openvpn`, `wireguard`, `ssh`, `dnstt`), and `v2ray` for the rest.
pub(crate) fn profile_family(profile: &Value) -> &'static str {
    let origin = profile["origin"].as_str().or_else(|| profile["data"]["origin"].as_str()).unwrap_or("");
    if origin == "npv" {
        return "npv";
    }
    match profile["protocol"].as_str().or_else(|| profile["data"]["protocol"].as_str()).unwrap_or("") {
        "openvpn" => "openvpn",
        "wireguard" | "warp" | "vpn" => "wireguard",
        "ssh" => "ssh",
        "dnstt" | "dnst" | "masterdns" => "dnstt",
        _ => "v2ray",
    }
}

impl Core {
    /// Ids of every profile, to find the ones an import added.
    pub(super) fn profile_ids(&self) -> std::collections::HashSet<String> {
        self.groups
            .iter()
            .flat_map(|g| g["profiles"].as_array().into_iter().flatten())
            .filter_map(|p| p["id"].as_str().map(str::to_string))
            .collect()
    }

    /// Record on each profile the import added which file it came from.
    pub(super) fn mark_source_file(&mut self, before: &std::collections::HashSet<String>, name: &str) {
        for group in self.groups.iter_mut() {
            for profile in group["profiles"].as_array_mut().into_iter().flatten() {
                if !before.contains(profile["id"].as_str().unwrap_or("")) {
                    profile["source_file"] = json!(name);
                }
            }
        }
    }

    /// Save the file a profile was imported from, unchanged.
    pub(super) fn save_profile_file(&self, pid: &str, path: &str) -> Result<Value, String> {
        if path.is_empty() {
            return Err("path is required".into());
        }
        let (group, profile) = self
            .groups
            .iter()
            .find_map(|g| g["profiles"].as_array()?.iter().find(|p| p["id"].as_str() == Some(pid)).map(|p| (g, p)))
            .ok_or("profile not found")?;
        let gid = group["id"].as_str().unwrap_or("");
        if group["locked"].as_bool().unwrap_or(false) && !self.unlocked.contains(gid) {
            return Err("group is locked".into());
        }
        let name = profile["source_file"].as_str().unwrap_or("");
        if name.is_empty() {
            return Err("file not found".into());
        }
        // Its own group first; a profile moved between groups may have left the file behind.
        let file = std::iter::once(group)
            .chain(self.groups.iter())
            .flat_map(|g| g["source_files"].as_array().into_iter().flatten())
            .find(|f| f["name"].as_str() == Some(name))
            .ok_or("file not found")?;
        let bytes = match file["data"].as_str() {
            Some(b64) => super::base64_bytes(b64)?,
            None => file["text"].as_str().unwrap_or("").as_bytes().to_vec(),
        };
        fs::write(path, &bytes).map_err(|e| e.to_string())?;
        Ok(json!({"path": path, "name": name, "bytes": bytes.len()}))
    }

    pub(super) fn group_profile_counts(&self) -> HashMap<String, usize> {
        self.groups
            .iter()
            .map(|g| {
                let id = g["id"].as_str().unwrap_or("").to_string();
                (id, g["profiles"].as_array().map(|p| p.len()).unwrap_or(0))
            })
            .collect()
    }

    /// Attach the imported file to every group that gained profiles from it.
    pub(super) fn remember_source_file(&mut self, before: &HashMap<String, usize>, source: Value) {
        let mut changed = false;
        for group in self.groups.iter_mut() {
            let id = group["id"].as_str().unwrap_or("");
            let now = group["profiles"].as_array().map(|p| p.len()).unwrap_or(0);
            if now <= before.get(id).copied().unwrap_or(0) {
                continue;
            }
            if !group["source_files"].is_array() {
                group["source_files"] = json!([]);
            }
            let files = group["source_files"].as_array_mut().unwrap();
            files.retain(|f| f["name"] != source["name"]);
            files.push(source.clone());
            while files.len() > MAX_SOURCE_FILES {
                files.remove(0);
            }
            changed = true;
        }
        if changed {
            self.save();
        }
    }

    fn group_by_id(&self, gid: &str) -> Result<&Value, String> {
        let group = self.groups.iter().find(|g| g["id"].as_str() == Some(gid)).ok_or_else(|| "group not found".to_string())?;
        if group["locked"].as_bool().unwrap_or(false) && !self.unlocked.contains(gid) {
            return Err("group is locked".into());
        }
        Ok(group)
    }

    pub(super) fn group_share(&self, gid: &str) -> Result<Value, String> {
        let group = self.group_by_id(gid)?;
        let links: Vec<&str> = group["profiles"]
            .as_array()
            .map(|ps| ps.iter().filter_map(|p| p["link"].as_str().map(str::trim).filter(|l| !l.is_empty())).collect())
            .unwrap_or_default();
        let files: Vec<Value> = group["source_files"]
            .as_array()
            .map(|fs| {
                fs.iter()
                    .enumerate()
                    .map(|(i, f)| json!({"index": i, "name": f["name"], "binary": f["data"].is_string()}))
                    .collect()
            })
            .unwrap_or_default();
        Ok(json!({
            "url": group["url"].as_str().unwrap_or("").trim(),
            "links": links.join("\n"),
            "count": links.len(),
            "files": files,
        }))
    }

    /// Build a `.ovpn` file for an OpenVPN profile; write it to `path` when one is given.
    pub(super) fn export_ovpn(&self, pid: &str, path: &str) -> Result<Value, String> {
        let (group, profile) = self
            .groups
            .iter()
            .find_map(|g| g["profiles"].as_array()?.iter().find(|p| p["id"].as_str() == Some(pid)).map(|p| (g, p)))
            .ok_or("profile not found")?;
        let gid = group["id"].as_str().unwrap_or("");
        if group["locked"].as_bool().unwrap_or(false) && !self.unlocked.contains(gid) {
            return Err("group is locked".into());
        }
        let data = profile.get("data").filter(|d| d.is_object()).unwrap_or(profile);
        if data["protocol"].as_str() != Some("openvpn") {
            return Err("not an OpenVPN profile".into());
        }
        let text = crate::openvpn::export_file(data)?;
        let remark = data["remark"].as_str().unwrap_or("").trim();
        let stem: String = remark.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '\n' | '\r') { '-' } else { c }).collect();
        let file_name = format!("{}.ovpn", if stem.trim().is_empty() { "openvpn" } else { stem.trim() });
        if !path.is_empty() {
            fs::write(path, text.as_bytes()).map_err(|e| e.to_string())?;
        }
        Ok(json!({"text": text, "file_name": file_name, "path": path}))
    }

    pub(super) fn save_group_file(&self, gid: &str, index: usize, path: &str) -> Result<Value, String> {
        if path.is_empty() {
            return Err("path is required".into());
        }
        let group = self.group_by_id(gid)?;
        let file = group["source_files"].as_array().and_then(|f| f.get(index)).ok_or("file not found")?;
        let bytes = match file["data"].as_str() {
            Some(b64) => super::base64_bytes(b64)?,
            None => file["text"].as_str().unwrap_or("").as_bytes().to_vec(),
        };
        fs::write(path, &bytes).map_err(|e| e.to_string())?;
        Ok(json!({"path": path, "bytes": bytes.len()}))
    }
}

#[cfg(test)]
mod tests {
    use super::profile_family;
    use serde_json::json;

    #[test]
    fn families_by_origin_and_protocol() {
        assert_eq!(profile_family(&json!({"protocol": "vless"})), "v2ray");
        assert_eq!(profile_family(&json!({"protocol": "hysteria2"})), "v2ray");
        assert_eq!(profile_family(&json!({"protocol": "openvpn"})), "openvpn");
        assert_eq!(profile_family(&json!({"protocol": "warp"})), "wireguard");
        assert_eq!(profile_family(&json!({"protocol": "ssh"})), "ssh");
        assert_eq!(profile_family(&json!({"protocol": "masterdns"})), "dnstt");
        // NPV wins over the inner protocol; it is stored in `data`.
        assert_eq!(profile_family(&json!({"protocol": "vless", "data": {"origin": "npv"}})), "npv");
        assert_eq!(profile_family(&json!({"data": {"protocol": "openvpn"}})), "openvpn");
    }
}
