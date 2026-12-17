# V2Open for Windows and Linux (Tauri)

First milestone of the desktop app for **Windows 10/11 (x64)** and **desktop Linux (x64)**. It is a
thin [Tauri 2](https://tauri.app) shell over the same Rust core (`native/core`, crate `v2core`) the
macOS and Android apps use: the web UI calls one Tauri command, `rpc(method, args)`, which goes
through the core's C ABI (`v2_init` / `v2_call` / `v2_free`) and returns the usual
`{ok, data | error}` envelope ([docs/rpc.md](../docs/rpc.md)). No business logic lives in the UI.

```
desktop/
  src-tauri/            Rust Tauri app (own Cargo.toml / Cargo.lock, not in the native/ workspace)
    src/lib.rs          core init, the `rpc` command (spawn_blocking), tray, exit clean-up
    tauri.conf.json     window, bundle (nsis/msi/deb/AppImage), `binaries/` resource
    binaries/           sing-box + xray + geo files (git-ignored, from scripts/fetch-engines.sh)
  ui/                   static HTML + CSS + vanilla JS modules (no npm, no framework)
    assets/             fonts, locales, icon (git-ignored, from scripts/sync-assets.sh)
  scripts/
    sync-assets.sh      copies assets/fonts, macos-app/Resources/Locales and the icon into ui/assets
    fetch-engines.sh    downloads official sing-box / Xray releases for windows or linux
```

## Build and run

Prerequisites: Rust stable, the Tauri CLI (`cargo install tauri-cli --version "^2" --locked`) and the
platform's webview:

- **Windows**: WebView2 (preinstalled on Windows 10 21H2+ / 11), Visual Studio Build Tools (C++),
  Git Bash (the build hooks run `bash`).
- **Linux (Debian/Ubuntu)**:
  `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev patchelf build-essential curl unzip`

```bash
./desktop/scripts/fetch-engines.sh windows   # or: linux   (downloads into src-tauri/binaries/)
cd desktop/src-tauri
cargo tauri dev                              # run with live UI reload
cargo tauri build                            # installers in src-tauri/target/release/bundle/
```

`cargo tauri dev` / `build` run `scripts/sync-assets.sh` first. The UI can also be opened as
`desktop/ui/index.html` in a browser for layout work: outside Tauri it answers from a small mock.

On macOS, `cargo tauri dev` works for development (it uses the repo's `binaries/macos/sing-box` and a
separate `~/Library/Application Support/V2Open-Desktop-Dev` folder); the Mac product is still the
SwiftUI app.

Environment overrides: `V2OPEN_DATA_DIR` (library folder), `V2OPEN_SINGBOX` (engine path).

## Where things live

| | Windows | Linux |
| --- | --- | --- |
| Library, logs, configs | `%APPDATA%\V2Open` | `$XDG_DATA_HOME/V2Open` (default `~/.local/share/V2Open`) |
| Engines | `<install dir>\binaries\sing-box.exe`, `xray.exe` | `<install dir>/binaries/sing-box`, `xray` |

## Status

| Area | Windows | Linux | Notes |
| --- | --- | --- | --- |
| Core builds (`v2core`) | yes | yes | `cargo check -p v2core --target …` (see [docs/testing.md](../docs/testing.md)) |
| Home: connect / disconnect, status, timer, live up/down speed | yes | yes | `connect`, `disconnect`, `runtime`, `tick` |
| Configs: import (text, clipboard), groups, select, ping, delete, update subscription | yes | yes | `import`, `select`, `ping`, `delete`, `update_group` |
| Settings: language (10, RTL for fa/ar), theme light/dark/system, mode, about | yes | yes | same locale keys as the Mac |
| Proxy mode + system proxy | yes (registry `HKCU\…\Internet Settings`) | GNOME (`gsettings`); KDE: todo | restored on disconnect, exit and next launch (`recover`) |
| TUN mode | needs the app **run as administrator** (else `tun mode needs administrator rights`) | `pkexec` prompt per connect, or run as root | sing-box `tun` inbound (wintun / kernel tun) |
| Tray: show, connect, disconnect, quit | yes | where an AppIndicator host exists | labels English for now |
| Kill switch, sidecars needing root (dnstt/masterdns/pingtunnel as root), OpenVPN, per-app rules by process | no | no | hidden later / see [ROADMAP.md](ROADMAP.md) |
| Routing, DNS, speed test, scanner, backups, logs pages | not yet | not yet | RPCs exist; UI in later phases |
| Signed installers, auto-update | no | no | roadmap |

Engines are fetched, not committed ([docs/binaries.md](../docs/binaries.md) explains the Mac tree);
the desktop app uses the **stock** sing-box and Xray releases, so extended-only sing-box features are
not available yet.

CI: [.github/workflows/desktop.yml](../.github/workflows/desktop.yml) builds the bundles on
`windows-latest` and `ubuntu-latest` for pull requests that touch `desktop/` or `native/core`.
