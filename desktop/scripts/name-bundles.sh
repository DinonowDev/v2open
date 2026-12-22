#!/usr/bin/env bash
# Copy the Tauri bundles to <out>/ under the release names the in-app updater looks for:
#   V2Open-<version>-windows-<x64|arm64>-setup.exe   V2Open-<version>-windows-<x64|arm64>.msi
#   V2Open-<version>-linux-<x64|arm64>.AppImage      V2Open-<version>-linux-<x64|arm64>.deb
#   V2Open-<version>-linux-<x64|arm64>.AppImage.zsync (zsyncmake, for AppImageUpdate delta updates;
#   made from the renamed file so its URL names the release asset)
# Usage: ./desktop/scripts/name-bundles.sh <windows|linux> <amd64|arm64> <out> [bundle dir]
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
OS="$1"; ARCH="$2"; OUT="$3"
BUNDLE="${4:-$HERE/../src-tauri/target/release/bundle}"
VERSION="$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' "$HERE/../src-tauri/tauri.conf.json" | head -1)"
case "$ARCH" in amd64) A=x64 ;; arm64) A=arm64 ;; *) echo "name-bundles: bad arch $ARCH" >&2; exit 2 ;; esac
mkdir -p "$OUT"
put() { # glob suffix
  local f; f="$(ls $1 2>/dev/null | head -1 || true)"
  [[ -n "$f" ]] || return 0
  cp "$f" "$OUT/V2Open-$VERSION-$OS-$A$2"
  echo "name-bundles: $OUT/V2Open-$VERSION-$OS-$A$2"
}
if [[ "$OS" == windows ]]; then
  put "$BUNDLE/nsis/*.exe" "-setup.exe"
  put "$BUNDLE/msi/*.msi" ".msi"
else
  put "$BUNDLE/appimage/*.AppImage" ".AppImage"
  APPIMAGE="V2Open-$VERSION-$OS-$A.AppImage"
  if [[ -f "$OUT/$APPIMAGE" ]]; then
    command -v zsyncmake >/dev/null || { echo "name-bundles: zsyncmake not found (apt install zsync)" >&2; exit 1; }
    (cd "$OUT" && zsyncmake -u "$APPIMAGE" -o "$APPIMAGE.zsync" "$APPIMAGE")
    echo "name-bundles: $OUT/$APPIMAGE.zsync"
  fi
  put "$BUNDLE/deb/*.deb" ".deb"
fi
ls "$OUT"/V2Open-* >/dev/null 2>&1 || { echo "name-bundles: no bundles found in $BUNDLE" >&2; exit 1; }
