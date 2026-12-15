#!/usr/bin/env bash
# Automated UI check: build the dev app, run it in snapshot mode on a throw-away library and
# fail if any main page renders blank / at the wrong size, or Persian is not right-to-left.
# Needs a logged-in macOS GUI session (window server). Set V2OPEN_SKIP_UI=1 to skip.
# Screenshots + report.json are kept in $V2OPEN_UI_OUT (default: a temp folder, printed).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

if [[ "$(uname -s)" != "Darwin" || "${V2OPEN_SKIP_UI:-0}" == "1" ]]; then
  echo "test-ui: skipped"
  exit 0
fi
if ! launchctl print "gui/$(id -u)" >/dev/null 2>&1; then
  echo "test-ui: skipped (no GUI session)"
  exit 0
fi

"$ROOT/dev-macos.sh" build >/dev/null
EXE="$ROOT/V2Open-Dev.app/Contents/MacOS/V2Open"
OUT="${V2OPEN_UI_OUT:-$(mktemp -d "${TMPDIR:-/tmp}/v2open-ui.XXXXXX")}"
DATA="$(mktemp -d "${TMPDIR:-/tmp}/v2open-ui-data.XXXXXX")"
# Loopback subscription with a fake `subscription-userinfo` header (20 GiB plan, 5 GiB used,
# ~40 days left) so the Configs shots show the usage card. Never a real panel.
SUB_PORT_FILE="$DATA/sub-port"
python3 -I - "$SUB_PORT_FILE" <<'PY' &
import http.server, sys, time
GIB = 1 << 30
BODY = b"vless://11111111-2222-3333-4444-555555555555@example.com:443?security=tls&sni=example.com&type=ws&path=%2F#Sub VLESS\n"
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/plain")
        self.send_header("subscription-userinfo", f"upload={GIB}; download={4 * GIB}; total={20 * GIB}; expire={int(time.time()) + 40 * 86400 + 3600}")
        self.send_header("Content-Length", str(len(BODY)))
        self.end_headers()
        self.wfile.write(BODY)
    def log_message(self, *args):
        pass
server = http.server.HTTPServer(("127.0.0.1", 0), H)
open(sys.argv[1], "w").write(str(server.server_address[1]))
server.serve_forever()
PY
SUB_PID=$!
disown "$SUB_PID" 2>/dev/null || true
trap 'kill "$SUB_PID" 2>/dev/null; rm -rf "$DATA"' EXIT
for _ in $(seq 1 50); do [[ -s "$SUB_PORT_FILE" ]] && break; sleep 0.1; done
SUB_URL=""
[[ -s "$SUB_PORT_FILE" ]] && SUB_URL="http://127.0.0.1:$(cat "$SUB_PORT_FILE")/sub"

set +e
# Ignore saved window state: a window minimized in an earlier run (or in the dev app) otherwise
# reopens minimized and every page fails with "no window".
V2OPEN_UI_SNAPSHOT="$OUT" V2OPEN_DATA_DIR="$DATA" V2OPEN_UI_SUB_URL="$SUB_URL" "$EXE" -ApplePersistenceIgnoreState YES &
PID=$!
for _ in $(seq 1 180); do
  kill -0 "$PID" 2>/dev/null || break
  sleep 1
done
if kill -0 "$PID" 2>/dev/null; then
  kill "$PID" 2>/dev/null
  echo "test-ui: timed out (screens in $OUT)" >&2
  exit 1
fi
wait "$PID"
CODE=$?
set -e

if [[ ! -f "$OUT/report.json" ]]; then
  echo "test-ui: no report (app exited with $CODE)" >&2
  exit 1
fi
if [[ $CODE -ne 0 ]]; then
  echo "test-ui: failed, see $OUT/report.json" >&2
  exit 1
fi
echo "test-ui: ok ($(ls "$OUT"/*.png | wc -l | tr -d ' ') screens in $OUT)"
