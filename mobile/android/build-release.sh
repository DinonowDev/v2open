#!/usr/bin/env bash
# Build the signed release APKs the way the release workflow does: the native libraries for every ABI,
# one APK per ABI plus a universal one, named for GitHub Releases, and a signature report.
#
# Usage: ./build-release.sh [out-dir]   (default: dist)
#   V2OPEN_ANDROID_KEYSTORE, V2OPEN_ANDROID_KEYSTORE_PASSWORD, V2OPEN_ANDROID_KEY_ALIAS,
#   V2OPEN_ANDROID_KEY_PASSWORD   the release key (required; docs/release.md)
#   V2OPEN_ANDROID_ALLOW_DEBUG=1  sign with the debug key instead (local test builds only)
#   SKIP_NATIVE=1                 reuse the libv2core / libxray / libbox already built
#   GRADLE_ARGS='-x lintVitalAnalyzeRelease'  extra Gradle arguments (e.g. where Google Maven is unreachable)
# Output: V2Open-<version>-build<N>-android-{arm64-v8a,armeabi-v7a,x86_64,universal}.apk,
# V2Open-<version>-build<N>-android.aab (Google Play; not attached to GitHub Releases) and
# signing-report-android.txt. The app's update check picks the APK whose name ends in the phone's ABI.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="${1:-dist}"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"

if [[ -z "${V2OPEN_ANDROID_KEYSTORE:-}" && "${V2OPEN_ANDROID_ALLOW_DEBUG:-}" != 1 ]]; then
  echo "build-release: V2OPEN_ANDROID_KEYSTORE is not set (or set V2OPEN_ANDROID_ALLOW_DEBUG=1 for a debug-signed test build)" >&2
  exit 1
fi
if [[ -n "${V2OPEN_ANDROID_KEYSTORE:-}" && ! -f "$V2OPEN_ANDROID_KEYSTORE" ]]; then
  echo "build-release: keystore not found: $V2OPEN_ANDROID_KEYSTORE" >&2
  exit 1
fi

VERSION="$(sed -n '1p' "$ROOT/VERSION" | tr -d '[:space:]')"
BUILD="$(sed -n '2p' "$ROOT/VERSION" | tr -d '[:space:]')"
SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$( [[ "$(uname -s)" == Darwin ]] && echo "$HOME/Library/Android/sdk" || echo "$HOME/Android/Sdk")}}"

cd "$HERE"
if [[ "${SKIP_NATIVE:-}" != 1 ]]; then
  ./build-core.sh release
  ./build-xray.sh
  ./build-helpers.sh
  ./build-libbox.sh
fi
# shellcheck disable=SC2086  # GRADLE_ARGS is a list of arguments
./gradlew --no-daemon assembleRelease testReleaseUnitTest -PabiSplits ${GRADLE_ARGS:-}

APKS="$HERE/app/build/outputs/apk/release"
for abi in arm64-v8a armeabi-v7a x86_64 universal; do
  src="$APKS/app-$abi-release.apk"
  [[ -f "$src" ]] || { echo "build-release: missing $src" >&2; exit 1; }
  cp "$src" "$OUT/V2Open-$VERSION-build$BUILD-android-$abi.apk"
done

# The Play bundle: every ABI in one .aab (Play splits it per device), signed with the same key.
# shellcheck disable=SC2086
./gradlew --no-daemon bundleRelease ${GRADLE_ARGS:-}
AAB="$HERE/app/build/outputs/bundle/release/app-release.aab"
[[ -f "$AAB" ]] || { echo "build-release: missing $AAB" >&2; exit 1; }
cp "$AAB" "$OUT/V2Open-$VERSION-build$BUILD-android.aab"

APKSIGNER="$(ls -d "$SDK"/build-tools/*/apksigner | sort -V | tail -1)"
UNIVERSAL="$OUT/V2Open-$VERSION-build$BUILD-android-universal.apk"
{
  echo "V2OPEN_ANDROID_SIGNING=$([[ -n "${V2OPEN_ANDROID_KEYSTORE:-}" ]] && echo release || echo debug)"
  "$APKSIGNER" verify --print-certs "$UNIVERSAL" | grep -E "SHA-256 digest|Signer #1 certificate DN"
} > "$OUT/signing-report-android.txt"
for apk in "$OUT"/*-android-*.apk; do "$APKSIGNER" verify "$apk"; done

echo "build-release: ok ($OUT)"
ls -lh "$OUT"/*-android-*.apk "$OUT"/*-android.aab
