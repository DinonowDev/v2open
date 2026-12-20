//! The Wi-Fi network name (SSID) on Windows and Linux, so On Demand rules that name networks
//! (`on_demand_text` lines like `wifi,Home|Office,disconnect`, see `demand_action`) work on the
//! desktop as on the Mac. `platform::status` asks for it when the default route is a Wi-Fi
//! interface; `tick` then applies On Demand with it.
//!
//! The parsers are pure and unit tested on every OS. Windows: `netsh wlan show interfaces`.
//! Linux: `nmcli` (NetworkManager), then `iwgetid -r` (wireless-tools).

#![cfg_attr(not(any(target_os = "windows", target_os = "linux")), allow(dead_code))]

/// The SSID from `netsh wlan show interfaces`: the first `SSID : name` line (not `BSSID` /
/// `AP BSSID`). Only the field name `SSID` is matched, so a localized Windows (where `State` is
/// translated) still works; a disconnected interface prints no SSID line.
pub fn parse_netsh_ssid(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        if !key.trim().eq_ignore_ascii_case("SSID") {
            return None;
        }
        let value = value.trim();
        (!value.is_empty()).then(|| value.to_string())
    })
}

/// The active SSID from `nmcli -t -f ACTIVE,SSID dev wifi list` (terse: `yes:Home`, `no:Cafe`).
/// Terse mode escapes `:` as `\:` and `\` as `\\` inside values.
pub fn parse_nmcli_ssid(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let fields = split_terse(line);
        if fields.len() < 2 || !fields[0].eq_ignore_ascii_case("yes") {
            return None;
        }
        let ssid = fields[1].trim().to_string();
        (!ssid.is_empty() && ssid != "--").then_some(ssid)
    })
}

/// The SSID from `iwgetid -r` (the name alone, or nothing when not associated).
pub fn parse_iwgetid(text: &str) -> Option<String> {
    let ssid = text.lines().next().unwrap_or("").trim();
    (!ssid.is_empty()).then(|| ssid.to_string())
}

/// Splits one line of nmcli's terse output on unescaped `:`, unescaping `\:` and `\\`.
fn split_terse(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    fields.last_mut().unwrap().push(next);
                }
            }
            ':' => fields.push(String::new()),
            _ => fields.last_mut().unwrap().push(c),
        }
    }
    fields
}

/// Runs a tool without a console window (Windows) and with untranslated output; "" on failure.
fn run(bin: &str, args: &[&str]) -> String {
    let mut cmd = crate::platform::cmd(bin);
    cmd.args(args).env("LC_ALL", "C").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    match cmd.output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).to_string(),
        _ => String::new(),
    }
}

fn lookup() -> Option<String> {
    if cfg!(target_os = "windows") {
        return parse_netsh_ssid(&run("netsh", &["wlan", "show", "interfaces"]));
    }
    if cfg!(target_os = "linux") {
        // `--rescan no`: use the cached scan; a rescan every call is slow and drains power.
        return parse_nmcli_ssid(&run("nmcli", &["-t", "-f", "ACTIVE,SSID", "dev", "wifi", "list", "--rescan", "no"]))
            .or_else(|| parse_iwgetid(&run("iwgetid", &["-r"])));
    }
    None
}

/// The current Wi-Fi SSID ("" when not on Wi-Fi or the tool is missing). Cached for 10 s, since
/// `tick` asks every few seconds and each lookup starts a process.
pub fn ssid() -> String {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<(Instant, String)>> = Mutex::new(None);
    if let Ok(guard) = CACHE.lock() {
        if let Some((at, value)) = guard.as_ref() {
            if at.elapsed() < Duration::from_secs(10) {
                return value.clone();
            }
        }
    }
    let value = lookup().unwrap_or_default();
    if let Ok(mut guard) = CACHE.lock() {
        *guard = Some((Instant::now(), value.clone()));
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    const NETSH_CONNECTED: &str = "\r\nThere is 1 interface on the system: \r\n\r\n    Name                   : Wi-Fi\r\n    Description            : Intel(R) Wi-Fi 6 AX201 160MHz\r\n    GUID                   : 0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0\r\n    Physical address       : aa:bb:cc:dd:ee:ff\r\n    Interface type         : Primary\r\n    State                  : connected\r\n    SSID                   : Home Net: 5G\r\n    AP BSSID               : 11:22:33:44:55:66\r\n    Band                   : 5 GHz\r\n    Network type           : Infrastructure\r\n    Radio type             : 802.11ax\r\n    Signal                 : 92%\r\n\r\n    Hosted network status  : Not available\r\n";

    const NETSH_DISCONNECTED: &str = "There is 1 interface on the system: \n\n    Name                   : Wi-Fi\n    State                  : disconnected\n    Radio status           : Hardware On\n";

    const NETSH_GERMAN: &str = "Es ist 1 Schnittstelle auf dem System vorhanden:\n\n    Name                   : WLAN\n    Status                 : Verbunden\n    SSID                   : Büro\n    BSSID                  : 11:22:33:44:55:66\n";

    const NETSH_NO_SERVICE: &str = "The Wireless AutoConfig Service (wlansvc) is not running.\n";

    #[test]
    fn netsh_reads_the_ssid_line_not_bssid() {
        assert_eq!(parse_netsh_ssid(NETSH_CONNECTED).as_deref(), Some("Home Net: 5G"));
        assert_eq!(parse_netsh_ssid(NETSH_GERMAN).as_deref(), Some("Büro"));
    }

    #[test]
    fn netsh_without_ssid_is_none() {
        assert_eq!(parse_netsh_ssid(NETSH_DISCONNECTED), None);
        assert_eq!(parse_netsh_ssid(NETSH_NO_SERVICE), None);
        assert_eq!(parse_netsh_ssid(""), None);
        assert_eq!(parse_netsh_ssid("    SSID                   : \n"), None);
    }

    #[test]
    fn nmcli_picks_the_active_network_and_unescapes() {
        let text = "no:Cafe\nyes:Home\\:Net \\\\ 5G\nno:\nno:Neighbour\n";
        assert_eq!(parse_nmcli_ssid(text).as_deref(), Some("Home:Net \\ 5G"));
        assert_eq!(parse_nmcli_ssid("no:Cafe\nno:Other\n"), None);
        assert_eq!(parse_nmcli_ssid("yes:\n"), None);
        assert_eq!(parse_nmcli_ssid("yes:--\n"), None);
        assert_eq!(parse_nmcli_ssid(""), None);
    }

    #[test]
    fn iwgetid_is_the_bare_name() {
        assert_eq!(parse_iwgetid("Home\n").as_deref(), Some("Home"));
        assert_eq!(parse_iwgetid("\n"), None);
        assert_eq!(parse_iwgetid(""), None);
    }

    #[test]
    fn terse_split_keeps_escaped_colons() {
        assert_eq!(split_terse("a:b\\:c:d"), vec!["a", "b:c", "d"]);
        assert_eq!(split_terse("x"), vec!["x"]);
    }
}
