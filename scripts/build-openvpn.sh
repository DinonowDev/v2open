#!/usr/bin/env bash
# Build a self-contained OpenVPN client for macOS (static OpenSSL, LZO and LZ4).
# The result only links system libraries, so it can ship inside V2Open.app.
#
# Usage: ./scripts/build-openvpn.sh [arm64|x86_64] [dest-dir]
# Set OPENVPN_SRC_CACHE to a folder of already downloaded tarballs to skip downloads.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ARCH="${1:-$(uname -m)}"
DEST="${2:-$ROOT/binaries/macos}"

OPENVPN_VERSION="${OPENVPN_VERSION:-2.7.10}"
OPENVPN_SHA256="0584613ade97a5ab67bf3e7b99feaaf6a70d50f8a2600a66cc32ed2458d64d63"
OPENSSL_VERSION="${OPENSSL_VERSION:-3.5.10}"
OPENSSL_SHA256="809c73022dfbda5dc7c6c6908cb838d59cbbace61c02f4e6b5cbf0b3c456ca03"
LZ4_VERSION="${LZ4_VERSION:-1.10.0}"
LZ4_SHA256="537512904744b35e232912055ccf8ec66d768639ff3abe5788d90d792ec5f48b"
LZO_VERSION="${LZO_VERSION:-2.10}"
LZO_SHA256="c0f892943208266f9b6543b3ae308fab6284c5c90e627931446fb49b4221a072"
MIN_MACOS="${MACOSX_DEPLOYMENT_TARGET:-13.0}"

case "$ARCH" in
  arm64) SSL_TARGET=darwin64-arm64-cc; HOST=aarch64-apple-darwin ;;
  x86_64) SSL_TARGET=darwin64-x86_64-cc; HOST=x86_64-apple-darwin ;;
  *) echo "build-openvpn: arch must be arm64 or x86_64" >&2; exit 1 ;;
esac

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
PREFIX="$WORK/prefix"
JOBS="$(sysctl -n hw.ncpu 2>/dev/null || echo 4)"
export MACOSX_DEPLOYMENT_TARGET="$MIN_MACOS"
export CC="clang -arch $ARCH"
export CFLAGS="-O2 -mmacosx-version-min=$MIN_MACOS"
export LDFLAGS="-mmacosx-version-min=$MIN_MACOS"

fetch() {
  local url="$1" sum="$2" out="$WORK/$3"
  local cached="${OPENVPN_SRC_CACHE:-}/${url##*/}"
  if [[ -n "${OPENVPN_SRC_CACHE:-}" && -f "$cached" ]]; then
    cp "$cached" "$out"
  else
    curl -fsSL --retry 5 --retry-delay 2 --retry-all-errors -o "$out" "$url"
  fi
  local got
  got="$(shasum -a 256 "$out" | awk '{print $1}')"
  if [[ "$got" != "$sum" ]]; then
    echo "build-openvpn: checksum mismatch for $3 ($got)" >&2
    exit 1
  fi
  tar -xzf "$out" -C "$WORK"
}

echo "build-openvpn: OpenVPN $OPENVPN_VERSION, OpenSSL $OPENSSL_VERSION ($ARCH)"
fetch "https://github.com/openssl/openssl/releases/download/openssl-${OPENSSL_VERSION}/openssl-${OPENSSL_VERSION}.tar.gz" "$OPENSSL_SHA256" openssl.tgz
fetch "https://github.com/lz4/lz4/releases/download/v${LZ4_VERSION}/lz4-${LZ4_VERSION}.tar.gz" "$LZ4_SHA256" lz4.tgz
fetch "https://www.oberhumer.com/opensource/lzo/download/lzo-${LZO_VERSION}.tar.gz" "$LZO_SHA256" lzo.tgz
fetch "https://github.com/OpenVPN/openvpn/releases/download/v${OPENVPN_VERSION}/openvpn-${OPENVPN_VERSION}.tar.gz" "$OPENVPN_SHA256" openvpn.tgz

(
  cd "$WORK/openssl-${OPENSSL_VERSION}"
  # no-module keeps the legacy provider (BF-CBC and friends) inside libcrypto.
  ./Configure "$SSL_TARGET" no-shared no-module no-tests no-docs no-apps no-engine \
    --prefix="$PREFIX" --openssldir=/private/etc/ssl --libdir=lib \
    -mmacosx-version-min="$MIN_MACOS" >/dev/null
  make -j"$JOBS" >/dev/null
  make install_sw >/dev/null
)

(
  cd "$WORK/lz4-${LZ4_VERSION}/lib"
  make -j"$JOBS" liblz4.a CC="$CC" CFLAGS="$CFLAGS" >/dev/null
  mkdir -p "$PREFIX/include" "$PREFIX/lib"
  cp lz4.h lz4hc.h lz4frame.h "$PREFIX/include/"
  cp liblz4.a "$PREFIX/lib/"
)

(
  cd "$WORK/lzo-${LZO_VERSION}"
  ./configure --host="$HOST" --prefix="$PREFIX" --disable-shared --enable-static >/dev/null
  make -j"$JOBS" >/dev/null
  make install >/dev/null
)

(
  cd "$WORK/openvpn-${OPENVPN_VERSION}"
  ./configure --host="$HOST" --prefix="$PREFIX" \
    --disable-plugins --disable-plugin-auth-pam --disable-plugin-down-root \
    --disable-dco --disable-debug \
    CPPFLAGS="-I$PREFIX/include" LDFLAGS="$LDFLAGS -L$PREFIX/lib" \
    OPENSSL_CFLAGS="-I$PREFIX/include" OPENSSL_LIBS="$PREFIX/lib/libssl.a $PREFIX/lib/libcrypto.a" \
    LZ4_CFLAGS="-I$PREFIX/include" LZ4_LIBS="$PREFIX/lib/liblz4.a" \
    LZO_CFLAGS="-I$PREFIX/include" LZO_LIBS="$PREFIX/lib/liblzo2.a" >/dev/null
  make -j"$JOBS" >/dev/null
)

BIN="$WORK/openvpn-${OPENVPN_VERSION}/src/openvpn/openvpn"
if otool -L "$BIN" | tail -n +2 | grep -v -E '^\s*(/usr/lib/|/System/Library/)' | grep -q .; then
  echo "build-openvpn: binary links non-system libraries:" >&2
  otool -L "$BIN" >&2
  exit 1
fi
strip -x "$BIN"
mkdir -p "$DEST"
cp "$BIN" "$DEST/openvpn"
chmod +x "$DEST/openvpn"
cp "$WORK/openvpn-${OPENVPN_VERSION}/COPYING" "$ROOT/binaries/openvpn-COPYING"
xattr -cr "$DEST/openvpn" 2>/dev/null || true
echo "build-openvpn: $(file "$DEST/openvpn")"
"$DEST/openvpn" --version 2>/dev/null | head -n 1 || true
