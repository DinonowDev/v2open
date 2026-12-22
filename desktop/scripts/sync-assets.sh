#!/usr/bin/env bash
# Copy the shared fonts, locale files, app icon and speed gauge into desktop/ui/assets/ (git-ignored), so the
# desktop UI uses the same strings and fonts as the Mac and Android apps without duplicating them
# in git. Tauri runs this before `cargo tauri dev` / `cargo tauri build` (tauri.conf.json).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="$ROOT/desktop/ui/assets"
mkdir -p "$OUT/fonts" "$OUT/locales"
cp "$ROOT"/assets/fonts/Inter-{Regular,Medium,SemiBold,Bold}.ttf "$OUT/fonts/"
cp "$ROOT"/assets/fonts/Vazir-{Regular,Medium,Bold}.ttf "$OUT/fonts/"
cp "$ROOT"/macos-app/Resources/Locales/*.json "$OUT/locales/"
cp "$ROOT/macos-app/Resources/AppIcons/default.png" "$OUT/icon.png"
# The Mac's speed gauge page (ECharts), embedded as-is on the Speed tab.
mkdir -p "$OUT/speedometer"
cp "$ROOT"/macos-app/Resources/speedometer/* "$OUT/speedometer/"
echo "sync-assets: fonts, $(ls "$OUT/locales" | wc -l | tr -d ' ') locales, icon and speedometer -> desktop/ui/assets"

# Linux desktop entry (bundle.linux.deb.desktopTemplate; Tauri's AppImage uses the same one) with the
# AppImage update metadata, so AppImage managers can name the app and find newer releases. The
# version comes from tauri.conf.json at build time; written to src-tauri/gen/ (git-ignored).
VERSION="$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' "$ROOT/desktop/src-tauri/tauri.conf.json" | head -1)"
case "$(uname -m)" in arm64|aarch64) APPIMAGE_ARCH=aarch64 ;; *) APPIMAGE_ARCH=x86_64 ;; esac
REPO_URL="https://github.com/${GITHUB_REPOSITORY:-DinonowDev/v2open}"
mkdir -p "$ROOT/desktop/src-tauri/gen/linux"
cat > "$ROOT/desktop/src-tauri/gen/linux/V2Open.desktop" <<DESKTOP
[Desktop Entry]
Categories={{categories}}
{{#if comment}}
Comment={{comment}}
{{/if}}
Exec={{exec}}{{exec_arg}}
StartupWMClass={{exec}}
Icon={{icon}}
Name={{name}}
Terminal=false
Type=Application
{{#if mime_type}}
MimeType={{mime_type}}
{{/if}}
X-AppImage-Name=V2Open
X-AppImage-Version=$VERSION
X-AppImage-Arch=$APPIMAGE_ARCH
X-AppImage-Homepage=$REPO_URL
X-AppImage-UpdateURL=$REPO_URL
DESKTOP
echo "sync-assets: desktop entry V2Open $VERSION ($APPIMAGE_ARCH) -> desktop/src-tauri/gen/linux"
