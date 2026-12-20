#!/usr/bin/env bash
# Cross-compile the desktop engines from source into desktop/src-tauri/binaries/ (git-ignored;
# Tauri bundles the folder as the `binaries/` resource). Same engines the Mac and Android apps
# ship (binaries/macos/VERSIONS): the "extended" sing-box fork (AmneziaWG, xhttp, the userspace
# OpenVPN endpoint), Xray, and the dnstt / masterdns / pingtunnel sidecars. Pure Go, CGO off, so
# it runs on any host with Go (macOS, Linux, Windows CI).
#
#   ./desktop/scripts/build-engines.sh windows [amd64|arm64]   # *.exe
#   ./desktop/scripts/build-engines.sh linux   [amd64|arm64]
#
# Sources are cloned once into mobile/android/.libbox/ (shared with the Android build scripts).
# NaiveProxy needs cronet (cgo) and is not built for desktop. The geo files come from binaries/macos/.
# fetch-engines.sh is the alternative that downloads the stock upstream releases instead.
set -euo pipefail

# `shasum` is missing on the Windows runners (Git Bash has `sha256sum`); macOS has only `shasum`.
sha256_check() { if command -v sha256sum >/dev/null; then sha256sum -c - >/dev/null; else shasum -a 256 -c - >/dev/null; fi; }
# `unzip` is missing on the Windows runners too; they have 7-Zip and Python.
unzip_to() { # zip dir
  if command -v unzip >/dev/null; then unzip -q -o "$1" -d "$2"
  elif command -v 7z >/dev/null; then 7z x -y -bd -o"$2" "$1" >/dev/null
  else python3 -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])' "$1" "$2" 2>/dev/null \
    || python -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])' "$1" "$2"
  fi
}
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OS="${1:-}"
ARCH="${2:-amd64}"
case "$OS" in windows|linux) ;; *) echo "usage: $0 <windows|linux> [amd64|arm64]" >&2; exit 2 ;; esac
case "$ARCH" in amd64|arm64) ;; *) echo "build-engines: arch must be amd64 or arm64" >&2; exit 2 ;; esac

SINGBOX_REPO="${SINGBOX_REPO:-https://github.com/shtorm-7/sing-box-extended.git}"
SINGBOX_VERSION="${SINGBOX_VERSION:-1.14.3-extended-2.7.3}"
XRAY_VERSION="${XRAY_VERSION:-26.10.21}"
# Same pins as mobile/android/build-helpers.sh.
eval "$(grep -E '^(PINGTUNNEL_VERSION|MASTERDNS_REPO|MASTERDNS_REF|DNSTT_REPO|DNSTT_REF)=' "$ROOT/mobile/android/build-helpers.sh")"
SRC_ROOT="$ROOT/mobile/android/.libbox"
DEST="${ENGINES_DEST:-$ROOT/desktop/src-tauri/binaries}"   # ENGINES_DEST: stage another OS elsewhere
EXE=""; [[ "$OS" == windows ]] && EXE=".exe"
TAGS="with_gvisor,with_quic,with_wireguard,with_utls,with_clash_api,with_openvpn,badlinkname,tfogo_checklinkname0"
mkdir -p "$DEST" "$SRC_ROOT"

clone() { # dir repo ref
  [[ -d "$1" ]] && return
  git clone --depth 1 --branch "$3" "$2" "$1" 2>/dev/null || { git clone "$2" "$1" && git -C "$1" checkout --detach "$3"; }
}

gobuild() { # src pkg out [tags] [ldflags]
  local src="$1" pkg="$2" out="$3" tags="${4:-}" ldflags="${5:-}"
  (cd "$src" && CGO_ENABLED=0 GOOS="$OS" GOARCH="$ARCH" \
    go build -trimpath -buildvcs=false ${tags:+-tags "$tags"} -o "$DEST/$out$EXE" \
    -ldflags "-s -w -buildid= -checklinkname=0 $ldflags" "$pkg")
  echo "build-engines: $out$EXE ($OS/$ARCH) $(du -h "$DEST/$out$EXE" | cut -f1)"
}

SB="$SRC_ROOT/sing-box-$SINGBOX_VERSION"
clone "$SB" "$SINGBOX_REPO" "v$SINGBOX_VERSION"
gobuild "$SB" ./cmd/sing-box sing-box "$TAGS" "-X github.com/sagernet/sing-box/constant.Version=$SINGBOX_VERSION"

XR="$SRC_ROOT/Xray-core-$XRAY_VERSION"
clone "$XR" https://github.com/XTLS/Xray-core.git "v$XRAY_VERSION"
gobuild "$XR" ./main xray "" "-X github.com/xtls/xray-core/core.build=$(git -C "$XR" rev-parse --short HEAD 2>/dev/null || echo desktop)"

clone "$SRC_ROOT/dnstt" "$DNSTT_REPO" "$DNSTT_REF"
gobuild "$SRC_ROOT/dnstt" ./dnstt-client dnstt-client
clone "$SRC_ROOT/masterdns" "$MASTERDNS_REPO" "$MASTERDNS_REF"
gobuild "$SRC_ROOT/masterdns" ./cmd/client masterdns "" "-X masterdnsvpn-go/internal/version.BuildVersion=$MASTERDNS_REF"
clone "$SRC_ROOT/pingtunnel" https://github.com/esrrhs/pingtunnel.git "$PINGTUNNEL_VERSION"
if [[ "$OS" == linux ]]; then
  # Linux: try an unprivileged ICMP datagram socket first (as the Android build does), so the
  # helper runs as the user; raw ICMP (root / CAP_NET_RAW) is the fallback. Swapped in with
  # `go build -overlay`, the checkout is not modified.
  OVL="$(mktemp -d)"
  cat > "$OVL/icmp_listen.go" <<'GO'
//go:build !android

package pingtunnel

import "golang.org/x/net/icmp"

func listenICMP(addr string) (*icmp.PacketConn, error) {
	if conn, err := icmp.ListenPacket("udp4", addr); err == nil {
		setICMPDatagram(true)
		return conn, nil
	}
	setICMPDatagram(false)
	return icmp.ListenPacket("ip4:icmp", addr)
}
GO
  printf '{"Replace":{"%s":"%s"}}' "$SRC_ROOT/pingtunnel/icmp_listen_other.go" "$OVL/icmp_listen.go" > "$OVL/overlay.json"
  GOFLAGS="-overlay=$OVL/overlay.json" gobuild "$SRC_ROOT/pingtunnel" ./cmd pingtunnel
  rm -rf "$OVL"
else
  gobuild "$SRC_ROOT/pingtunnel" ./cmd pingtunnel
fi

if [[ "$OS" == windows ]]; then
  # sing-box's TUN on Windows loads wintun.dll from its own folder (official, signed build).
  WT="$(mktemp -d)"
  curl -fsSL --retry 3 --proto '=https' -o "$WT/wintun.zip" https://www.wintun.net/builds/wintun-0.14.1.zip
  echo "07c256185d6ee3652e09fa55c0b673e2624b565e02c4b9091c79ca7d2f24ef51  $WT/wintun.zip" | sha256_check \
    || { echo "build-engines: wintun checksum mismatch" >&2; exit 1; }
  unzip_to "$WT/wintun.zip" "$WT"
  cp "$WT/wintun/bin/$ARCH/wintun.dll" "$DEST/wintun.dll"
  rm -rf "$WT"
  echo "build-engines: wintun.dll ($ARCH)"
fi

cp "$ROOT/binaries/macos/geoip.dat" "$ROOT/binaries/macos/geosite.dat" "$DEST/"
echo "build-engines: done -> $DEST"
