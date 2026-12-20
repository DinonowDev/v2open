#!/usr/bin/env bash
# Full contributor gate: docs, Swift tests, RPC smoke, loopback E2E, UI screenshots (macOS), Rust tests.
# V2OPEN_SKIP_UI=1 skips the UI check (it builds and opens the dev app).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
"$ROOT/scripts/check-docs.sh"
"$ROOT/desktop/scripts/check-deb-deps.sh"
if [[ "$(uname -s)" == "Darwin" ]]; then
  "$ROOT/scripts/test-swift.sh"
else
  echo "test: skip Swift tests on $(uname -s)"
fi
"$ROOT/scripts/ui-smoke.sh"
"$ROOT/scripts/test-e2e.sh"
if [[ "$(uname -s)" == "Darwin" ]]; then
  "$ROOT/scripts/test-ui.sh"
fi
(
  cd "$ROOT/native"
  cargo test -p v2core
)
echo "test: ok"
