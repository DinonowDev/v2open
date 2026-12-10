#!/usr/bin/env bash
# Loopback E2E: real sing-box core, local Shadowsocks server, local HTTP target.
# No internet, no root, no system proxy changes. Needs binaries/macos/sing-box.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
if [[ ! -x "$ROOT/binaries/macos/sing-box" ]]; then
  echo "test-e2e: skip (binaries/macos/sing-box missing; run scripts/fetch-macos-engines.sh)"
  exit 0
fi
(
  cd "$ROOT/native"
  cargo test -p v2core --test e2e_proxy_connect --test e2e_ffi_journey
)
echo "test-e2e: ok"
