//! In-process .zip for .v2box packages, so no `zip` / `unzip` binary is needed (Android and iOS
//! have none). Writing uses deflate plus the traditional PKWARE password scheme (ZipCrypto), the
//! same format `zip -P` produced before, which V2Box and every unzip tool open. Reading goes
//! through the `zip` crate, which also opens archives other apps made.

use std::io::{Cursor, Read};
use std::time::{SystemTime, UNIX_EPOCH};

fn crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *slot = c;
    }
    table
}

fn crc32(table: &[u32; 256], data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

/// PKWARE traditional encryption (APPNOTE 6.1).
struct Keys<'t> {
    k: [u32; 3],
    table: &'t [u32; 256],
}

impl<'t> Keys<'t> {
    fn new(password: &[u8], table: &'t [u32; 256]) -> Self {
        let mut keys = Keys { k: [0x1234_5678, 0x2345_6789, 0x3456_7890], table };
        for &b in password {
            keys.update(b);
        }
        keys
    }

    fn update(&mut self, b: u8) {
        let t = self.table;
        self.k[0] = t[((self.k[0] ^ b as u32) & 0xFF) as usize] ^ (self.k[0] >> 8);
        self.k[1] = self.k[1].wrapping_add(self.k[0] & 0xFF).wrapping_mul(134_775_813).wrapping_add(1);
        self.k[2] = t[((self.k[2] ^ (self.k[1] >> 24)) & 0xFF) as usize] ^ (self.k[2] >> 8);
    }

    fn encrypt(&mut self, plain: u8) -> u8 {
        let temp = (self.k[2] | 2) as u16;
        let cipher = plain ^ ((temp.wrapping_mul(temp ^ 1)) >> 8) as u8;
        self.update(plain);
        cipher
    }
}

/// MS-DOS date and time (local fields as UTC; zip has no time zone).
fn dos_time(now: SystemTime) -> (u16, u16) {
    let secs = now.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    if year < 1980 {
        return (0, (1 << 5) | 1);
    }
    let time = ((rem / 3600) << 11) | (((rem % 3600) / 60) << 5) | ((rem % 60) / 2);
    let date = ((year - 1980) << 9) | (month << 5) | day;
    (time as u16, date as u16)
}

/// Builds a zip of `(name, body)` entries, deflated, and password-protected when `password` is set.
pub fn write(entries: &[(String, Vec<u8>)], password: &str) -> Vec<u8> {
    let table = crc_table();
    let (time, date) = dos_time(SystemTime::now());
    let flags: u16 = if password.is_empty() { 0 } else { 1 };
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, body) in entries {
        let crc = crc32(&table, body);
        let mut data = miniz_oxide::deflate::compress_to_vec(body, 6);
        if !password.is_empty() {
            let mut keys = Keys::new(password.as_bytes(), &table);
            let mut header = [0u8; 12];
            let _ = getrandom::getrandom(&mut header[..11]);
            header[11] = (crc >> 24) as u8;
            let mut sealed = Vec::with_capacity(12 + data.len());
            sealed.extend(header.iter().map(|&b| keys.encrypt(b)));
            sealed.extend(data.iter().map(|&b| keys.encrypt(b)));
            data = sealed;
        }
        let offset = out.len() as u32;
        let fields = |buf: &mut Vec<u8>| {
            buf.extend_from_slice(&20u16.to_le_bytes()); // version needed
            buf.extend_from_slice(&flags.to_le_bytes());
            buf.extend_from_slice(&8u16.to_le_bytes()); // deflate
            buf.extend_from_slice(&time.to_le_bytes());
            buf.extend_from_slice(&date.to_le_bytes());
            buf.extend_from_slice(&crc.to_le_bytes());
            buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
            buf.extend_from_slice(&(body.len() as u32).to_le_bytes());
            buf.extend_from_slice(&(name.len() as u16).to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes()); // extra length
        };
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        fields(&mut out);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&data);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&((3u16 << 8) | 20).to_le_bytes()); // made by: Unix, 2.0
        fields(&mut central);
        central.extend_from_slice(&0u16.to_le_bytes()); // comment length
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
        central.extend_from_slice(&(0o100644u32 << 16).to_le_bytes()); // -rw-r--r--
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Every file in the archive as `(path, body)`. Encrypted entries need `password`; a wrong one,
/// or bytes that are not a zip, give `Err`.
/// Most one archive may unpack to, and most entries: a small hostile `.v2box` can't fill memory.
pub const MAX_UNPACKED: u64 = 64 * 1024 * 1024;
pub const MAX_ENTRIES: usize = 4096;

pub fn read(bytes: &[u8], password: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    if archive.len() > MAX_ENTRIES {
        return Err("archive is too large".into());
    }
    let mut files = Vec::new();
    let mut total: u64 = 0;
    for i in 0..archive.len() {
        let mut entry = if archive.by_index_raw(i).map(|e| e.encrypted()).unwrap_or(false) {
            archive.by_index_decrypt(i, password.as_bytes()).map_err(|e| e.to_string())?
        } else {
            archive.by_index(i).map_err(|e| e.to_string())?
        };
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().to_string();
        let mut body = Vec::new();
        (&mut entry).take(MAX_UNPACKED - total + 1).read_to_end(&mut body).map_err(|e| e.to_string())?;
        total += body.len() as u64;
        if total > MAX_UNPACKED {
            return Err("archive is too large".into());
        }
        files.push((name, body));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zip_bomb_is_refused() {
        let big = vec![0u8; (MAX_UNPACKED + 1) as usize];
        let packed = write(&[("bomb.txt".to_string(), big)], "");
        assert!(packed.len() < 1024 * 1024, "zeros compress well: {}", packed.len());
        assert_eq!(read(&packed, "").unwrap_err(), "archive is too large");
    }

    fn sample() -> Vec<(String, Vec<u8>)> {
        vec![
            ("manifest.json".into(), br#"{"format":"v2box"}"#.to_vec()),
            ("uris.txt".into(), b"vless://00000000-0000-0000-0000-000000000000@example.com:443#Demo".repeat(20)),
            ("empty.txt".into(), Vec::new()),
        ]
    }

    #[test]
    fn round_trip_plain_and_with_password() {
        for password in ["", "zip-pass"] {
            let zip = write(&sample(), password);
            assert_eq!(read(&zip, password).unwrap(), sample(), "password {password:?}");
        }
    }

    #[test]
    fn wrong_password_and_garbage_fail() {
        let zip = write(&sample(), "right");
        assert!(read(&zip, "wrong").is_err());
        assert!(read(b"not a zip at all", "").is_err());
    }

    #[test]
    fn known_crc_and_dos_date() {
        assert_eq!(crc32(&crc_table(), b"123456789"), 0xCBF4_3926);
        // 2024-02-29 13:45:30 UTC
        let (time, date) = dos_time(UNIX_EPOCH + std::time::Duration::from_secs(1_709_214_330));
        assert_eq!(date, ((2024 - 1980) << 9) | (2 << 5) | 29);
        assert_eq!(time, (13 << 11) | (45 << 5) | 15);
    }

    /// The system `unzip` (macOS, Linux CI) must open what we write, password and all, so .v2box
    /// files stay readable by V2Box and other tools; and we must read what `zip -P` writes.
    #[test]
    fn interoperates_with_system_zip_tools() {
        use std::process::Command;
        if Command::new("unzip").arg("-v").output().is_err() || Command::new("zip").arg("-v").output().is_err() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("v2open-zipper-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        let ours = dir.join("ours.zip");
        std::fs::write(&ours, write(&sample(), "zip-pass")).unwrap();
        let out = Command::new("unzip").args(["-P", "zip-pass", "-o"]).arg(&ours).arg("-d").arg(dir.join("x")).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(std::fs::read(dir.join("x/uris.txt")).unwrap(), sample()[1].1);

        let theirs = dir.join("theirs.zip");
        let out = Command::new("zip").current_dir(dir.join("x")).args(["-q", "-r", "-P", "zip-pass"]).arg(&theirs).arg(".").output().unwrap();
        assert!(out.status.success());
        let files = read(&std::fs::read(&theirs).unwrap(), "zip-pass").unwrap();
        assert!(files.iter().any(|(name, body)| name.ends_with("manifest.json") && body == &sample()[0].1), "{:?}", files.iter().map(|f| &f.0).collect::<Vec<_>>());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
