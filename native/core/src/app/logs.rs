//! Reading core, engine and sidecar logs for the Logs screen.

use super::*;

/// `text` without ANSI escape sequences (sing-box colours its log levels: `\x1b[31mFATAL\x1b[0m`).
/// Works on characters, so non-ASCII text (a localized Windows error) stays intact.
pub(crate) fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                // Parameters and intermediates, up to the final byte (@ through ~).
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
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

    /// The last 200 lines. Reads only the end of the file: the log grows all session long and
    /// the Logs page asks every 2 s, so reading (and stripping) all of it under the lock got slow.
    pub(super) fn tail_log(path: &Path) -> String {
        strip_ansi(&read_tail(path, TAIL_BYTES))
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

/// 200 lines of sing-box / xray log fit easily (a line is rarely over 300 bytes).
const TAIL_BYTES: u64 = 128 * 1024;

/// The last `max` bytes of `path` as text, starting at a line boundary when it was cut.
fn read_tail(path: &Path, max: u64) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut file) = fs::File::open(path) else { return String::new() };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(max);
    if file.seek(SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    let mut bytes = Vec::with_capacity((len - start) as usize);
    let _ = file.read_to_end(&mut bytes);
    let text = String::from_utf8_lossy(&bytes).into_owned();
    if start == 0 {
        return text;
    }
    // Drop the partial first line.
    match text.find('\n') {
        Some(i) => text[i + 1..].to_string(),
        None => text,
    }
}

#[cfg(test)]
mod tail_tests {
    use super::*;

    #[test]
    fn strip_ansi_removes_colours_and_keeps_unicode() {
        let line = "\u{1b}[31mFATAL\u{1b}[0m[0000] start service: listen tcp 127.0.0.1:10808: bind: Only one usage";
        assert_eq!(strip_ansi(line), "FATAL[0000] start service: listen tcp 127.0.0.1:10808: bind: Only one usage");
        assert_eq!(strip_ansi("\u{1b}[1;33mWARN\u{1b}[0m فقط یک بار"), "WARN فقط یک بار");
        assert_eq!(strip_ansi("plain"), "plain");
    }

    #[test]
    fn tail_reads_only_the_end_from_a_line_start() {
        let dir = std::env::temp_dir().join(format!("v2open-tail-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("big.log");
        let body: String = (0..20_000).map(|i| format!("line {i}\n")).collect();
        fs::write(&path, &body).unwrap();
        let tail = read_tail(&path, 1000);
        assert!(tail.len() <= 1000);
        assert!(tail.starts_with("line "));
        assert!(tail.ends_with("line 19999\n"));
        let lines = Core::tail_log(&path);
        assert_eq!(lines.lines().count(), 200);
        assert_eq!(lines.lines().last(), Some("line 19999"));
        assert_eq!(read_tail(&dir.join("missing.log"), 10), "");
        let _ = fs::remove_dir_all(&dir);
    }
}
