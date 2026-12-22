# V2Open for Windows and Linux (Tauri)

First milestone of the desktop app for **Windows 10/11 (x64)** and **desktop Linux (x64)**. It is a
thin [Tauri 2](https://tauri.app) shell over the same Rust core (`native/core`, crate `v2core`) the
macOS and Android apps use: the web UI calls one Tauri command, `rpc(method, args)`, which goes
through the core's C ABI (`v2_init` / `v2_call` / `v2_free`) and returns the usual
`{ok, data | error}` envelope ([docs/rpc.md](../docs/rpc.md)). No business logic lives in the UI.

```
desktop/
  src-tauri/            Rust Tauri app (own Cargo.toml / Cargo.lock, not in the native/ workspace)
    src/lib.rs          core init, the `rpc` command (spawn_blocking), session monitor (`tick`), autostart, exit clean-up
    src/tray.rs         tray icon and menu; labels from the UI in the current language (`set_tray_labels`)
    src/files.rs        file dialog, reading picked / dropped config files (`.ovpn` inlining), QR decode from images
    src/update.rs       update check and download from GitHub Releases
    tauri.conf.json     window, bundle (nsis/msi/deb/AppImage), `binaries/` resource
    binaries/           engines + geo files (git-ignored, from scripts/build-engines.sh)
  ui/                   static HTML + CSS + vanilla JS modules (no npm, no framework)
    js/app.js           shell, Home, Configs, Settings;  js/core.js shared state, rows, sheets
    js/pages/           Speed tab, Tools (clean-IP scanner, fragment finder, catalog), Routing, DNS
    assets/             fonts, locales, icon (git-ignored, from scripts/sync-assets.sh)
  scripts/
    sync-assets.sh      copies assets/fonts, macos-app/Resources/Locales and the icon into ui/assets
    build-engines.sh    builds extended sing-box, Xray, dnstt / masterdns / pingtunnel from source (+ wintun.dll)
    fetch-engines.sh    alternative: downloads the stock sing-box / Xray releases
    build-windows-cross.sh  NSIS installer from macOS / Linux (cargo-xwin + makensis)
    build-linux-docker.sh   .deb + .AppImage in an Ubuntu 22.04 container (any Docker host)
    check-deb-deps.sh       the .deb installs on Ubuntu 24.04+ / Debian 13 (pkexec is a Recommends, not policykit-1)
    name-bundles.sh     copies bundles to the release names V2Open-<version>-<os>-<x64|arm64>…, writes the AppImage's .zsync
```

## Build and run

Prerequisites: Rust stable, the Tauri CLI (`cargo install tauri-cli --version "^2" --locked`) and the
platform's webview:

- **Windows**: WebView2 (preinstalled on Windows 10 21H2+ / 11), Visual Studio Build Tools (C++),
  Git Bash (the build hooks run `bash`).
- **Linux (Debian/Ubuntu)**:
  `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev patchelf build-essential curl unzip`

```bash
./desktop/scripts/build-engines.sh windows   # or: linux; [amd64|arm64]  (needs Go)
cd desktop/src-tauri
cargo tauri dev                              # run with live UI reload
cargo tauri build                            # installers in src-tauri/target/release/bundle/
```

`cargo tauri dev` / `build` run `scripts/sync-assets.sh` first. The UI can also be served from
`desktop/ui` (`python3 -m http.server`) and opened in a browser for layout work: outside Tauri it
answers from a mock covering every page. `?lang=fa`, `?theme=light` and `?update=1` (shows the
update banner) set the mock's starting state.

Unit tests of the shell (file sniffing, `.ovpn` inlining, QR decode, update asset choice):
`cd desktop/src-tauri && cargo test --lib`.

On macOS, `cargo tauri dev` works for development (it uses the repo's `binaries/macos/sing-box` and a
separate `~/Library/Application Support/V2Open-Desktop-Dev` folder); the Mac product is still the
SwiftUI app.

Environment overrides: `V2OPEN_DATA_DIR` (library folder), `V2OPEN_SINGBOX` (engine path). On Linux the app sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` unless it is already set (blank windows on NVIDIA / some Wayland setups).

## Where things live

| | Windows | Linux |
| --- | --- | --- |
| Library, logs, configs | `%APPDATA%\V2Open` | `$XDG_DATA_HOME/V2Open` (default `~/.local/share/V2Open`) |
| Engines | `<install dir>\binaries\sing-box.exe`, `xray.exe` | `<install dir>/binaries/sing-box`, `xray`; the AppImage copies them to `$XDG_DATA_HOME/V2Open/engines/appimage` once per version (root, for TUN, cannot read the AppImage's FUSE mount) |

## Status

| Area | Windows | Linux | Notes |
| --- | --- | --- | --- |
| Core builds (`v2core`) | yes | yes | `cargo check -p v2core --target …` (see [docs/testing.md](../docs/testing.md)) |
| Home: connect / disconnect, status, timer, live up/down speed | yes | yes | `connect` (Smart Connect, best server first), `disconnect`, `runtime` |
| Auto-reconnect | yes | yes | the shell's monitor thread calls `tick` every 1 s while connected (4 s idle), also with the window hidden; `auto_reconnect` setting |
| Configs (Mac layout): search, sort (default / name / ping / download / upload / time), add menu (clipboard, QR image, subscription, text, file, Clash YAML, `.ovpn`, manual editor, WARP), drag and drop, collapsible group cards with usage rings, ping / update / rename / pin / copy links / share / delete with Undo, row menu (copy link, QR, Xray / sing-box JSON, `.ovpn` and original file export, Lock and Share, edit, delete), selected-config dock | yes | yes | files: links / JSON / Clash YAML / `.npvt` / `.ovpn` (referenced files inlined) / V2Box and V2Open packages (`unseal`); QR drawn by the shell (`qr_svg`) |
| Config editor (all protocols, transport, TLS / Reality / ECH, SS plugins, AmneziaWG, chain hops, WARP licence) | yes | yes | `save_profile`, same fields as the Android editor |
| Speed tab (Mac gauge, latency strip, unit switch); Tools (Settings → Data → More): file paths, snapshot, shortcuts, clean-IP scanner, fragment finder, Lock backup / Open locked file / Lock group / Copy Xray JSON | yes | yes | `speed_start` / `speed_progress`, `scan_clean_ips` / `clean_ip_apply`, `find_fragment` / `fragment_apply`, `seal` / `unseal` / `lock_group` / `xray_json`; `reveal_path` opens only `config.json` / `core.log` |
| Settings: language (10, RTL for fa/ar), theme, mode, log level, start at login, start minimized to tray, notifications, insecure, IPv6, stop on sleep, reconnect after wake, auto-reconnect, system proxy, device ID, Mux, subscription auto-update, throughput test, Smart Connect + history, reset / erase, update check, about | yes | yes | same locale keys as the Mac; notifications and sleep / wake run in the shell's monitor thread (`notify.rs`); appearance: glassy cards, connect button size, app icon (window and tray, `set_app_icon`), classic slider, fixed connect button, Home only, reset appearance |
| Routing (route sets, presets, Clash / clipboard import, export, toggles, reorder, rule editor) and DNS (servers, active servers, hosts) | yes | yes | the rule editor uses plain lists instead of the Mac's matcher chips |
| Proxy mode + system proxy | yes (registry `HKCU\…\Internet Settings`, WinINet refresh) | GNOME (`gsettings`), KDE (`kioslaverc`) | restored on disconnect, exit and next launch (`recover`) |
| TUN mode | one UAC prompt per connect (PowerShell supervisor; cancel → `VPN permission was denied`) | `pkexec` prompt per connect, or run as root | sing-box `tun` inbound (wintun / kernel tun) |
| Tray: status, open, connect, disconnect, quit (localized) | yes | where an AppIndicator host exists | closing the window keeps the app in the tray when a tray icon exists; a second launch shows the running window |
| Update check (GitHub Releases) | yes: downloads `V2Open-<v>-windows-<x64\|arm64>-setup.exe`, checks its SHA-256, runs it and quits | yes: `V2Open-<v>-linux-<arch>.AppImage` (made executable and shown in the file manager), or the `.deb` when installed from it (opened with the package installer). The AppImage also carries `X-AppImage-*` desktop keys and `gh-releases-zsync` update information, with a `.AppImage.zsync` per release, for AppImage managers and AppImageUpdate | no update signing keys; SHA-256 from the release's asset digest |
| Kill switch | yes (Windows Firewall rule, LAN reachable) | yes (blackhole routes) | strict route in TUN; block when the tunnel dies, cleared on disconnect / `recover` |
| OpenVPN, DNSTT, MasterDNS, ping tunnel | yes (OpenVPN inside sing-box; ping tunnel needs the app elevated) | yes (ping tunnel unprivileged via `ping_group_range`) | NaiveProxy not built for desktop; per-app rules: roadmap |
| Logs, diagnostics, backup and restore | yes | yes | save dialogs through the shell (`save_text_file`, `save_file`) |
| WARP, Clash API status, On-Demand rules | yes | yes | On-Demand reads the Wi-Fi name from `netsh wlan` (Windows) or `nmcli` / `iwgetid` (Linux) in the core; rules run while V2Open is open (also in the tray) |
| Advanced: network (inbounds, MTU, interface), speed-test settings, geo assets, Xray advanced and balancers | yes | yes | macOS-only items (cellular/APN, iCloud, persistent tunnel, memory limit) are hidden |
| Signed installers | CI signs when `WINDOWS_CERTIFICATE` is set | CI signs the AppImage when `APPIMAGE_SIGN_KEY` is set | no certificate configured yet |

Engines are built from source, not committed: `build-engines.sh` cross-compiles the same extended
sing-box (AmneziaWG, xhttp, userspace OpenVPN), Xray and sidecars as the Mac and Android apps
([docs/binaries.md](../docs/binaries.md)), and adds the signed `wintun.dll` on Windows.

CI: [.github/workflows/desktop.yml](../.github/workflows/desktop.yml) builds x64 and ARM64 bundles on
Windows and Ubuntu 22.04 for pull requests that touch `desktop/` or `native/core`, and attaches them
to published GitHub Releases.
