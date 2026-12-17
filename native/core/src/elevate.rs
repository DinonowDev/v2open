//! Root commands with one admin password per app run (macOS).
//!
//! Every `do shell script … with administrator privileges` runs in a new `osascript` process, and
//! macOS does not share the authorization between processes: the TUN start, stopping a stuck
//! tunnel, the kill switch, the ping tunnel and OpenVPN each asked for the password again (three
//! prompts for one connect was common). Instead, the first root command of a run starts a small
//! root helper with one prompt; later commands go to it without asking.
//!
//! The helper lives only while the app process (`APP_PID`) lives. It takes requests from a private
//! folder in the user's temp dir (0700). A request is `<seq>.req` holding a MAC line and the
//! command; the MAC is SHA-256 over a random secret (known only to this process and the helper),
//! the sequence number and the command's hash, with the secret at both ends (no length
//! extension). Sequence numbers must grow, so a copied request can't be replayed. Answers go to
//! `out/`, created by root: the user can read them but nobody else can plant a symlink there.

use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

/// Shown in the one admin prompt of a run.
pub const PROMPT: &str = "V2Open needs your administrator password to manage the VPN tunnel. It will not ask again until you quit V2Open.";
/// Error when the admin prompt was cancelled (or failed without a message).
pub const DENIED: &str = "admin permission was denied";
/// Error when the helper stopped while a command was waiting for it.
pub const HELPER_GONE: &str = "the admin helper stopped";
/// The longest a root command may run (OpenVPN's script waits for its tunnel).
const TIMEOUT: Duration = Duration::from_secs(90);

/// What a root command printed and its exit code.
#[derive(Debug, Clone)]
pub struct RootOutput {
    pub code: i32,
    /// Kept for diagnostics and tests; the callers so far only need the code and stderr.
    #[allow(dead_code)]
    pub stdout: String,
    pub stderr: String,
}

impl RootOutput {
    pub fn success(&self) -> bool {
        self.code == 0
    }
}

pub struct Helper {
    dir: PathBuf,
    secret: String,
    seq: u64,
}

static HELPER: Mutex<Option<Helper>> = Mutex::new(None);

/// Runs `command` (a bash command line) as root. The first call of a run (or after the helper
/// stopped) shows the admin prompt; errors with [`DENIED`] or the prompt's error when it fails.
pub fn run(command: &str) -> Result<RootOutput, String> {
    let mut guard = HELPER.lock().unwrap_or_else(|e| e.into_inner());
    if guard.as_ref().map_or(true, |h| !h.alive()) {
        *guard = None;
        let dir = std::env::temp_dir().join(format!("v2open-root-{}", std::process::id()));
        *guard = Some(Helper::launch(&dir, std::process::id(), osascript_start)?);
    }
    let helper = guard.as_mut().expect("helper");
    let result = helper.run(command, TIMEOUT);
    if matches!(&result, Err(e) if e == HELPER_GONE) {
        *guard = None;
    }
    result
}

/// Starts the helper script as root through the admin prompt.
fn osascript_start(script: &Path) -> Result<(), String> {
    let osa = crate::platform::osa_run_bash_script(script, PROMPT);
    let out = std::process::Command::new("osascript").arg("-e").arg(osa).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(if err.is_empty() || err.contains("-128") { DENIED.into() } else { err })
}

fn sha_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The request MAC; the helper computes the same with `shasum` (see [`script`]).
pub fn mac(secret: &str, seq: u64, command: &str) -> String {
    sha_hex(format!("{secret}\n{seq}\n{}\n{secret}", sha_hex(command.as_bytes())).as_bytes())
}

/// Whether a process exists (a root one answers `EPERM` to an unprivileged signal 0).
fn pid_exists(pid: i32) -> bool {
    pid > 0 && (unsafe { libc::kill(pid, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
}

impl Helper {
    /// Writes the helper script to `dir`, starts it with `start` (the admin prompt in the app,
    /// plain `bash` in tests) and waits for it to report its pid. `app_pid`: the helper exits
    /// once that process is gone.
    pub fn launch(dir: &Path, app_pid: u32, start: impl FnOnce(&Path) -> Result<(), String>) -> Result<Helper, String> {
        let _ = fs::remove_dir_all(dir);
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
        }
        let mut raw = [0u8; 32];
        getrandom::getrandom(&mut raw).map_err(|e| e.to_string())?;
        let secret: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        let path = dir.join("helper.sh");
        write_private(&path, script(dir, &secret, app_pid).as_bytes())?;
        let started = start(&path);
        // The running bash has read the whole script; the secret must not stay on disk.
        let _ = fs::remove_file(&path);
        started?;
        let helper = Helper { dir: dir.to_path_buf(), secret, seq: 0 };
        let deadline = Instant::now() + Duration::from_secs(5);
        while !helper.alive() {
            if Instant::now() > deadline {
                return Err(HELPER_GONE.into());
            }
            thread::sleep(Duration::from_millis(50));
        }
        Ok(helper)
    }

    fn pid(&self) -> i32 {
        fs::read_to_string(self.dir.join("out/pid")).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
    }

    pub fn alive(&self) -> bool {
        pid_exists(self.pid())
    }

    /// Sends `command` and waits up to `timeout` for its exit code.
    pub fn run(&mut self, command: &str, timeout: Duration) -> Result<RootOutput, String> {
        self.seq += 1;
        let seq = self.seq;
        self.send(seq, &mac(&self.secret, seq, command), command)?;
        self.wait(seq, timeout)
    }

    /// Writes a request (tests also send forged ones through it).
    pub fn send(&self, seq: u64, mac: &str, command: &str) -> Result<(), String> {
        let tmp = self.dir.join(format!("{seq}.tmp"));
        write_private(&tmp, format!("{mac}\n{command}").as_bytes())?;
        fs::rename(&tmp, self.dir.join(format!("{seq}.req"))).map_err(|e| e.to_string())
    }

    pub fn wait(&self, seq: u64, timeout: Duration) -> Result<RootOutput, String> {
        let out = self.dir.join("out");
        let code_path = out.join(format!("{seq}.code"));
        let deadline = Instant::now() + timeout;
        let mut checks = 0u32;
        loop {
            if let Ok(text) = fs::read_to_string(&code_path) {
                if let Ok(code) = text.trim().parse::<i32>() {
                    let read = |ext: &str| fs::read_to_string(out.join(format!("{seq}.{ext}"))).unwrap_or_default();
                    return Ok(RootOutput { code, stdout: read("out"), stderr: read("err") });
                }
            }
            checks += 1;
            if checks % 20 == 0 && !self.alive() {
                return Err(HELPER_GONE.into());
            }
            if Instant::now() > deadline {
                return Err("the admin helper did not answer".into());
            }
            thread::sleep(Duration::from_millis(25));
        }
    }

    /// Sequence number of the last request sent.
    #[cfg(test)]
    pub fn last_seq(&self) -> u64 {
        self.seq
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|e| e.to_string())?;
    file.write_all(bytes).map_err(|e| e.to_string())
}

/// The helper's bash script. It backgrounds its loop and exits, so `osascript` returns at once.
pub fn script(dir: &Path, secret: &str, app_pid: u32) -> String {
    let dir = crate::platform::sh_path(dir);
    format!(
        r#"#!/bin/bash
DIR={dir}
OUT="$DIR/out"
SECRET='{secret}'
APP_PID={app_pid}
cd / || exit 1
rm -rf "$OUT"
mkdir -m 0755 "$OUT" || exit 1
(
  trap '' HUP
  exec </dev/null >/dev/null 2>&1
  LAST=0
  while kill -0 "$APP_PID" 2>/dev/null; do
    for REQ in "$DIR"/*.req; do
      [ -f "$REQ" ] || continue
      SEQ=${{REQ##*/}}
      SEQ=${{SEQ%.req}}
      DATA=$(cat -- "$REQ"; echo x)
      DATA=${{DATA%x}}
      rm -f -- "$REQ"
      case "$SEQ" in ''|*[!0-9]*) continue ;; esac
      rm -f "$OUT"/*.code "$OUT"/*.out "$OUT"/*.err "$OUT"/*.tmp
      MAC=${{DATA%%$'\n'*}}
      CMD=${{DATA#*$'\n'}}
      HASH=$(printf '%s' "$CMD" | /usr/bin/shasum -a 256 | /usr/bin/cut -c1-64)
      WANT=$(printf '%s\n%s\n%s\n%s' "$SECRET" "$SEQ" "$HASH" "$SECRET" | /usr/bin/shasum -a 256 | /usr/bin/cut -c1-64)
      if [ "$MAC" = "$WANT" ] && [ "$SEQ" -gt "$LAST" ]; then
        LAST=$SEQ
        /bin/bash -c "$CMD" >"$OUT/$SEQ.out" 2>"$OUT/$SEQ.err" </dev/null
        CODE=$?
      else
        echo "rejected" >"$OUT/$SEQ.err"
        CODE=126
      fi
      echo "$CODE" >"$OUT/$SEQ.tmp"
      mv -f "$OUT/$SEQ.tmp" "$OUT/$SEQ.code"
    done
    sleep 0.1
  done
  rm -rf "$OUT"
) &
echo $! >"$OUT/pid"
disown || true
exit 0
"#
    )
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("v2open-elevate-{name}-{}", std::process::id()))
    }

    /// The helper without root: started with plain bash, it runs commands as the current user.
    fn plain(dir: &Path, app_pid: u32) -> Helper {
        Helper::launch(dir, app_pid, |script| {
            let ok = Command::new("bash").arg(script).status().map_err(|e| e.to_string())?.success();
            if ok { Ok(()) } else { Err("start failed".into()) }
        })
        .expect("helper starts")
    }

    #[test]
    fn script_is_valid_bash() {
        let path = temp("syntax").with_extension("sh");
        fs::write(&path, script(Path::new("/tmp/v2 open/x"), "ab12", 1)).unwrap();
        let ok = Command::new("bash").arg("-n").arg(&path).status().unwrap().success();
        let _ = fs::remove_file(&path);
        assert!(ok);
    }

    #[test]
    fn runs_commands_and_rejects_forged_or_replayed_ones() {
        let dir = temp("run");
        let mut app = Command::new("sleep").arg("60").stdout(Stdio::null()).spawn().unwrap();
        let mut helper = plain(&dir, app.id());
        assert!(!dir.join("helper.sh").exists(), "the secret is not left on disk");

        let out = helper.run("echo hi; echo oops >&2; exit 3", Duration::from_secs(10)).unwrap();
        assert_eq!((out.code, out.stdout.as_str(), out.stderr.as_str()), (3, "hi\n", "oops\n"));
        let out = helper.run("printf '%s' \"a'b $HOME\"\n\n", Duration::from_secs(10)).unwrap();
        assert!(out.success());
        assert!(out.stdout.starts_with("a'b /"), "{}", out.stdout);

        // Wrong secret.
        let seq = helper.last_seq() + 1;
        helper.send(seq, &mac("not-the-secret", seq, "echo pwned"), "echo pwned").unwrap();
        let out = helper.wait(seq, Duration::from_secs(10)).unwrap();
        assert_eq!(out.code, 126);
        assert!(out.stdout.is_empty());

        // A valid request copied and sent again with an old sequence number.
        let old = helper.last_seq() - 1;
        let forged = mac(&helper.secret, old, "echo again");
        helper.send(old, &forged, "echo again").unwrap();
        assert_eq!(helper.wait(old, Duration::from_secs(10)).unwrap().code, 126, "replay");

        // A changed command under a valid MAC.
        let seq = helper.last_seq() + 10;
        helper.send(seq, &mac(&helper.secret, seq, "echo ok"), "echo ok; echo pwned").unwrap();
        assert_eq!(helper.wait(seq, Duration::from_secs(10)).unwrap().code, 126, "tampered");

        // Still works after rejections (the next valid number is above the last accepted one).
        helper.seq = seq;
        assert!(helper.run("true", Duration::from_secs(10)).unwrap().success());

        // The helper exits with the app.
        let _ = app.kill();
        let _ = app.wait();
        let deadline = Instant::now() + Duration::from_secs(5);
        while helper.alive() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50));
        }
        assert!(!helper.alive(), "helper outlived the app");
        assert_eq!(helper.run("true", Duration::from_secs(5)).unwrap_err(), HELPER_GONE);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_start_reports_its_error() {
        let dir = temp("deny");
        let err = Helper::launch(&dir, std::process::id(), |_| Err(DENIED.to_string())).err().unwrap();
        assert_eq!(err, DENIED);
        assert!(!dir.join("helper.sh").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
