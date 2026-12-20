//! Config file import glue: the file dialog, reading a picked or dropped file, inlining the files an
//! `.ovpn` points to, and decoding a QR code from an image. The UI then passes the result to the
//! core's `import` / `unseal` RPCs exactly like the Mac app (`ConfigsView+Actions.swift`,
//! `OvpnFile.swift`), so no parsing of configs happens here.

use base64::Engine;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

/// Largest file the importer reads (configs, packages, images).
const MAX_FILE: u64 = 32 * 1024 * 1024;

const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "gif", "bmp", "webp"];

/// `pick_file(kind)`: the OS open dialog. `kind` = `config` (any file; configs are sniffed by
/// content like the Mac) or `image` (QR import). `None` when the user cancelled.
#[tauri::command]
pub async fn pick_file(app: AppHandle, kind: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app.dialog().file();
        if kind == "image" {
            dialog = dialog.add_filter("Images", IMAGE_EXTS);
        } else if kind == "backup" {
            dialog = dialog.add_filter("V2Open backup", &["json"]).add_filter("All files", &["*"]);
        } else if kind == "geo" {
            dialog = dialog.add_filter("Geo assets", &["db", "dat", "srs", "json"]).add_filter("All files", &["*"]);
        } else {
            dialog = dialog
                .add_filter("Configs", &["npvt", "npvs", "ovpn", "conf", "v2box", "v2open", "txt", "json", "yaml", "yml", "zip"])
                .add_filter("All files", &["*"]);
        }
        dialog.blocking_pick_file().and_then(|p| p.into_path().ok()).map(|p| p.display().to_string())
    })
    .await
    .ok()
    .flatten()
}

/// `save_file(name)`: the OS save dialog, suggesting `name`; the chosen path, or `None` when the
/// user cancelled. The UI then passes the path to a core RPC that writes it (`export_backup`, …).
#[tauri::command]
pub async fn save_file(app: AppHandle, name: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app.dialog().file().set_file_name(&name);
        if let Some(ext) = Path::new(&name).extension().and_then(|e| e.to_str()) {
            dialog = dialog.add_filter(ext.to_uppercase(), &[ext]);
        }
        dialog.blocking_save_file().and_then(|p| p.into_path().ok()).map(|p| p.display().to_string())
    })
    .await
    .ok()
    .flatten()
}

/// Files Tools may show in the file manager (Mac `ToolsView.pathRow`): only the core's own
/// `config.json` and `core.log`, never an arbitrary path from the page.
pub fn revealable(path: &str) -> bool {
    let p = Path::new(path);
    p.is_absolute() && matches!(p.file_name().and_then(|n| n.to_str()), Some("config.json" | "core.log"))
}

/// `reveal_path(path)`: selects `config.json` / `core.log` in the file manager, or opens its folder
/// when the file is not written yet. Error: `bad path`, or `could not open the folder`.
#[tauri::command]
pub fn reveal_path(app: AppHandle, path: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    if !revealable(&path) {
        return Err("bad path".into());
    }
    let p = Path::new(&path);
    let done = if p.exists() {
        app.opener().reveal_item_in_dir(p)
    } else {
        app.opener().open_path(p.parent().unwrap_or(p).display().to_string(), None::<&str>)
    };
    done.map_err(|_| "could not open the folder".to_string())
}

/// `save_text_file(name, text)`: asks where to save, then writes `text` there. Returns the path, or
/// `None` when the user cancelled. Error: the OS error text when the write fails.
#[tauri::command]
pub async fn save_text_file(app: AppHandle, name: String, text: String) -> Result<Option<String>, String> {
    let Some(path) = save_file(app, name).await else { return Ok(None) };
    write_text(Path::new(&path), &text)?;
    Ok(Some(path))
}

fn write_text(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| e.to_string())
}

/// `qr_svg(text)`: a QR code of `text` (a share link) as an SVG document, black modules on white
/// with a 4-module quiet zone, so it scans from the screen in either theme.
/// Error: `data too long` when the text does not fit a QR code.
#[tauri::command]
pub fn qr_svg(text: String) -> Result<String, String> {
    qr_svg_text(&text)
}

fn qr_svg_text(text: &str) -> Result<String, String> {
    let code = qrcode::QrCode::with_error_correction_level(text.as_bytes(), qrcode::EcLevel::M).map_err(|_| "data too long".to_string())?;
    let width = code.width();
    let size = width + 8;
    let mut path = String::new();
    for (i, color) in code.to_colors().iter().enumerate() {
        if *color == qrcode::Color::Dark {
            path.push_str(&format!("M{} {}h1v1h-1z", i % width + 4, i / width + 4));
        }
    }
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {size} {size}\" shape-rendering=\"crispEdges\"><rect width=\"{size}\" height=\"{size}\" fill=\"#fff\"/><path d=\"{path}\" fill=\"#000\"/></svg>"
    ))
}

/// `read_import_file(path)` → `{kind, text?, data?, file_name}`:
/// - `text`: links / JSON / Clash YAML / an `.ovpn` with its referenced files inlined, or the
///   text of a QR code when the file is an image → core `import {text, file_name}`
/// - `npv`: NPV Tunnel file (`text` when it is the text form, else base64 `data`) → `import`
/// - `sealed`: a V2Box / V2Open package (zip or `V2OPEN1`), base64 `data` → `unseal`
///
/// Errors: `file not found`, `file is too large`, `no QR code found`, `unsupported file`.
#[tauri::command]
pub async fn read_import_file(path: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || read_import(Path::new(&path)))
        .await
        .map_err(|_| "internal error".to_string())?
}

fn read_import(path: &Path) -> Result<Value, String> {
    let meta = std::fs::metadata(path).map_err(|_| "file not found".to_string())?;
    if meta.len() > MAX_FILE {
        return Err("file is too large".into());
    }
    let bytes = std::fs::read(path).map_err(|_| "file not found".to_string())?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    classify(&bytes, &ext, &name, path.parent())
}

/// The pure part of [`read_import`], testable without files on disk (except `.ovpn` siblings).
pub fn classify(bytes: &[u8], ext: &str, name: &str, folder: Option<&Path>) -> Result<Value, String> {
    let b64 = || base64::engine::general_purpose::STANDARD.encode(bytes);
    if IMAGE_EXTS.contains(&ext) || looks_like_image(bytes) {
        let text = decode_qr(bytes)?;
        return Ok(json!({"kind": "text", "text": text, "file_name": ""}));
    }
    if bytes.starts_with(b"V2OPEN1") || bytes.starts_with(b"PK") {
        return Ok(json!({"kind": "sealed", "data": b64(), "file_name": name}));
    }
    let text = std::str::from_utf8(bytes).ok();
    if is_npv(bytes, ext, text) {
        if let Some(t) = text.filter(|t| is_npv_text(t)) {
            return Ok(json!({"kind": "npv", "text": t, "file_name": name}));
        }
        return Ok(json!({"kind": "npv", "data": b64(), "file_name": name}));
    }
    let Some(text) = text else {
        return Err("unsupported file".into());
    };
    let text = text.trim_start_matches('\u{feff}');
    if is_ovpn(text, ext) {
        let stem = Path::new(name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        return Ok(json!({"kind": "text", "text": inline_ovpn(text, &stem, folder), "file_name": name}));
    }
    Ok(json!({"kind": "text", "text": text, "file_name": name}))
}

fn looks_like_image(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, b'P', b'N', b'G']) || bytes.starts_with(&[0xFF, 0xD8, 0xFF]) || bytes.starts_with(b"GIF8")
}

pub fn is_npv_text(text: &str) -> bool {
    let t = text.trim();
    t.starts_with("NPVT1") || t.starts_with("NPVTSUB1") || t.starts_with("NPVO1") || t.starts_with("NPVS")
}

fn is_npv(bytes: &[u8], ext: &str, text: Option<&str>) -> bool {
    ext == "npvt" || ext == "npvs" || bytes.starts_with(b"NPVT") || bytes.starts_with(b"NPVS") || bytes.starts_with(b"NPVO") || text.is_some_and(is_npv_text)
}

/// Same test as the Mac's `OvpnFile.isOvpn`.
pub fn is_ovpn(text: &str, ext: &str) -> bool {
    if ext == "ovpn" {
        return true;
    }
    let lines: Vec<String> = text.lines().map(|l| l.trim().to_lowercase()).collect();
    let has_remote = lines.iter().any(|l| l.starts_with("remote "));
    let is_client = lines.iter().any(|l| l == "client" || l == "tls-client" || l.starts_with("dev tun") || l == "<ca>");
    has_remote && is_client && !text.contains("[Interface]")
}

const OVPN_FILE_DIRECTIVES: &[&str] = &["ca", "cert", "key", "tls-auth", "tls-crypt", "tls-crypt-v2", "extra-certs", "pkcs12", "auth-user-pass"];

/// Port of the Mac's `OvpnFile.inlined`: every file the config references (`ca ca.crt`, …) is read
/// from next to the config and put inline, and the file name becomes a name hint.
pub fn inline_ovpn(text: &str, stem: &str, folder: Option<&Path>) -> String {
    let mut out: Vec<String> = Vec::new();
    if !text.contains("V2Open-Name:") && !stem.is_empty() {
        out.push(format!("# V2Open-Name: {stem}"));
    }
    let mut inside = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('<') && line.ends_with('>') {
            inside = !line.starts_with("</");
            out.push(raw.to_string());
            continue;
        }
        if inside || line.starts_with('#') || line.starts_with(';') {
            out.push(raw.to_string());
            continue;
        }
        let words = split_words(line);
        let Some(first) = words.first() else {
            out.push(raw.to_string());
            continue;
        };
        let key = first.strip_prefix("--").unwrap_or(first).to_lowercase();
        let body = if OVPN_FILE_DIRECTIVES.contains(&key.as_str()) && words.len() > 1 && words[1].to_lowercase() != "[inline]" {
            read_sibling(&words[1], &key, folder)
        } else {
            None
        };
        let Some(body) = body else {
            out.push(raw.to_string());
            continue;
        };
        out.push(format!("<{key}>"));
        out.push(body.trim_matches(|c| c == '\n' || c == '\r').to_string());
        out.push(format!("</{key}>"));
        if key == "tls-auth" && words.len() > 2 && (words[2] == "0" || words[2] == "1") {
            out.push(format!("key-direction {}", words[2]));
        }
    }
    out.join("\n") + "\n"
}

fn read_sibling(path: &str, key: &str, folder: Option<&Path>) -> Option<String> {
    let file = if Path::new(path).is_absolute() { PathBuf::from(path) } else { folder?.join(path) };
    let data = std::fs::read(file).ok()?;
    if data.is_empty() || data.len() >= 512 * 1024 {
        return None;
    }
    if key == "pkcs12" {
        let b64 = base64::engine::general_purpose::STANDARD.encode(&data);
        let lines: Vec<&str> = b64.as_bytes().chunks(64).map(|c| std::str::from_utf8(c).unwrap_or("")).collect();
        return Some(lines.join("\n"));
    }
    String::from_utf8(data).ok()
}

/// Splits a config line into words, honouring double quotes.
fn split_words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let (mut quoted, mut started) = (false, false);
    for c in line.chars() {
        if c == '"' {
            quoted = !quoted;
            started = true;
        } else if c.is_whitespace() && !quoted {
            if started {
                words.push(std::mem::take(&mut current));
                started = false;
            }
        } else {
            current.push(c);
            started = true;
        }
    }
    if started {
        words.push(current);
    }
    words
}

/// The text of the first QR code found in an image. Large photos are scaled down first (the
/// detector is quadratic-ish and a phone screenshot is plenty).
pub fn decode_qr(bytes: &[u8]) -> Result<String, String> {
    let img = image::load_from_memory(bytes).map_err(|_| "no QR code found".to_string())?;
    let mut tries = vec![img.to_luma8()];
    let (w, h) = (tries[0].width(), tries[0].height());
    if w.max(h) > 1600 {
        tries.insert(0, img.resize(1600, 1600, image::imageops::FilterType::Triangle).to_luma8());
    }
    for gray in tries {
        let (w, h) = (gray.width() as usize, gray.height() as usize);
        let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| gray.get_pixel(x as u32, y as u32).0[0]);
        for grid in prepared.detect_grids() {
            if let Ok((_, text)) = grid.decode() {
                let text = text.trim().to_string();
                if !text.is_empty() {
                    return Ok(text);
                }
            }
        }
    }
    Err("no QR code found".into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_core_files_are_revealable() {
        let base = std::env::temp_dir();
        assert!(revealable(&base.join("config.json").display().to_string()));
        assert!(revealable(&base.join("core.log").display().to_string()));
        assert!(!revealable("config.json"));
        assert!(!revealable(&base.join("secrets.txt").display().to_string()));
        assert!(!revealable(""));
    }

    use super::*;

    #[test]
    fn qr_svg_round_trips_through_the_decoder() {
        let link = "vless://00000000-0000-0000-0000-000000000000@example.com:443?security=tls#Test";
        let svg = qr_svg_text(link).unwrap();
        assert!(svg.starts_with("<svg") && svg.contains("fill=\"#000\""));
        // Rasterise the path (one pixel per module, scaled 4x) and decode it again.
        let code = qrcode::QrCode::with_error_correction_level(link.as_bytes(), qrcode::EcLevel::M).unwrap();
        let w = code.width() as u32 + 8;
        let mut img = image::GrayImage::from_pixel(w * 4, w * 4, image::Luma([255]));
        for part in svg.split('M').skip(1) {
            let mut nums = part.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse::<u32>().unwrap());
            let (x, y) = (nums.next().unwrap(), nums.next().unwrap());
            for dx in 0..4 {
                for dy in 0..4 {
                    img.put_pixel(x * 4 + dx, y * 4 + dy, image::Luma([0]));
                }
            }
        }
        let mut prepared = rqrr::PreparedImage::prepare(img);
        let grids = prepared.detect_grids();
        assert_eq!(grids.len(), 1);
        assert_eq!(grids[0].decode().unwrap().1, link);
        assert_eq!(qr_svg_text(&"x".repeat(5000)), Err("data too long".to_string()));
    }

    #[test]
    fn write_text_saves_and_reports_errors() {
        let dir = std::env::temp_dir().join(format!("v2open-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("logs.txt");
        write_text(&file, "hello").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "hello");
        assert!(write_text(&dir.join("missing").join("x.txt"), "x").is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn ovpn_detection_matches_the_mac() {
        assert!(is_ovpn("anything", "ovpn"));
        assert!(is_ovpn("client\nremote example.com 1194\n", "conf"));
        assert!(!is_ovpn("[Interface]\nclient\nremote x 1\n", "conf"));
        assert!(!is_ovpn("vless://x", "txt"));
    }

    #[test]
    fn ovpn_inlines_sibling_files_and_names_the_config() {
        let dir = std::env::temp_dir().join(format!("v2open-ovpn-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ca.crt"), "-----BEGIN CERTIFICATE-----\nAAA\n-----END CERTIFICATE-----\n").unwrap();
        let out = inline_ovpn("client\nremote example.com 1194\nca ca.crt\ntls-auth \"missing.key\" 1\n", "Work", Some(&dir));
        assert!(out.starts_with("# V2Open-Name: Work\n"));
        assert!(out.contains("<ca>\n-----BEGIN CERTIFICATE-----\nAAA\n-----END CERTIFICATE-----\n</ca>"));
        // A missing file stays as it was.
        assert!(out.contains("tls-auth \"missing.key\" 1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn classify_sniffs_packages_npv_and_text() {
        assert_eq!(classify(b"PK\x03\x04rest", "v2box", "a.v2box", None).unwrap()["kind"], "sealed");
        assert_eq!(classify(b"V2OPEN1xyz", "", "b", None).unwrap()["kind"], "sealed");
        let npv = classify(b"NPVT1abc", "txt", "c.txt", None).unwrap();
        assert_eq!(npv["kind"], "npv");
        assert_eq!(npv["text"], "NPVT1abc");
        assert_eq!(classify(&[b'N', b'P', b'V', b'T', 0xff, 0x00], "npvt", "d.npvt", None).unwrap()["kind"], "npv");
        let text = classify("\u{feff}vless://example".as_bytes(), "txt", "e.txt", None).unwrap();
        assert_eq!(text["kind"], "text");
        assert_eq!(text["text"], "vless://example");
        assert_eq!(text["file_name"], "e.txt");
        assert_eq!(classify(&[0xff, 0xfe, 0x00], "bin", "f", None).unwrap_err(), "unsupported file");
    }

    #[test]
    fn decodes_a_qr_code_from_a_png() {
        let code = qrcode::QrCode::new(b"vless://00000000-0000-0000-0000-000000000000@example.com:443#QR").unwrap();
        let img = code.render::<image::Luma<u8>>().min_dimensions(300, 300).build();
        let mut png = Vec::new();
        image::DynamicImage::ImageLuma8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let out = classify(&png, "png", "qr.png", None).unwrap();
        assert_eq!(out["kind"], "text");
        assert_eq!(out["text"], "vless://00000000-0000-0000-0000-000000000000@example.com:443#QR");
    }

    #[test]
    fn image_without_qr_is_a_clear_error() {
        let mut png = Vec::new();
        let img = image::GrayImage::from_pixel(32, 32, image::Luma([255]));
        image::DynamicImage::ImageLuma8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        assert_eq!(classify(&png, "png", "g.png", None).unwrap_err(), "no QR code found");
    }
}
