//! Update check for the desktop app, like the Mac's `AppUpdater.swift`: read the latest GitHub
//! release of the repo, compare versions (major.minor.patch, then the build number when an asset
//! name carries `build<N>`), and download the installer for this OS and CPU.
//!
//! Release asset names (made by `desktop/scripts/name-bundles.sh` in CI):
//! `V2Open-<version>-windows-<x64|arm64>-setup.exe` (preferred) / `…-windows-<arch>.msi`,
//! `V2Open-<version>-linux-<x64|arm64>.AppImage` (preferred) / `…-linux-<arch>.deb` (picked when
//! this copy was installed from the `.deb`, i.e. runs from `/usr`).
//!
//! No update signing keys live in the repo: a download is checked against the SHA-256 digest
//! GitHub publishes for the asset when there is one, then handed to the OS installer.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

const REPO: &str = "DinonowDev/v2open";
const VERSION_FILE: &str = include_str!("../../../VERSION");

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AppVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub build: u32,
}

impl AppVersion {
    /// Same rules as the Mac's `AppVersion.parse`: leading digits of each dotted part.
    pub fn parse(text: &str, build: u32) -> Self {
        let text = text.trim().trim_start_matches(['v', 'V']);
        let mut parts = text.split('.').map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<u32>().unwrap_or(0));
        AppVersion { major: parts.next().unwrap_or(0), minor: parts.next().unwrap_or(0), patch: parts.next().unwrap_or(0), build }
    }

    pub fn is_newer(&self, other: &AppVersion) -> bool {
        // The build only counts when both sides know it (asset names no longer carry one).
        let (a, b) = if self.build == 0 || other.build == 0 { ((self.major, self.minor, self.patch, 0), (other.major, other.minor, other.patch, 0)) } else { ((self.major, self.minor, self.patch, self.build), (other.major, other.minor, other.patch, other.build)) };
        a > b
    }

    pub fn display(&self) -> String {
        if self.build > 0 {
            format!("{}.{}.{} ({})", self.major, self.minor, self.patch, self.build)
        } else {
            format!("{}.{}.{}", self.major, self.minor, self.patch)
        }
    }
}

/// This build: the repo's `VERSION` file (`1.9.0` + build line).
pub fn current_version() -> AppVersion {
    let mut lines = VERSION_FILE.lines();
    let version = lines.next().unwrap_or("0.0.0");
    let build = lines.next().and_then(|b| b.trim().parse().ok()).unwrap_or(0);
    AppVersion::parse(version, build)
}

/// `build<N>` in an asset name, else 0.
pub fn asset_build(name: &str) -> u32 {
    let Some(i) = name.find("build") else { return 0 };
    name[i + 5..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0)
}

/// `x64` / `arm64` as in the asset names.
pub fn arch_tag(arch: &str) -> &'static str {
    match arch {
        "aarch64" | "arm64" => "arm64",
        _ => "x64",
    }
}

/// Picks the release asset for `os` (`windows` / `linux`) and `arch`; `prefer_deb` on Linux when this
/// copy came from the `.deb`. Falls back to the other installer kind of the same OS and arch.
pub fn pick_asset(names: &[String], os: &str, arch: &str, prefer_deb: bool) -> Option<String> {
    let needle = format!("-{os}-{}", arch_tag(arch));
    let suffixes: &[&str] = match os {
        "windows" => &["-setup.exe", ".msi"],
        "linux" if prefer_deb => &[".deb", ".AppImage"],
        "linux" => &[".AppImage", ".deb"],
        _ => &[],
    };
    for suffix in suffixes {
        let best = names.iter().filter(|n| n.contains(&needle) && n.ends_with(suffix)).max_by_key(|n| asset_build(n));
        if let Some(name) = best {
            return Some(name.clone());
        }
    }
    None
}

fn installed_from_deb() -> bool {
    cfg!(target_os = "linux")
        && std::env::var_os("APPIMAGE").is_none()
        && std::env::current_exe().map(|p| p.starts_with("/usr")).unwrap_or(false)
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(15)).timeout_read(Duration::from_secs(30)).try_proxy_from_env(true).user_agent("V2Open").build()
}

/// Turns the GitHub `releases/latest` JSON into the reply of `check_update`.
pub fn release_info(json: &Value, os: &str, arch: &str, prefer_deb: bool) -> Value {
    let current = current_version();
    let tag = json["tag_name"].as_str().unwrap_or("");
    let assets = json["assets"].as_array().cloned().unwrap_or_default();
    let names: Vec<String> = assets.iter().filter_map(|a| a["name"].as_str().map(String::from)).collect();
    let picked = pick_asset(&names, os, arch, prefer_deb);
    let asset = picked.as_ref().and_then(|p| assets.iter().find(|a| a["name"].as_str() == Some(p.as_str())));
    let sha = asset
        .and_then(|a| a["digest"].as_str())
        .map(|d| d.to_lowercase())
        .and_then(|d| d.strip_prefix("sha256:").map(String::from))
        .unwrap_or_default();
    let latest = AppVersion::parse(tag, picked.as_deref().map(asset_build).unwrap_or(0));
    let notes: String = json["body"].as_str().unwrap_or("").chars().take(4000).collect();
    json!({
        "current": current.display(),
        "latest": latest.display(),
        "newer": latest.is_newer(&current),
        "notes": notes,
        "page": json["html_url"].as_str().unwrap_or(&format!("https://github.com/{REPO}/releases/latest")),
        "asset_name": picked.clone().unwrap_or_default(),
        "asset_url": asset.and_then(|a| a["browser_download_url"].as_str()).unwrap_or(""),
        "sha256": sha,
    })
}

/// `check_update()` → `{current, latest, newer, notes, page, asset_name, asset_url, sha256}`.
/// Error: `update check failed (HTTP <code>)` / `update check failed`.
#[tauri::command]
pub async fn check_update() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
        let reply = agent().get(&url).set("Accept", "application/vnd.github+json").call().map_err(|err| match err {
            ureq::Error::Status(code, _) => format!("update check failed (HTTP {code})"),
            _ => "update check failed".to_string(),
        })?;
        let body = reply.into_string().map_err(|_| "update check failed".to_string())?;
        let json: Value = serde_json::from_str(&body).map_err(|_| "update check failed".to_string())?;
        Ok(release_info(&json, std::env::consts::OS, std::env::consts::ARCH, installed_from_deb()))
    })
    .await
    .map_err(|_| "internal error".to_string())?
}

/// `download_update({url, name, sha256})`: downloads into the Downloads folder (emitting
/// `update-progress` with `{percent}`), checks the SHA-256 when given, then:
/// Windows → starts the installer and quits (the installer replaces the running files);
/// Linux `.deb` → opens it with the system's package installer; `.AppImage` → makes it executable
/// and shows it in the file manager. Returns `{path, action: installer | opened | revealed}`.
/// Errors: `update download failed`, `the download did not match the published checksum`.
#[tauri::command]
pub async fn download_update(app: AppHandle, url: String, name: String, sha256: Option<String>) -> Result<Value, String> {
    if !url.starts_with("https://github.com/") && !url.starts_with("https://objects.githubusercontent.com/") {
        return Err("update download failed".into());
    }
    let safe_name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || "._-".contains(*c)).collect();
    if safe_name.is_empty() {
        return Err("update download failed".into());
    }
    let handle = app.clone();
    let path = tauri::async_runtime::spawn_blocking(move || -> Result<PathBuf, String> {
        let dir = handle.path().download_dir().unwrap_or_else(|_| std::env::temp_dir());
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(&safe_name);
        let reply = agent().get(&url).call().map_err(|_| "update download failed".to_string())?;
        let total: u64 = reply.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
        let mut reader = reply.into_reader();
        let part = path.with_extension("part");
        let mut file = std::fs::File::create(&part).map_err(|_| "update download failed".to_string())?;
        let mut hasher = Sha256::new();
        let (mut done, mut last) = (0u64, -1i64);
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = reader.read(&mut buf).map_err(|_| "update download failed".to_string())?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n]).map_err(|_| "update download failed".to_string())?;
            hasher.update(&buf[..n]);
            done += n as u64;
            if total > 0 {
                let percent = (done * 100 / total) as i64;
                if percent != last {
                    last = percent;
                    let _ = handle.emit("update-progress", json!({"percent": percent}));
                }
            }
        }
        drop(file);
        let want = sha256.unwrap_or_default().to_lowercase();
        let got: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if !want.is_empty() && want != got {
            let _ = std::fs::remove_file(&part);
            return Err("the download did not match the published checksum".into());
        }
        std::fs::rename(&part, &path).map_err(|_| "update download failed".to_string())?;
        Ok(path)
    })
    .await
    .map_err(|_| "internal error".to_string())??;

    let shown = path.display().to_string();
    let lower = shown.to_lowercase();
    if cfg!(windows) && (lower.ends_with(".exe") || lower.ends_with(".msi")) {
        app.opener().open_path(&shown, None::<&str>).map_err(|_| "update download failed".to_string())?;
        let quit = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(800));
            quit.exit(0);
        });
        return Ok(json!({"path": shown, "action": "installer"}));
    }
    if lower.ends_with(".appimage") {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
        }
        let _ = app.opener().reveal_item_in_dir(&path);
        return Ok(json!({"path": shown, "action": "revealed"}));
    }
    app.opener().open_path(&shown, None::<&str>).map_err(|_| "update download failed".to_string())?;
    Ok(json!({"path": shown, "action": "opened"}))
}

/// Opens a web page (release notes) in the default browser. Only GitHub pages of this repo.
#[tauri::command]
pub fn open_release_page(app: AppHandle, url: String) -> Result<(), String> {
    let ok = url.starts_with(&format!("https://github.com/{REPO}/"));
    let url = if ok { url } else { format!("https://github.com/{REPO}/releases/latest") };
    app.opener().open_url(url, None::<&str>).map_err(|_| "could not open the page".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<String> {
        [
            "V2Open-2.0.0-windows-x64-setup.exe",
            "V2Open-2.0.0-windows-arm64-setup.exe",
            "V2Open-2.0.0-windows-x64.msi",
            "V2Open-2.0.0-linux-x64.AppImage.zsync",
            "V2Open-2.0.0-linux-x64.AppImage",
            "V2Open-2.0.0-linux-arm64.AppImage",
            "V2Open-2.0.0-linux-arm64.AppImage.zsync",
            "V2Open-2.0.0-linux-x64.deb",
            "V2Open-2.0.0-linux-arm64.deb",
            "V2Open-2.0.0-build20-macos-arm64.zip",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }

    #[test]
    fn picks_the_installer_for_os_and_arch() {
        let n = names();
        assert_eq!(pick_asset(&n, "windows", "x86_64", false).unwrap(), "V2Open-2.0.0-windows-x64-setup.exe");
        assert_eq!(pick_asset(&n, "windows", "aarch64", false).unwrap(), "V2Open-2.0.0-windows-arm64-setup.exe");
        assert_eq!(pick_asset(&n, "linux", "x86_64", false).unwrap(), "V2Open-2.0.0-linux-x64.AppImage");
        assert_eq!(pick_asset(&n, "linux", "x86_64", true).unwrap(), "V2Open-2.0.0-linux-x64.deb");
        assert_eq!(pick_asset(&n, "linux", "aarch64", false).unwrap(), "V2Open-2.0.0-linux-arm64.AppImage");
        assert!(pick_asset(&n, "macos", "aarch64", false).is_none());
        // The AppImageUpdate metadata next to each AppImage is never the download.
        let zsync_only = vec!["V2Open-2.0.0-linux-x64.AppImage.zsync".to_string()];
        assert!(pick_asset(&zsync_only, "linux", "x86_64", false).is_none());
        let msi_only = vec!["V2Open-2.0.0-windows-x64.msi".to_string()];
        assert_eq!(pick_asset(&msi_only, "windows", "x86_64", false).unwrap(), "V2Open-2.0.0-windows-x64.msi");
    }

    #[test]
    fn version_comparison_matches_the_mac() {
        let cur = AppVersion::parse("1.9.0", 17);
        assert!(AppVersion::parse("v1.10.0", 0).is_newer(&cur));
        assert!(!AppVersion::parse("1.9.0", 0).is_newer(&cur));
        assert!(AppVersion::parse("1.9.0", 18).is_newer(&cur));
        assert!(!AppVersion::parse("1.8.9", 30).is_newer(&cur));
        assert_eq!(AppVersion::parse("1.9.0", 17).display(), "1.9.0 (17)");
        assert_eq!(asset_build("V2Open-1.9.0-build17-macos-arm64.zip"), 17);
        assert!(current_version().major >= 1);
    }

    #[test]
    fn release_info_reads_the_github_reply() {
        let json = json!({
            "tag_name": "v99.0.0",
            "body": "notes",
            "html_url": "https://github.com/DinonowDev/v2open/releases/tag/v99.0.0",
            "assets": [{"name": "V2Open-99.0.0-linux-x64.AppImage", "browser_download_url": "https://github.com/x", "digest": "sha256:ABC"}]
        });
        let info = release_info(&json, "linux", "x86_64", false);
        assert_eq!(info["newer"], true);
        assert_eq!(info["latest"], "99.0.0");
        assert_eq!(info["asset_name"], "V2Open-99.0.0-linux-x64.AppImage");
        assert_eq!(info["sha256"], "abc");
        let none = release_info(&json, "windows", "x86_64", false);
        assert_eq!(none["asset_url"], "");
    }
}
