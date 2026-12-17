# Windows and Linux roadmap

Each phase ships on its own branch with tests and docs (CLAUDE.md rules). Logic stays in the Rust
core; the desktop app adds only UI and OS glue (`native/core/src/desktop_os.rs`, `desktop/src-tauri`).
The screens mirror the Mac ones (same locale keys, theme colours, Inter/Vazir, RTL).

| Phase | Scope | Done when |
| --- | --- | --- |
| 0 — Shell (done) | `v2core` builds for `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`; Tauri 2 app with one `rpc` command over the C ABI; tab bar; Home (connect, status, timer, live speed); Configs (import text/clipboard, groups, select, ping, delete, update subscription); Settings (language, theme, mode, about); tray (show / connect / disconnect / quit); CI bundles | the app opens on both OSes and a config connects in proxy mode |
| 1 — Connect hardening | Windows: no console windows for every child (`platform::quiet` on all `Command`s: xray, sidecars, `sing-box check`); WinINet refresh after registry change (`InternetSetOptionW`); elevation flow for TUN (relaunch elevated or a small elevated service instead of "run as administrator"); Linux: KDE system proxy (`kwriteconfig5/6`), NetworkManager-aware DNS; bind probes to the physical interface (`SO_BINDTODEVICE` / `IP_UNICAST_IF`) so pings are not measured through the tunnel; end-to-end loopback tests on CI runners | proxy and TUN mode work on clean Windows 11 / Ubuntu 24.04 VMs |
| 2 — Configs parity | file import (dialog + drag-and-drop, `.npvt`, `.ovpn`, `.v2box`), QR import from screen, search / sort, row menu (share, copy, edit, QR), config editor, Smart Connect, group rename / pin / URL, `v2open://` deep links | everything on the Mac Configs page works |
| 3 — Settings parity | routing (route sets, presets, geo assets), DNS items, Xray advanced, fragment / noise, MTU optimizer, backups and restore, logs, diagnostics (Windows `ipconfig` / `route print`; Linux `ip`) | Settings and sub-pages match the Mac |
| 4 — Tools | speed test (`speed_start` / `speed_progress`), clean-IP scanner, WARP, Lock and Share | Tools page matches the Mac |
| 5 — Platform features | kill switch (Windows Filtering Platform / nftables), per-app rules by process name, start at login, start minimized to tray, localized tray, OpenVPN on desktop, sidecars (dnstt / masterdns / pingtunnel) | — |
| 6 — Release | code-signed Windows installer (Authenticode), signed AppImage / `.deb` + repository, Tauri updater with signed update manifests on GitHub Releases, ARM64 builds, screenshot tests (EN, FA/RTL, light) like `./scripts/test-ui.sh` | tagged release builds from CI |

Known limits of phase 0 (also in [README.md](README.md)):

- TUN on Windows needs the whole app started as administrator; on Linux each connect asks polkit once.
- Probes (ping, speed) are not bound to the physical interface on Windows / Linux yet.
- Stock sing-box / Xray releases; extended-only sing-box options are not available.
- Tray labels are English.
