//! Reading core, engine and sidecar logs for the Logs screen.

use super::*;

pub(super) fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            i += 2;
            while i < bytes.len() {
                let c = bytes[i];
                i += 1;
                if (b'@'..=b'~').contains(&c) {
                    break;
                }
            }
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

impl Core {
    #[allow(dead_code)]
    pub(super) fn logs(&self) -> String {
        self.logs_kind("error")
    }

    pub(super) fn logs_kind(&self, kind: &str) -> String {
        let dir = self.path.parent().unwrap_or(Path::new("."));
        let path = match kind {
            "access" => dir.join("access.log"),
            "dns" => dir.join("dns.log"),
            "error" => dir.join("error.log"),
            _ => dir.join("core.log"),
        };
        let body = Self::tail_log(&path);
        if kind == "error" || kind == "all" {
            if body.trim().is_empty() {
                return Self::tail_log(&dir.join("core.log"));
            }
            return body;
        }
        if body.trim().is_empty() {
            let core = Self::tail_log(&dir.join("core.log"));
            let needle = if kind == "dns" { "dns" } else { "inbound" };
            core.lines().filter(|l| l.to_ascii_lowercase().contains(needle)).collect::<Vec<_>>().join("\n")
        } else {
            body
        }
    }

    pub(super) fn logs_payload(&self, kind: &str) -> Value {
        let dir = self.path.parent().unwrap_or(Path::new("."));
        let path = match kind {
            "access" => dir.join("access.log"),
            "dns" => dir.join("dns.log"),
            "error" => dir.join("error.log"),
            _ => dir.join("core.log"),
        };
        let text = self.logs_kind(kind);
        // `logs_kind` falls back to core.log when the kind's own file is empty or missing (sing-box
        // writes only core.log); describe the file the text really came from.
        let own_empty = fs::metadata(&path).map(|m| m.len() == 0).unwrap_or(true);
        let path = if own_empty && !text.trim().is_empty() { dir.join("core.log") } else { path };
        let meta = fs::metadata(&path).ok();
        json!({
            "text": text,
            "path": path.display().to_string(),
            "size": meta.as_ref().map(|m| m.len()).unwrap_or(0),
            "lines": text.lines().filter(|line| !line.trim().is_empty()).count(),
            "kind": kind,
            "exists": meta.is_some()
        })
    }

    pub(super) fn sidecar_logs_payload(&self) -> Value {
        let dir = self.path.parent().unwrap_or(Path::new(".")).join("bridges");
        let text = self.sidecar_logs();
        let empty = text.trim().is_empty() || text.trim() == "no sidecar logs";
        json!({
            "text": if empty { String::new() } else { text.clone() },
            "path": dir.display().to_string(),
            "size": 0,
            "lines": if empty { 0 } else { text.lines().filter(|line| !line.trim().is_empty() && !line.starts_with("-----")).count() },
            "kind": "sidecar",
            "exists": dir.is_dir() || !self.front_xray_logs().is_empty()
        })
    }

    /// `xray-<profile>-<bind>.log` next to the library: the xray processes that front the tunnel
    /// (`front_xray`; on Android the only sidecars there are).
    fn front_xray_logs(&self) -> Vec<PathBuf> {
        let dir = self.path.parent().unwrap_or(Path::new("."));
        let mut files: Vec<PathBuf> = fs::read_dir(dir)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                        name.starts_with("xray-") && name.ends_with(".log")
                    })
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        files
    }

    pub(super) fn sidecar_logs(&self) -> String {
        let dir = self.path.parent().unwrap_or(Path::new(".")).join("bridges");
        let mut chunks = Vec::new();
        let read = fs::read_dir(&dir);
        if read.is_err() {
            // No bridges folder (always on Android): still show the xray that fronts the tunnel.
            for path in self.front_xray_logs() {
                let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("log");
                let body = Self::tail_log(&path);
                if !body.trim().is_empty() {
                    chunks.push(format!("----- {name} -----\n{body}"));
                }
            }
        }
        if let Ok(entries) = read {
            let mut files: Vec<PathBuf> = entries
                .flatten()
                .flat_map(|e| fs::read_dir(e.path()).ok())
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                    name.ends_with(".log") || name.contains("mtu") || name.contains("masterdns")
                })
                .collect();
            files.sort();
            files.extend(self.front_xray_logs());
            for path in files {
                let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("log");
                let body = Self::tail_log(&path);
                if !body.trim().is_empty() {
                    chunks.push(format!("----- {name} -----\n{body}"));
                }
            }
        }
        if chunks.is_empty() {
            "no sidecar logs".into()
        } else {
            chunks.join("\n\n")
        }
    }

    pub(super) fn tail_log(path: &Path) -> String {
        strip_ansi(&fs::read_to_string(path).unwrap_or_default())
            .lines()
            .rev()
            .take(200)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n")
    }
}
