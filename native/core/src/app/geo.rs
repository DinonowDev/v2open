//! Geo assets (geoip/geosite .dat and rule-set .srs files): catalog, download, import, delete.

use super::*;

pub(crate) struct GeoDownload {
    pub(super) url: String,
    pub(super) path: PathBuf,
}

/// Largest geo file we keep (the biggest public geosite files are ~70 MB): a hostile URL can't
/// fill the disk.
pub(crate) const GEO_MAX_BYTES: u64 = 256 * 1024 * 1024;

/// A geo asset name is a plain `.dat` / `.srs` file name: no folder, no `..`, no hidden file.
/// Names come from settings a backup or pack can carry, and end up in a file path we write and
/// delete.
pub(crate) fn safe_geo_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains(['/', '\\', '\0'])
        && Path::new(name).file_name().and_then(|s| s.to_str()) == Some(name)
        && (name.ends_with(".dat") || name.ends_with(".srs"))
}

pub(super) fn download_geo_file(url: &str, path: &Path) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("asset url must be http or https".into());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(120)).build();
    let response = agent.get(url).call().map_err(|e| e.to_string())?;
    let mut reader = response.into_reader();
    let tmp = path.with_extension("part");
    {
        let mut file = File::create(&tmp).map_err(|e| e.to_string())?;
        let copied = std::io::copy(&mut (&mut reader).take(GEO_MAX_BYTES + 1), &mut file).map_err(|e| e.to_string())?;
        if copied > GEO_MAX_BYTES {
            drop(file);
            let _ = fs::remove_file(&tmp);
            return Err("geo asset is too large".into());
        }
    }
    let size = fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
    if size < 32 {
        let _ = fs::remove_file(&tmp);
        return Err("downloaded geo asset is empty".into());
    }
    fs::rename(&tmp, path).or_else(|_| {
        fs::copy(&tmp, path).map(|_| ()).and_then(|_| fs::remove_file(&tmp))
    }).map_err(|e| e.to_string())?;
    Ok(())
}

impl Core {
    pub(super) fn geo_dir(&self) -> PathBuf {
        self.data_dir().join("geo")
    }

    pub(super) fn geo_path(&self, name: &str, kind: &str) -> PathBuf {
        // Never leave the geo / rules folder, whatever the settings say.
        let name = if safe_geo_name(name) { name } else { "invalid.dat" };
        if kind == "srs" || name.ends_with(".srs") {
            self.rules.join(name)
        } else {
            self.geo_dir().join(name)
        }
    }

    pub(super) fn catalog_geo(&self) -> Vec<Value> {
        let mut items = builtin_geo_assets();
        if let Some(extra) = self.settings["geo_assets"].as_array() {
            for item in extra {
                let name = item["name"].as_str().unwrap_or("");
                if !safe_geo_name(name) || items.iter().any(|a| a["name"].as_str() == Some(name)) {
                    continue;
                }
                let mut row = item.clone();
                row["builtin"] = json!(false);
                if row.get("kind").and_then(|v| v.as_str()).unwrap_or("").is_empty() {
                    row["kind"] = json!(if name.ends_with(".srs") { "srs" } else { "dat" });
                }
                items.push(row);
            }
        }
        items
            .into_iter()
            .map(|mut item| {
                let name = item["name"].as_str().unwrap_or("").to_string();
                let fallback = item["url"].as_str().unwrap_or("").to_string();
                item["url"] = json!(self.geo_asset_url(&name, &fallback));
                item
            })
            .collect()
    }

    pub(super) fn geo_asset_url(&self, name: &str, fallback: &str) -> String {
        match name {
            "geosite.dat" => geosite_download_url(self.settings["geo_files_source"].as_str().unwrap_or("v2fly/domain-list-community")),
            "geoip.dat" => geoip_download_url(self.settings["geoip_source"].as_str().unwrap_or("v2fly/geoip")),
            _ => fallback.to_string(),
        }
    }

    pub(super) fn list_geo_assets(&self) -> Vec<Value> {
        self.catalog_geo()
            .into_iter()
            .map(|mut item| {
                let name = item["name"].as_str().unwrap_or("").to_string();
                let kind = item["kind"].as_str().unwrap_or("dat").to_string();
                let path = self.geo_path(&name, &kind);
                let meta = fs::metadata(&path).ok();
                item["exists"] = json!(meta.is_some());
                item["size"] = json!(meta.as_ref().map(|m| m.len()).unwrap_or(0));
                item["updated_at"] = json!(meta.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0));
                item["path"] = json!(path.to_string_lossy());
                item["primary"] = json!(matches!(name.as_str(), "geoip.dat" | "geosite.dat" | "iran.dat"));
                item
            })
            .collect()
    }

    pub(super) fn add_geo_asset(&mut self, name: &str, url: &str) -> Result<(), String> {
        let name = Path::new(name).file_name().and_then(|s| s.to_str()).unwrap_or("").trim();
        if name.is_empty() || !(name.ends_with(".dat") || name.ends_with(".srs")) {
            return Err("file name must end with .dat or .srs".into());
        }
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err("asset url must be http or https".into());
        }
        let mut extras = self.settings["geo_assets"].as_array().cloned().unwrap_or_default();
        extras.retain(|item| item["name"].as_str() != Some(name));
        extras.push(json!({"name": name, "url": url, "kind": if name.ends_with(".srs") { "srs" } else { "dat" }, "builtin": false}));
        self.settings["geo_assets"] = json!(extras);
        self.save();
        self.download_geo(name, url)
    }

    pub(super) fn update_geo_asset(&self, name: &str) -> Result<(), String> {
        let job = self.geo_download(name)?;
        download_geo_file(&job.url, &job.path)
    }

    /// Where and from what url a catalog geo asset is downloaded.
    pub(super) fn geo_download(&self, name: &str) -> Result<GeoDownload, String> {
        let item = self
            .catalog_geo()
            .into_iter()
            .find(|a| a["name"].as_str() == Some(name))
            .ok_or_else(|| "unknown geo asset".to_string())?;
        let url = item["url"].as_str().unwrap_or("").to_string();
        if url.is_empty() {
            return Err("this asset has no download url".into());
        }
        let kind = if name.ends_with(".srs") { "srs" } else { "dat" };
        Ok(GeoDownload { url, path: self.geo_path(name, kind) })
    }

    pub(super) fn update_all_geo_assets(&self) -> Result<(), String> {
        let names: Vec<String> = self
            .catalog_geo()
            .into_iter()
            .filter_map(|a| a["name"].as_str().map(|s| s.to_string()))
            .collect();
        let mut last_err = None;
        for name in names {
            if let Err(err) = self.update_geo_asset(&name) {
                last_err = Some(err);
            }
        }
        if let Some(err) = last_err {
            return Err(err);
        }
        Ok(())
    }

    pub(super) fn import_geo_asset_file(&self, path: &str, name: &str) -> Result<(), String> {
        let src = Path::new(path);
        if !src.is_file() {
            return Err("geo file not found".into());
        }
        let file_name = if name.trim().is_empty() {
            src.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string()
        } else {
            Path::new(name).file_name().and_then(|s| s.to_str()).unwrap_or(name).to_string()
        };
        if !safe_geo_name(&file_name) {
            return Err("file name must end with .dat or .srs".into());
        }
        let kind = if file_name.ends_with(".srs") { "srs" } else { "dat" };
        let dest = self.geo_path(&file_name, kind);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(src, &dest).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub(super) fn delete_geo_asset(&mut self, name: &str) -> Result<(), String> {
        if builtin_geo_assets().iter().any(|a| a["name"].as_str() == Some(name)) {
            return Err("built-in geo assets cannot be removed".into());
        }
        if let Some(arr) = self.settings["geo_assets"].as_array_mut() {
            arr.retain(|item| item["name"].as_str() != Some(name));
        }
        let kind = if name.ends_with(".srs") { "srs" } else { "dat" };
        if safe_geo_name(name) {
            let _ = fs::remove_file(self.geo_path(name, kind));
        }
        self.save();
        Ok(())
    }

    pub(super) fn download_geo(&self, name: &str, url: &str) -> Result<(), String> {
        let kind = if name.ends_with(".srs") { "srs" } else { "dat" };
        download_geo_file(url, &self.geo_path(name, kind))
    }
}

#[cfg(test)]
mod name_tests {
    use super::safe_geo_name;

    #[test]
    fn only_plain_dat_or_srs_file_names() {
        for ok in ["geosite.dat", "geoip-ir.srs", "my list.dat"] {
            assert!(safe_geo_name(ok), "{ok}");
        }
        for bad in ["../x.dat", "/tmp/x.dat", "a/b.dat", "a\\b.dat", ".hidden.dat", "x.plist", "", "..", "x.dat\0"] {
            assert!(!safe_geo_name(bad), "{bad}");
        }
    }
}
