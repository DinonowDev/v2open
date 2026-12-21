#!/usr/bin/env bash
# Build the shared Rust core (native/core) as libv2core.so for Android and put it in app/src/main/jniLibs.
# Usage: ./build-core.sh [debug|release]   (ABIs: arm64-v8a and armeabi-v7a for phones, x86_64 for the emulator)
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
PROFILE="${1:-release}"
SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$( [[ "$(uname -s)" == Darwin ]] && echo "$HOME/Library/Android/sdk" || echo "$HOME/Android/Sdk")}}"
NDK="${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* 2>/dev/null | sort -V | tail -1)}"
[[ -d "$NDK" ]] || { echo "build-core: Android NDK not found (set ANDROID_NDK_HOME)" >&2; exit 1; }
BIN="$(ls -d "$NDK"/toolchains/llvm/prebuilt/*/bin | head -1)"
API=26
FLAGS=(); [[ "$PROFILE" == release ]] && FLAGS=(--release)
# rust target : Android ABI : NDK clang prefix (32-bit ARM's clang is armv7a-, its Rust target armv7-).
for triple in "aarch64-linux-android:arm64-v8a:aarch64-linux-android" \
              "armv7-linux-androideabi:armeabi-v7a:armv7a-linux-androideabi" \
              "x86_64-linux-android:x86_64:x86_64-linux-android"; do
  IFS=: read -r TARGET ABI CLANG <<< "$triple"
  rustup target list --installed | grep -qx "$TARGET" || rustup target add "$TARGET"
  UPPER="$(echo "$TARGET" | tr 'a-z-' 'A-Z_')"
  export "CC_${TARGET//-/_}=$BIN/${CLANG}${API}-clang"
  export "AR_${TARGET//-/_}=$BIN/llvm-ar"
  export "CARGO_TARGET_${UPPER}_LINKER=$BIN/${CLANG}${API}-clang"
  (cd "$ROOT/native" && cargo rustc -p v2core --lib --crate-type cdylib --target "$TARGET" "${FLAGS[@]}")
  mkdir -p "$HERE/app/src/main/jniLibs/$ABI"
  cp "$ROOT/native/target/$TARGET/$PROFILE/libv2core.so" "$HERE/app/src/main/jniLibs/$ABI/libv2core.so"
  "$BIN/llvm-strip" --strip-unneeded "$HERE/app/src/main/jniLibs/$ABI/libv2core.so" 2>/dev/null || true
done
echo "build-core: ok ($PROFILE)"
