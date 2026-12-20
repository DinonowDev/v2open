#!/usr/bin/env bash
# Set marketing version and build in every location listed in docs/versioning.md.
# Usage: ./scripts/bump-version.sh 1.2.0 [--build N]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

if [[ $# -lt 1 ]]; then
  echo "usage: $0 MAJOR.MINOR.PATCH [--build N]" >&2
  exit 1
fi

VERSION="$1"
shift
if [[ ! "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "bump-version: '$VERSION' is not MAJOR.MINOR.PATCH" >&2
  exit 1
fi

BUILD=""
if [[ "${1:-}" == "--build" ]]; then
  BUILD="${2:-}"
  if [[ ! "$BUILD" =~ ^[0-9]+$ ]]; then
    echo "bump-version: --build needs an integer" >&2
    exit 1
  fi
fi

if [[ -z "$BUILD" ]]; then
  CURRENT="$(sed -n '2p' "$ROOT/VERSION" 2>/dev/null | tr -d '[:space:]' || true)"
  if [[ "$CURRENT" =~ ^[0-9]+$ ]]; then
    BUILD="$((CURRENT + 1))"
  else
    BUILD="1"
  fi
fi

printf '%s\n%s\n' "$VERSION" "$BUILD" > "$ROOT/VERSION"

plist_set() {
  /usr/libexec/PlistBuddy -c "Set :$2 $3" "$1"
}

plist_set "$ROOT/macos-app/Info.plist" CFBundleShortVersionString "$VERSION"
plist_set "$ROOT/macos-app/Info.plist" CFBundleVersion "$BUILD"
plist_set "$ROOT/macos-app/PacketTunnel/Info.plist" CFBundleShortVersionString "$VERSION"
plist_set "$ROOT/macos-app/PacketTunnel/Info.plist" CFBundleVersion "$BUILD"

python3 - "$ROOT/native/core/Cargo.toml" "$VERSION" <<'PY'
from pathlib import Path
import re, sys
path = Path(sys.argv[1])
version = sys.argv[2]
text = path.read_text(encoding="utf-8")
new, n = re.subn(r'(?m)^version\s*=\s*"[^"]+"', f'version = "{version}"', text, count=1)
if n != 1:
    raise SystemExit("bump-version: could not patch Cargo.toml version")
path.write_text(new, encoding="utf-8")
PY

python3 - "$ROOT/README.md" "$VERSION" "$BUILD" <<'PY'
from pathlib import Path
import re, sys
path = Path(sys.argv[1])
version, build = sys.argv[2], sys.argv[3]
text = path.read_text(encoding="utf-8")
pat = r'(\*\*Current version\*\*\s*\|\s*`)\d+\.\d+\.\d+(`\s*\(build `)\d+(`\))'
new, n = re.subn(pat, rf'\g<1>{version}\g<2>{build}\g<3>', text, count=1)
if n != 1:
    raise SystemExit("bump-version: could not patch README.md version row")
path.write_text(new, encoding="utf-8")
PY

python3 - "$ROOT/README.fa.md" "$VERSION" "$BUILD" <<'PY'
from pathlib import Path
import re, sys
path = Path(sys.argv[1])
version, build = sys.argv[2], sys.argv[3]
text = path.read_text(encoding="utf-8")
pat = r'(\*\*نسخه فعلی\*\*\s*\|\s*`)\d+\.\d+\.\d+(`\s*\(بیلد `)\d+(`\))'
new, n = re.subn(pat, rf'\g<1>{version}\g<2>{build}\g<3>', text, count=1)
if n != 1:
    raise SystemExit("bump-version: could not patch README.fa.md version row")
path.write_text(new, encoding="utf-8")
PY

# Windows / Linux app: tauri.conf.json names the release files and the in-app updater compares it.
python3 - "$ROOT/desktop/src-tauri" "$VERSION" <<'PY'
from pathlib import Path
import re, sys
root, version = Path(sys.argv[1]), sys.argv[2]
def patch(name, pattern, repl, count=1):
    path = root / name
    text = path.read_text(encoding="utf-8")
    new, n = re.subn(pattern, repl, text, count=count)
    if n != count:
        raise SystemExit(f"bump-version: could not patch desktop/src-tauri/{name}")
    path.write_text(new, encoding="utf-8")
patch("tauri.conf.json", r'("version"\s*:\s*")[^"]+(")', rf'\g<1>{version}\g<2>')
patch("Cargo.toml", r'(?m)^version\s*=\s*"[^"]+"', f'version = "{version}"')
patch("Cargo.lock", r'(name = "(?:v2core|v2open-desktop)"\nversion = ")[^"]+(")', rf'\g<1>{version}\g<2>', count=2)
PY

# The core's own lockfile, so `cargo … --locked` keeps working after a bump.
python3 - "$ROOT/native/Cargo.lock" "$VERSION" <<'PY'
from pathlib import Path
import re, sys
path, version = Path(sys.argv[1]), sys.argv[2]
text = path.read_text(encoding="utf-8")
new, n = re.subn(r'(name = "v2core"\nversion = ")[^"]+(")', rf'\g<1>{version}\g<2>', text, count=1)
if n != 1:
    raise SystemExit("bump-version: could not patch native/Cargo.lock")
path.write_text(new, encoding="utf-8")
PY

# README download links (Windows / Linux tables) point at this release's files.
for readme in "$ROOT/README.md" "$ROOT/README.fa.md"; do
  python3 - "$readme" "$VERSION" <<'PY'
from pathlib import Path
import re, sys
path, version = Path(sys.argv[1]), sys.argv[2]
text = path.read_text(encoding="utf-8")
new = re.sub(r'/releases/download/v\d+\.\d+\.\d+/V2Open-\d+\.\d+\.\d+-', f'/releases/download/v{version}/V2Open-{version}-', text)
path.write_text(new, encoding="utf-8")
PY
done

echo "bump-version: set $VERSION (build $BUILD)"
"$ROOT/scripts/check-version.sh"
