# V2Open

Local VPN / proxy client for **macOS**, **Android**, **Windows** and **Linux**. Configs, routes, DNS items, and backups stay on your device unless you export them or turn on optional iCloud sync (Mac) or a cloud folder (Android).

V2Open is **not** a VPN service. It does not sell bandwidth and does not operate the servers in your configs. It runs [sing-box](https://github.com/SagerNet/sing-box) or [Xray](https://github.com/XTLS/Xray-core) on your device and lets you manage a local catalog of share links, subscriptions, and routing rules. Every app shares the same Rust core, so configs, routing and backups work the same everywhere, and the Windows and Linux app has the same design as the Mac app.

<p align="center">
  <a href="https://github.com/DinonowDev/v2open/releases/latest">
    <img src="docs/screenshots/download-cta.png" alt="Download V2Open for macOS, Android, Windows and Linux — latest release on GitHub" width="640">
  </a>
</p>

<p align="center">
  <a href="#macos"><img src="https://img.shields.io/github/v/release/DinonowDev/v2open?label=macOS&style=for-the-badge&color=0891b2&logo=apple&logoColor=white" alt="Download for macOS"></a>
  &nbsp;
  <a href="#android"><img src="https://img.shields.io/github/v/release/DinonowDev/v2open?label=Android&style=for-the-badge&color=16a34a&logo=android&logoColor=white" alt="Download for Android"></a>
  &nbsp;
  <a href="#windows"><img src="https://img.shields.io/github/v/release/DinonowDev/v2open?label=Windows&style=for-the-badge&color=2563eb&logo=windows&logoColor=white" alt="Download for Windows"></a>
  &nbsp;
  <a href="#linux"><img src="https://img.shields.io/github/v/release/DinonowDev/v2open?label=Linux&style=for-the-badge&color=d97706&logo=linux&logoColor=white" alt="Download for Linux"></a>
  &nbsp;
  <a href="https://github.com/DinonowDev/v2open/releases"><img src="https://img.shields.io/github/downloads/DinonowDev/v2open/total?label=Downloads&style=for-the-badge&color=334155&logo=github" alt="Total downloads"></a>
  &nbsp;
  <a href="#download"><img src="https://img.shields.io/badge/Install%20guide-↓%20below-334155?style=for-the-badge" alt="Jump to install guide"></a>
  &nbsp;
  <a href="README.fa.md#دانلود"><img src="https://img.shields.io/badge/فارسی-README.fa-0891b2?style=for-the-badge" alt="Persian README"></a>
</p>

## Download

**[→ Get the latest release (macOS zip, Android APK, Windows installer, Linux AppImage and .deb)](https://github.com/DinonowDev/v2open/releases/latest)**

### macOS

1. From [GitHub Releases](https://github.com/DinonowDev/v2open/releases), download the zip for your Mac:
   - Apple Silicon: `V2Open-*-macos-arm64.zip`
   - Intel: `V2Open-*-macos-x86_64.zip`
2. Unzip and drag **V2Open.app** to **Applications**.
3. A notarized build opens normally. If Gatekeeper says the developer cannot be verified, that zip was not notarized: **Right-click → Open** once, or `xattr -cr /Applications/V2Open.app`.

### Android

1. From [GitHub Releases](https://github.com/DinonowDev/v2open/releases/latest), download the APK for your phone:
   - Most phones (64-bit): `V2Open-*-android-arm64-v8a.apk`
   - Older 32-bit phones: `V2Open-*-android-armeabi-v7a.apk`
   - Not sure: `V2Open-*-android-universal.apk` (works on every phone, larger)
   - Emulators / x86 Chromebooks: `V2Open-*-android-x86_64.apk`
2. Open the APK and allow **Install unknown apps** for your browser or file manager when Android asks.
3. Open V2Open, import a config, tap **Connect** and allow the VPN request.

Needs Android 8.0 (API 26) or later. Later updates install over the old app (same signing key); the app checks GitHub Releases and downloads the right APK for your phone. Source and build steps: [mobile/android/README.md](mobile/android/README.md).

### Windows

| | x64 (most PCs) | ARM64 (Snapdragon / Copilot+ PCs) |
| --- | --- | --- |
| Installer | [setup.exe](https://github.com/DinonowDev/v2open/releases/download/v1.10.2/V2Open-1.10.2-windows-x64-setup.exe) | [setup.exe](https://github.com/DinonowDev/v2open/releases/download/v1.10.2/V2Open-1.10.2-windows-arm64-setup.exe) |
| MSI (managed installs) | [.msi](https://github.com/DinonowDev/v2open/releases/download/v1.10.2/V2Open-1.10.2-windows-x64.msi) | [.msi](https://github.com/DinonowDev/v2open/releases/download/v1.10.2/V2Open-1.10.2-windows-arm64.msi) |

1. Download the installer and run it. Windows 10 (21H2+) or 11; WebView2 is already on those.
2. If SmartScreen says "Windows protected your PC", that build is not code-signed yet: **More info → Run anyway**.
3. Open V2Open from the Start menu, import a config and press **Connect**. **System proxy** needs nothing else; **VPN tunnel** asks for administrator rights once per connect (UAC). V2Open keeps running in the tray when you close the window.

### Linux

| | x64 | ARM64 |
| --- | --- | --- |
| AppImage (any distribution) | [.AppImage](https://github.com/DinonowDev/v2open/releases/download/v1.10.2/V2Open-1.10.2-linux-x64.AppImage) | [.AppImage](https://github.com/DinonowDev/v2open/releases/download/v1.10.2/V2Open-1.10.2-linux-arm64.AppImage) |
| Debian / Ubuntu | [.deb](https://github.com/DinonowDev/v2open/releases/download/v1.10.2/V2Open-1.10.2-linux-x64.deb) | [.deb](https://github.com/DinonowDev/v2open/releases/download/v1.10.2/V2Open-1.10.2-linux-arm64.deb) |

- AppImage: `chmod +x V2Open-*.AppImage` and run it.
- Debian / Ubuntu (22.04+, Debian 12+): `sudo apt install ./V2Open-*.deb`, then start V2Open from the app menu.

System proxy works on GNOME and KDE Plasma; VPN tunnel asks for your password once per connect (polkit). The app checks GitHub Releases for updates and downloads the right file for your system. Status and limits: [desktop/README.md](desktop/README.md).

### Pre-release builds

Every push to `production` builds every platform on [Actions](https://github.com/DinonowDev/v2open/actions): **`V2Open-macos-arm64`** and **`V2Open-macos-x86_64`** ([CI](https://github.com/DinonowDev/v2open/actions/workflows/ci.yml)), **`V2Open-android`** with the four APKs ([Android](https://github.com/DinonowDev/v2open/actions/workflows/android.yml)), and **`V2Open-windows-x64`**, **`V2Open-windows-arm64`**, **`V2Open-linux-x64`**, **`V2Open-linux-arm64`** ([Desktop](https://github.com/DinonowDev/v2open/actions/workflows/desktop.yml)). Artifacts are kept 14 days and need a GitHub login to download. Maintainers: [docs/release.md](docs/release.md).

Persian overview: [README.fa.md](README.fa.md)

| | |
| --- | --- |
| **Current version** | `1.10.2` (build `20`) — see [`VERSION`](VERSION) |
| **Platform** | macOS 13+ (Apple Silicon and Intel) · Android 8.0+ (arm64, armv7, x86_64) · Windows 10/11 and Linux (x64 and ARM64: [desktop/README.md](desktop/README.md)) |
| **UI** | SwiftUI on macOS · Jetpack Compose on Android · Tauri 2 + plain HTML/JS on Windows and Linux (the Mac design) |
| **Core** | Rust `v2core` static library |
| **Engines** | Bundled `sing-box` and `xray` (Android: sing-box `libbox` + `libxray`) |
| **Source** | [github.com/DinonowDev/v2open](https://github.com/DinonowDev/v2open) |
| **License** | MIT ([LICENSE](LICENSE); third-party: [NOTICE](NOTICE)) |
| **Author** | Amirhossein Rezaei |
| **Contributing** | [CONTRIBUTING.md](CONTRIBUTING.md) · [CONTRIBUTING.fa.md](CONTRIBUTING.fa.md) |
| **Documentation** | [docs/README.md](docs/README.md) · [User guide](docs/user-guide.md) |
| **Changelog** | [CHANGELOG.md](CHANGELOG.md) |
| **Issues & releases** | [Issues](https://github.com/DinonowDev/v2open/issues) · [Releases](https://github.com/DinonowDev/v2open/releases) |
| **Security** | [SECURITY.md](SECURITY.md) · [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) |

---

## Screenshots

| Home | Configs |
| --- | --- |
| ![Home — connect, stats, Smart Connect](docs/screenshots/home.png) | ![Configs — groups, subscriptions, ping](docs/screenshots/configs.png) |

| Speed test | Settings |
| --- | --- |
| ![Speed test — gauge and HTTP mode](docs/screenshots/speed-test.png) | ![Settings — routing, DNS, tunnel, proxy](docs/screenshots/settings.png) |

### Android

| Home | Configs | Speed | Settings |
| --- | --- | --- | --- |
| ![Android Home — connect, live speeds, Smart Connect](docs/screenshots/android-home.png) | ![Android Configs — groups, ping, share](docs/screenshots/android-configs.png) | ![Android Speed test](docs/screenshots/android-speed.png) | ![Android Settings](docs/screenshots/android-settings.png) |

### Windows and Linux

The same design as the Mac app, with the same tabs, pages and appearance options.

| Home | Configs | Speed | Settings |
| --- | --- | --- | --- |
| ![Windows and Linux Home — connected, live speeds](docs/screenshots/desktop-home.png) | ![Windows and Linux Configs — groups, ping, connect dock](docs/screenshots/desktop-configs.png) | ![Windows and Linux Speed test — gauge, exit IP](docs/screenshots/desktop-speed.png) | ![Windows and Linux Settings](docs/screenshots/desktop-settings.png) |

---

## What it does

- Import share links (`vless`, `vmess`, `trojan`, `ss`, `ssr`, `hy2`, `hysteria`, `tuic`, `anytls`, `naive`, `wireguard`, `warp`, `vpn`, `ssh`, `socks`, `dnstt`, `masterdns`, `ping`, `chain`, …) from clipboard, QR, file, or URL scheme, plus OpenVPN `.ovpn` files.
- Pull subscription groups and refresh them on a schedule.
- Connect as a **system VPN tunnel** (Network Extension) or as **local SOCKS/HTTP proxy**.
- Route traffic with presets (global, Iran, Russia, China white/black) or a custom rule editor.
- Ping, pick the best node, Smart Connect, and an in-app speed test.
- Optional per-app include/exclude, kill switch, FakeDNS, mux, TLS fragment, **ECH**, ShadowTLS on Shadowsocks, **AmneziaWG**, built-in **Cloudflare WARP** (WARP-on-WARP and chain-after-config), **Xray UDP noise**, Clash API, Xray balancers.
- Local backups, password-locked `.v2box` packages, optional iCloud sync.
- Menu bar icon to connect, disconnect, and switch servers without keeping the window open.
- Update check against GitHub Releases, with download and install inside the app.
- Android: the same configs, routing, DNS, WARP, Xray and backups as the Mac, plus per-app VPN, Quick Settings tile, home-screen widget, launcher shortcuts, always-on VPN, start on boot and automation intents (Tasker, MacroDroid). Status per screen: [mobile/android/README.md](mobile/android/README.md).
- Windows and Linux: the Mac's screens and design (Home, Configs, Speed, Settings, Tools, routing, DNS, WARP, On Demand, logs, diagnostics, backups), system proxy on Windows, GNOME and KDE, VPN tunnel with one UAC / polkit prompt per connect, kill switch, tray menu, start at login, notifications, and updates from GitHub Releases. Status per screen: [desktop/README.md](desktop/README.md).
- Appearance options on every platform: light, dark and system themes, glassy cards, connect button size, app icon, classic slide-to-connect and a fixed connect button.
- Ten UI languages: English, فارسی, العربية, Indonesia, Русский, Türkçe, Українська, Tiếng Việt, 中文, 简体中文.

You are responsible for the configs you import and for complying with the laws of your country. See in-app Terms and Privacy under **Settings → About**.

---

## Requirements

Mac app:

- macOS 13.0 or later
- Xcode Command Line Tools (`xcrun`, `swiftc`)
- [Rust](https://rustup.rs) / Cargo (stable)
- Bundled engine binaries in `binaries/macos/` (`sing-box`, `sing-box-naive` for NaiveProxy, `xray`, `masterdns`, `dnstt-client`, `pingtunnel`, plus `geoip.dat` / `geosite.dat`)
- For live reload: `fswatch` (`brew install fswatch`)

Android app: Android SDK (API 36), NDK, JDK 17+, Go (for `libbox` / `libxray`) and Rust with the Android targets. See [mobile/android/README.md](mobile/android/README.md).

VPN mode needs a signed Network Extension. Unsigned `V2Open-Dev.app` falls back to starting the core process directly (proxy / local engine, not a full system tunnel).

---

## Quick start

```bash
# Debug build, then open V2Open-Dev.app
./dev-macos.sh run

# Watch Swift + Rust and relaunch on save
./dev-watch-macos.sh

# Release bundle: V2Open.app
./build-macos.sh
```

Useful debug commands:

```bash
./dev-macos.sh run-logs   # app in this terminal, core log tailed
./dev-macos.sh logs       # tail runtime + core logs
./dev-macos.sh console    # run the binary in the foreground
./dev-macos.sh lldb
./dev-macos.sh clean
```

Android:

```bash
cd mobile/android
./build-core.sh && ./build-libbox.sh && ./build-xray.sh   # native libraries (once per engine version)
./gradlew assembleDebug                                    # app/build/outputs/apk/debug/app-debug.apk
./build-release.sh                                         # release APKs per ABI + universal in dist/
```

Runtime data lives in `~/Library/Application Support/V2Open/` (`library.json`, `config.json`, `core.log`, rulesets). Dev UI logs also go to `dev-logs/runtime.log` in the repo.

---

## Repository layout

```
macos-app/          SwiftUI app, Packet Tunnel extension, locales, icons
mobile/android/     Android app (Kotlin + Compose, VpnService, libbox)
desktop/            Windows and Linux app (Tauri 2 shell + static web UI over v2core)
native/core/        Rust library v2core (parser, builder, RPC, sidecars)
binaries/macos/     Bundled engines and geo databases
assets/             Fonts, routing presets, rulesets
docs/               Architecture, user guide, RPC, versioning, tests
scripts/            Version bump and locale/version checks
dev-macos.sh        Debug build / run
dev-watch-macos.sh  Live reload
build-macos.sh      Release build
macos-env.sh        Shared compiler / codesign helpers
VERSION             Marketing version + build number (source of truth)
CHANGELOG.md        User-facing history
```

---

## Documentation

| Document | What it covers |
| --- | --- |
| [docs/README.md](docs/README.md) | Documentation index and update map |
| [docs/user-guide.md](docs/user-guide.md) | Screens, settings, protocols, URL schemes |
| [docs/architecture.md](docs/architecture.md) | App / core / tunnel design |
| [docs/development.md](docs/development.md) | Build, run, debug, codesign |
| [docs/rpc.md](docs/rpc.md) | `v2_call` methods |
| [docs/localization.md](docs/localization.md) | Locale files and fallbacks |
| [docs/testing.md](docs/testing.md) | Rust tests and live matrix |
| [docs/versioning.md](docs/versioning.md) | SemVer, files to bump, changelog |
| [docs/branching.md](docs/branching.md) | Branches, tags, pull requests |
| [docs/release.md](docs/release.md) | Cut a release |
| [docs/binaries.md](docs/binaries.md) | Bundled engines and how to replace them |
| [docs/signing.md](docs/signing.md) | Codesign and Packet Tunnel |
| [mobile/android/README.md](mobile/android/README.md) | Android app: build, status, layout |
| [desktop/README.md](desktop/README.md) | Windows and Linux app (Tauri): build, status, roadmap |
| [docs/github.md](docs/github.md) | Protect `main` and repo settings |
| [NOTICE](NOTICE) | Third-party licenses |
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to contribute (required reading) |
| [CONTRIBUTING.fa.md](CONTRIBUTING.fa.md) | همان سند به فارسی |
| [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | Community rules |
| [SECURITY.md](SECURITY.md) | Vulnerability reports |

**Every change that affects behavior, UI, RPC, settings, or public docs must update the matching document and, when user-visible, `CHANGELOG.md`.** Version-bearing releases must bump [`VERSION`](VERSION) and the files listed in [docs/versioning.md](docs/versioning.md). Pull requests that skip this are incomplete.

---

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request. Short version:

1. Branch from `dev` with the right prefix (`feature/`, `fix/`, `docs/`, …).
2. Keep the change focused. Update docs, locales, tests, and changelog in the same PR.
3. If the change is user-facing, bump the version and build according to SemVer.
4. Open a PR against `dev` (`fix/*` against `stage`) using the template. Do not merge your own PR without review when another reviewer is available.

Full workflow, branch naming, and review expectations: **[CONTRIBUTING.md](CONTRIBUTING.md)**. Documentation index: **[docs/README.md](docs/README.md)**.

---

## Downloads and stars

Download counts come from GitHub release assets; stars from [star-history.com](https://star-history.com/#DinonowDev/v2open&Date).

<p align="center">
<a href="https://github.com/DinonowDev/v2open/releases">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/DinonowDev/v2open/stats/downloads-dark.svg">
    <img src="https://raw.githubusercontent.com/DinonowDev/v2open/stats/downloads-light.svg" alt="Downloads per release" width="760">
  </picture>
</a>
</p>

<p align="center">
<a href="https://github.com/DinonowDev/v2open/releases">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/DinonowDev/v2open/stats/downloads-history-dark.svg">
    <img src="https://raw.githubusercontent.com/DinonowDev/v2open/stats/downloads-history-light.svg" alt="Total downloads over time" width="760">
  </picture>
</a>
</p>

<p align="center">
<a href="https://star-history.com/#DinonowDev/v2open&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=DinonowDev/v2open&type=Date&theme=dark">
    <img src="https://api.star-history.com/svg?repos=DinonowDev/v2open&type=Date" alt="GitHub star history" width="760">
  </picture>
</a>
</p>

<sub>Download charts are rebuilt daily (and on every release) by [`.github/workflows/stats.yml`](.github/workflows/stats.yml) and kept on the `stats` branch, with the raw numbers in [`history.csv`](https://github.com/DinonowDev/v2open/blob/stats/history.csv).</sub>

---

## Support the project

V2Open is free and open source. If you find it useful, consider supporting development (same wallets as other [DinonowDev](https://github.com/DinonowDev) projects):

| Network | Address |
| --- | --- |
| **TRON (TRC-20)** | `TAcW3UvfPF95Higtyjo133rAAx51Ru8VhB` |
| **Polygon** | `0xF8Ebe674D471cBc5fF9924bE85829090364F4318` |
| **Ethereum** | `0xF8Ebe674D471cBc5fF9924bE85829090364F4318` |
| **Bitcoin** | `0xF8Ebe674D471cBc5fF9924bE85829090364F4318` |

---

## License and trademark

V2Open application source is **MIT**. See [LICENSE](LICENSE).

Copyright © 2026 Amirhossein Rezaei. The name V2Open and the app icon are used for this project. Bundled engines, fonts, and geo files keep **their own** licenses; see [NOTICE](NOTICE). You must have the right to use those binaries and any servers you connect to.

Pull requests are accepted under the same MIT terms as the rest of this source.
