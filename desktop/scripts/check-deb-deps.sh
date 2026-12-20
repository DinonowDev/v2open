#!/usr/bin/env bash
# The .deb must install on current Ubuntu/Debian: `policykit-1` is gone since Ubuntu 24.04 and
# Debian 13 (split into `pkexec` and `polkitd`), and a hard Depends on it stops `dpkg -i`.
# pkexec is only needed for VPN (TUN) mode, so it is a Recommends with the old name as fallback.
set -euo pipefail
CONF="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/tauri.conf.json"
python3 - "$CONF" <<'PY'
import json, sys
deb = json.load(open(sys.argv[1]))["bundle"]["linux"]["deb"]
removed = {"policykit-1"}
bad = [d for d in deb.get("depends", []) if any(a.strip() in removed for a in d.split("|")) and "|" not in d]
if bad:
    sys.exit(f"check-deb-deps: hard Depends on a package newer distributions dropped: {bad}")
if not any("pkexec" in r for r in deb.get("recommends", [])):
    sys.exit("check-deb-deps: pkexec should be a Recommends (VPN mode prompts with it)")
print("check-deb-deps: ok")
PY
