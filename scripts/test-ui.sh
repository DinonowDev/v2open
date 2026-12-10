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
trap 'rm -rf "$DATA"' EXIT

set +e
V2OPEN_UI_SNAPSHOT="$OUT" V2OPEN_DATA_DIR="$DATA" "$EXE" &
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
