#!/usr/bin/env bash
# Download the official sing-box and Xray release archives for the desktop app into
# desktop/src-tauri/binaries/ (git-ignored; Tauri bundles the folder as the `binaries/` resource).
#
#   ./desktop/scripts/fetch-engines.sh windows   # sing-box.exe, xray.exe  (windows-amd64)
#   ./desktop/scripts/fetch-engines.sh linux     # sing-box, xray          (linux-amd64)
#
# Versions match the Mac's stock engines (docs/binaries.md); override with SING_BOX_VERSION /
# XRAY_VERSION. V2OPEN_FETCH_FORCE=1 downloads again. Sources (official GitHub releases only):
#   https://github.com/SagerNet/sing-box/releases   sing-box-<v>-windows-amd64.zip / -linux-amd64.tar.gz
#   https://github.com/XTLS/Xray-core/releases      Xray-windows-64.zip / Xray-linux-64.zip
# Optional: put SHA256 sums in SING_BOX_SHA256 / XRAY_SHA256 to pin the archives.
# The geo files (geoip.dat, geosite.dat) are copied from binaries/macos/ (same data on every OS).
set -euo pipefail

# `shasum` is missing on the Windows runners (Git Bash has `sha256sum`); macOS has only `shasum`.
sha256_check() { if command -v sha256sum >/dev/null; then sha256sum -c - >/dev/null; else shasum -a 256 -c - >/dev/null; fi; }
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OS="${1:-}"
case "$OS" in
  windows|linux) ;;
  *) echo "usage: $0 <windows|linux>" >&2; exit 2 ;;
esac
SING_BOX_VERSION="${SING_BOX_VERSION:-1.14.4}"
XRAY_VERSION="${XRAY_VERSION:-26.10.21}"
DEST="$ROOT/desktop/src-tauri/binaries"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$DEST"

if [[ "$OS" == windows ]]; then
  EXE=".exe"
  SING_ASSET="sing-box-${SING_BOX_VERSION}-windows-amd64.zip"
  XRAY_ASSET="Xray-windows-64.zip"
else
  EXE=""
  SING_ASSET="sing-box-${SING_BOX_VERSION}-linux-amd64.tar.gz"
  XRAY_ASSET="Xray-linux-64.zip"
fi

download() {
  local url="$1" out="$2" sum="${3:-}"
  echo "fetch-engines: $url"
  curl -fL --retry 3 --proto '=https' -o "$out" "$url"
  if [[ -n "$sum" ]]; then
    echo "$sum  $out" | sha256_check || { echo "fetch-engines: checksum mismatch for $url" >&2; exit 1; }
  fi
}

# extract <archive> <file name inside> <dest name>
extract() {
  local archive="$1" name="$2" dest="$3" work="$TMP/x-$2"
  mkdir -p "$work"
  case "$archive" in
    *.zip) unzip -q -o "$archive" -d "$work" ;;
    *.tar.gz) tar -xzf "$archive" -C "$work" ;;
  esac
  local found
  found="$(find "$work" -type f -name "$name" | head -n 1)"
  [[ -n "$found" ]] || { echo "fetch-engines: $name not found in $archive" >&2; exit 1; }
  cp "$found" "$DEST/$dest"
  chmod +x "$DEST/$dest"
}

need() { [[ "${V2OPEN_FETCH_FORCE:-}" == "1" || ! -f "$1" ]]; }

if need "$DEST/sing-box$EXE"; then
  download "https://github.com/SagerNet/sing-box/releases/download/v${SING_BOX_VERSION}/${SING_ASSET}" "$TMP/$SING_ASSET" "${SING_BOX_SHA256:-}"
  extract "$TMP/$SING_ASSET" "sing-box$EXE" "sing-box$EXE"
fi
if need "$DEST/xray$EXE"; then
  download "https://github.com/XTLS/Xray-core/releases/download/v${XRAY_VERSION}/${XRAY_ASSET}" "$TMP/$XRAY_ASSET" "${XRAY_SHA256:-}"
  extract "$TMP/$XRAY_ASSET" "xray$EXE" "xray$EXE"
fi
for geo in geoip.dat geosite.dat; do
  [[ -f "$DEST/$geo" ]] || cp "$ROOT/binaries/macos/$geo" "$DEST/$geo"
done
echo "fetch-engines: $OS engines in $DEST"
ls -l "$DEST"
