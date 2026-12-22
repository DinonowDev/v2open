#!/usr/bin/env bash
# Build the Linux .deb and .AppImage from macOS (or any Docker host) inside an Ubuntu 22.04
# container, so the bundles link against an old enough glibc/WebKitGTK for current distros.
#
#   ./desktop/scripts/build-linux-docker.sh [amd64|arm64] [out dir]
#
# Engines are built on the host with build-engines.sh (Go cross-compiles), then copied into a
# clean copy of the needed sources inside the container; the host's target/ and binaries/ folders
# are not touched. The cargo target and registry live in Docker volumes, so rebuilds are quick.
# amd64 on an Apple Silicon host runs under emulation (slow on the first build).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
ARCH="${1:-amd64}"
OUT="${2:-$ROOT/desktop/dist}"
REPO="${GITHUB_REPOSITORY:-DinonowDev/v2open}"
case "$ARCH" in arm64) A=arm64 ;; *) A=x64 ;; esac
UPDATE_INFO="gh-releases-zsync|${REPO%%/*}|${REPO#*/}|latest|V2Open-*-linux-$A.AppImage.zsync"
IMAGE="v2open-linux-build:$ARCH-2"  # -2: adds zsync (zsyncmake)
ENGINES="$(mktemp -d)"
trap 'rm -rf "$ENGINES"' EXIT

if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
  docker buildx build --platform "linux/$ARCH" -t "$IMAGE" --load - <<'DOCKERFILE'
FROM ubuntu:22.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential curl wget file git pkg-config ca-certificates libssl-dev \
    libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev \
    patchelf xdg-utils squashfs-tools desktop-file-utils zsync && rm -rf /var/lib/apt/lists/*
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
ENV PATH=/root/.cargo/bin:$PATH
RUN cargo install tauri-cli --version "^2" --locked
DOCKERFILE
fi

ENGINES_DEST="$ENGINES" "$HERE/build-engines.sh" linux "$ARCH"
mkdir -p "$OUT"

docker run --rm --platform "linux/$ARCH" \
  -v "$ROOT:/src:ro" -v "$ENGINES:/engines:ro" -v "$OUT:/out" \
  -v "v2open-cargo-registry-$ARCH:/root/.cargo/registry" \
  -v "v2open-linux-target-$ARCH:/target" \
  -e CARGO_TARGET_DIR=/target -e APPIMAGE_EXTRACT_AND_RUN=1 -e NO_STRIP=true \
  -e GITHUB_REPOSITORY="$REPO" -e LDAI_UPDATE_INFORMATION="$UPDATE_INFO" \
  "$IMAGE" bash -euo pipefail -c '
    mkdir -p /work && cd /src
    tar -cf - --exclude=target --exclude=desktop/src-tauri/binaries --exclude=desktop/ui/assets \
      --exclude=desktop/dist VERSION native desktop assets macos-app/Resources/Locales \
      macos-app/Resources/AppIcons macos-app/Resources/speedometer | tar -xf - -C /work
    mkdir -p /work/desktop/src-tauri/binaries && cp /engines/* /work/desktop/src-tauri/binaries/
    cp /src/desktop/src-tauri/binaries/README.md /work/desktop/src-tauri/binaries/ 2>/dev/null || true
    cd /work/desktop/src-tauri
    if ! cargo tauri build --bundles deb,appimage; then
      # Under amd64 emulation (Apple Silicon) binfmt refuses AppImages because of the "AI\x02"
      # magic at ELF offset 8, and Tauri downloads its linuxdeploy plugin again on every run.
      # Tauri has prepared V2Open.AppDir by then: zero the magic and run linuxdeploy ourselves.
      cd /target/release/bundle/appimage
      for f in tools/*.AppImage; do printf "\x00\x00\x00" | dd of="$f" bs=1 seek=8 count=3 conv=notrunc 2>/dev/null; done
      chmod +x tools/*
      VERSION="$(sed -n "s/.*\"version\": *\"\([^\"]*\)\".*/\1/p" /work/desktop/src-tauri/tauri.conf.json | head -1)"
      LDAI_OUTPUT="V2Open_${VERSION}_'"$ARCH"'.AppImage" ARCH="$(uname -m)" PATH="$PWD/tools:$PATH" \
        tools/linuxdeploy-*-"$(uname -m)".AppImage --appdir V2Open.AppDir --plugin gtk --output appimage
    fi
    /work/desktop/scripts/name-bundles.sh linux '"$ARCH"' /out /target/release/bundle
  '
echo "build-linux-docker: bundles in $OUT"
