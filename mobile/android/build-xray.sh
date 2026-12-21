#!/usr/bin/env bash
# Build Xray-core as an Android executable, shipped as app/src/main/jniLibs/<abi>/libxray.so.
# Pinned to the same Xray the Mac app bundles (binaries/macos/VERSIONS). The core starts it exactly
# like the Mac (`front_xray`: `xray run -c xray-N.json` in front of sing-box); Android lets an app run
# files from its native library folder, and `useLegacyPackaging` puts them on disk.
# -checklinkname=0: wlynxg/anet (Android interface list) links into net, as in the libbox build.
# cgo (NDK clang) so Go resolves names through bionic: Android has no /etc/resolv.conf.
# Usage: ./build-xray.sh   (needs Go and the Android NDK; GOPROXY=direct if proxy.golang.org refuses a module)
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
VERSION="${XRAY_VERSION:-26.10.21}"
SRC="$HERE/.libbox/Xray-core-$VERSION"
API=26
# Default SDK folder: Android Studio's on macOS (~/Library/Android/sdk) and Linux (~/Android/Sdk).
export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$( [[ "$(uname -s)" == Darwin ]] && echo "$HOME/Library/Android/sdk" || echo "$HOME/Android/Sdk")}}"
NDK="${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}"
# The NDK's host folder is darwin-x86_64 on macOS (both arches) and linux-x86_64 on Linux.
CLANG_DIR="$(ls -d "$NDK"/toolchains/llvm/prebuilt/*/bin | head -1)"
[[ -x "$CLANG_DIR/clang" ]] || { echo "$(basename "$0"): NDK clang not found under $NDK" >&2; exit 1; }

if [[ ! -d "$SRC" ]]; then
  mkdir -p "$HERE/.libbox"
  git clone --depth 1 --branch "v$VERSION" https://github.com/XTLS/Xray-core.git "$SRC"
fi
cd "$SRC"
build() {
  local abi="$1" goarch="$2" triple="$3"
  # GOARM=7 (VFPv3, Thumb-2) is the armeabi-v7a baseline; Go ignores it for the other arches.
  local out="$HERE/app/src/main/jniLibs/$abi/libxray.so"
  mkdir -p "$(dirname "$out")"
  CGO_ENABLED=1 GOOS=android GOARCH="$goarch" GOARM=7 CC="$CLANG_DIR/${triple}${API}-clang" \
    go build -trimpath -buildvcs=false -o "$out" \
    -ldflags "-s -w -buildid= -checklinkname=0 -X github.com/xtls/xray-core/core.build=$(git rev-parse --short HEAD)" ./main
  echo "build-xray: $abi ok ($(du -h "$out" | cut -f1))"
}
build arm64-v8a arm64 aarch64-linux-android
build armeabi-v7a arm armv7a-linux-androideabi
build x86_64 amd64 x86_64-linux-android
