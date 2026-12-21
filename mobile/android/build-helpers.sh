#!/usr/bin/env bash
# Build the sidecar helpers the Mac bundles (binaries/macos) as Android executables, shipped as
# app/src/main/jniLibs/<abi>/lib<name>.so like libxray.so: libdnstt.so (dnstt-client),
# libmasterdns.so (MasterDnsVPN client) and libpingtunnel.so (pingtunnel). The core starts them as
# the app's own child processes (`sidecar::adapt_mobile`) and dials them on a local SOCKS port.
# Same versions as scripts/fetch-macos-engines.sh. cgo (NDK clang) so Go resolves names through
# bionic: Android has no /etc/resolv.conf.
# Usage: ./build-helpers.sh [dnstt|masterdns|pingtunnel ...]   (needs Go, git and the Android NDK)
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
SRC_ROOT="$HERE/.libbox"
API=26
PINGTUNNEL_VERSION="${PINGTUNNEL_VERSION:-3.1}"
MASTERDNS_REPO="${MASTERDNS_REPO:-https://github.com/masterking32/MasterDnsVPN.git}"
MASTERDNS_REF="${MASTERDNS_REF:-v2026.10.26.100415-5f83ee9}"
DNSTT_REPO="${DNSTT_REPO:-https://www.bamsoftware.com/git/dnstt.git}"
DNSTT_REF="${DNSTT_REF:-master}"
# Default SDK folder: Android Studio's on macOS (~/Library/Android/sdk) and Linux (~/Android/Sdk).
export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$( [[ "$(uname -s)" == Darwin ]] && echo "$HOME/Library/Android/sdk" || echo "$HOME/Android/Sdk")}}"
NDK="${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}"
# The NDK's host folder is darwin-x86_64 on macOS (both arches) and linux-x86_64 on Linux.
CLANG_DIR="$(ls -d "$NDK"/toolchains/llvm/prebuilt/*/bin | head -1)"
[[ -x "$CLANG_DIR/clang" ]] || { echo "$(basename "$0"): NDK clang not found under $NDK" >&2; exit 1; }
ABIS=("arm64-v8a arm64 aarch64-linux-android" "armeabi-v7a arm armv7a-linux-androideabi" "x86_64 amd64 x86_64-linux-android")

clone() { # dir repo ref
  [[ -d "$1" ]] && return
  mkdir -p "$SRC_ROOT"
  git clone --depth 1 --branch "$3" "$2" "$1" 2>/dev/null || { git clone "$2" "$1" && git -C "$1" checkout --detach "$3"; }
}

# build <src dir> <package> <lib name> [ldflags]
build() {
  local src="$1" pkg="$2" name="$3" ldflags="${4:-}"
  for spec in "${ABIS[@]}"; do
    read -r abi goarch triple <<<"$spec"
    local out="$HERE/app/src/main/jniLibs/$abi/$name"
    mkdir -p "$(dirname "$out")"
    (cd "$src" && CGO_ENABLED=1 GOOS=android GOARCH="$goarch" GOARM=7 CC="$CLANG_DIR/${triple}${API}-clang" \
      go build -trimpath -buildvcs=false -o "$out" -ldflags "-s -w -buildid= -checklinkname=0 $ldflags" "$pkg")
    echo "build-helpers: $name $abi ok ($(du -h "$out" | cut -f1))"
  done
}

targets=("$@")
[[ ${#targets[@]} -eq 0 ]] && targets=(dnstt masterdns pingtunnel)
for target in "${targets[@]}"; do
  case "$target" in
    dnstt)
      clone "$SRC_ROOT/dnstt" "$DNSTT_REPO" "$DNSTT_REF"
      build "$SRC_ROOT/dnstt" ./dnstt-client libdnstt.so ;;
    masterdns)
      clone "$SRC_ROOT/masterdns" "$MASTERDNS_REPO" "$MASTERDNS_REF"
      build "$SRC_ROOT/masterdns" ./cmd/client libmasterdns.so "-X masterdnsvpn-go/internal/version.BuildVersion=$MASTERDNS_REF" ;;
    pingtunnel)
      clone "$SRC_ROOT/pingtunnel" https://github.com/esrrhs/pingtunnel.git "$PINGTUNNEL_VERSION"
      build "$SRC_ROOT/pingtunnel" ./cmd libpingtunnel.so ;;
    *) echo "build-helpers: unknown helper $target" >&2; exit 1 ;;
  esac
done
