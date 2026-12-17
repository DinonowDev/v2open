#!/usr/bin/env bash
# Copy the shared fonts, locale files and app icon into desktop/ui/assets/ (git-ignored), so the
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
echo "sync-assets: fonts, $(ls "$OUT/locales" | wc -l | tr -d ' ') locales and icon -> desktop/ui/assets"
