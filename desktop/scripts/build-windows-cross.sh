#!/usr/bin/env bash
# Cross-build the Windows NSIS installer from macOS or Linux with cargo-xwin (MSVC CRT and SDK
# headers are downloaded once into XWIN_CACHE_DIR) and makensis (brew install nsis / apt install nsis).
# MSI needs WiX, which runs only on Windows: CI builds it there.
#
#   ./desktop/scripts/build-windows-cross.sh [amd64|arm64] [out dir]
#
# Needs: rustup target add x86_64-pc-windows-msvc (or aarch64-), cargo install cargo-xwin tauri-cli.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
ARCH="${1:-amd64}"
OUT="${2:-$ROOT/desktop/dist}"
case "$ARCH" in amd64) TRIPLE=x86_64-pc-windows-msvc ;; arm64) TRIPLE=aarch64-pc-windows-msvc ;; *) exit 2 ;; esac
export XWIN_SDK_VERSION="${XWIN_SDK_VERSION:-10.0.22621}"
rm -f "$ROOT/desktop/src-tauri/binaries/"{sing-box,xray,dnstt-client,masterdns,pingtunnel}{,.exe}
"$HERE/build-engines.sh" windows "$ARCH"
REL="$ROOT/desktop/src-tauri/target/$TRIPLE/release"
if ! (cd "$ROOT/desktop/src-tauri" && cargo tauri build --runner cargo-xwin --target "$TRIPLE" --bundles nsis); then
  # Homebrew's makensis 3.12 on Apple Silicon aborts with std::bad_alloc on Tauri's script; the
  # Linux build of makensis handles it. Tauri has written installer.nsi by then: finish in Docker.
  [[ -f "$REL/nsis/${ARCH/amd64/x64}/installer.nsi" ]] || exit 1
  echo "build-windows-cross: local makensis failed, running makensis in Docker"
  NSI_DIR="$REL/nsis/${ARCH/amd64/x64}"
  docker run --rm -v "$ROOT/desktop:$ROOT/desktop" -v "$HOME/Library/Caches/tauri:$HOME/Library/Caches/tauri:ro" \
    -v "$HOME/.cache/tauri:$HOME/.cache/tauri:ro" -w "$NSI_DIR" ubuntu:24.04 \
    bash -c 'apt-get update -qq >/dev/null && apt-get install -y -qq nsis >/dev/null 2>&1 && makensis -V2 installer.nsi'
  VERSION="$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' "$ROOT/desktop/src-tauri/tauri.conf.json" | head -1)"
  mkdir -p "$REL/bundle/nsis"
  mv "$NSI_DIR/nsis-output.exe" "$REL/bundle/nsis/V2Open_${VERSION}_${ARCH/amd64/x64}-setup.exe"
fi
"$HERE/name-bundles.sh" windows "$ARCH" "$OUT" "$REL/bundle"
