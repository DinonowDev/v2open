#!/usr/bin/env bash
# Build sing-box's libbox as app/libs/libbox.aar (Java package io.nekohasekai.libbox) with gomobile.
# Pinned to the same sing-box the Mac app launches (binaries/macos/VERSIONS): the "extended" fork
# (github.com/shtorm-7/sing-box-extended), which carries the WireGuard `amnezia` block (AmneziaWG,
# WARP handshake noise), xhttp and the other extras the core's builder emits. SINGBOX_REPO /
# SINGBOX_VERSION override it (stock: https://github.com/SagerNet/sing-box.git, 1.14.4).
# Usage: ./build-libbox.sh   (needs Go, the Android SDK + NDK and a JDK; takes several minutes)
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="${SINGBOX_REPO:-https://github.com/shtorm-7/sing-box-extended.git}"
VERSION="${SINGBOX_VERSION:-1.14.3-extended-2.7.3}"
GOMOBILE_VERSION="v0.1.13"   # sagernet fork, as in sing-box's Makefile (lib_install)
SRC="$HERE/.libbox/sing-box-$VERSION"
OUT="$HERE/app/libs/libbox.aar"
# with_openvpn: OpenVPN profiles run as sing-box's userspace `openvpn-client` endpoint (no root, no
# second tun); with_naive_outbound: NaiveProxy (cronet, as in sing-box's own libbox build for API 24+).
TAGS="with_gvisor,with_quic,with_wireguard,with_utls,with_clash_api,with_openvpn,with_naive_outbound,badlinkname,tfogo_checklinkname0"
TARGETS="${LIBBOX_TARGETS:-android/arm64,android/arm,android/amd64}"

# Default SDK folder: Android Studio's on macOS (~/Library/Android/sdk) and Linux (~/Android/Sdk).
export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$( [[ "$(uname -s)" == Darwin ]] && echo "$HOME/Library/Android/sdk" || echo "$HOME/Android/Sdk")}}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}"
if [[ -z "${JAVA_HOME:-}" && -d "/Applications/Android Studio.app/Contents/jbr/Contents/Home" ]]; then
  export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
fi
GOBIN="$(go env GOPATH)/bin"
export PATH="$GOBIN:$JAVA_HOME/bin:$PATH"

if [[ ! -d "$SRC" ]]; then
  mkdir -p "$HERE/.libbox"
  git clone --depth 1 --branch "v$VERSION" "$REPO" "$SRC"
fi
cd "$SRC"
# CRONET_DIR: a checkout of github.com/sagernet/cronet-go at the commit go.mod pins for lib/android_*
# (with_naive_outbound). Use it where the module proxy's storage is unreachable and a full git fetch
# of cronet-go is too slow: a partial, sparse fetch of lib/android_* is enough, e.g.
#   git clone --depth 1 --filter=blob:none --no-checkout https://github.com/sagernet/cronet-go.git DIR
#   git -C DIR fetch --depth 1 --filter=blob:none origin <commit> && git -C DIR sparse-checkout set --no-cone '/lib/android_*/' && git -C DIR checkout FETCH_HEAD
if [[ -n "${CRONET_DIR:-}" ]]; then
  for abi in android_arm64 android_arm android_amd64 android_386; do
    go mod edit -replace "github.com/sagernet/cronet-go/lib/$abi=$CRONET_DIR/lib/$abi"
  done
fi
# Always the pinned version (a no-op when installed): an older gomobile hid cgo errors behind a bare "exit status 1".
go install "github.com/sagernet/gomobile/cmd/gomobile@$GOMOBILE_VERSION"
go install "github.com/sagernet/gomobile/cmd/gobind@$GOMOBILE_VERSION"
mkdir -p "$(dirname "$OUT")"
# cronet-go (with_naive_outbound) links its static library with `-l:libcronet.a`, which Go 1.27's cgo
# flag allowlist rejects unless allowed explicitly.
export CGO_LDFLAGS_ALLOW='-l:libcronet\.a|-Wl,-wrap,[a-z_]+'
"$GOBIN/gomobile" bind -v -o "$OUT" -target "$TARGETS" -androidapi 26 \
  -javapkg=io.nekohasekai -libname=box -trimpath -buildvcs=false \
  -ldflags "-X github.com/sagernet/sing-box/constant.Version=$VERSION -X runtime.godebugDefault=multipathtcp=0,tlssha1=1 -checklinkname=0 -s -w -buildid=" \
  -tags "$TAGS" ./experimental/libbox
echo "build-libbox: ok ($OUT)"
