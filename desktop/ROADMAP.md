# Windows and Linux roadmap

Each phase ships on its own branch with tests and docs (CLAUDE.md rules). Logic stays in the Rust
core; the desktop app adds only UI and OS glue (`native/core/src/desktop_os.rs`, `desktop/src-tauri`).
The screens mirror the Mac ones (same locale keys, theme colours, Inter/Vazir, RTL).

| Phase | Scope | Done when |
| --- | --- | --- |
| 0 — Shell (done) | `v2core` builds for `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`; Tauri 2 app with one `rpc` command over the C ABI; tab bar; Home (connect, status, timer, live speed); Configs (import text/clipboard, groups, select, ping, delete, update subscription); Settings (language, theme, mode, about); tray (show / connect / disconnect / quit); CI bundles | the app opens on both OSes and a config connects in proxy mode |
| 1 — Connect hardening (done in the core) | no console windows (`platform::cmd`), WinINet refresh, TUN through one UAC prompt per connect (PowerShell supervisor, `core.hold`), KDE system proxy, probes bound to the physical adapter (`IP_UNICAST_IF` / `SO_BINDTODEVICE`). Open: NetworkManager-aware DNS, loopback E2E on CI runners | proxy and TUN mode work on clean Windows 11 / Ubuntu 24.04 VMs (manual check pending) |
| 2 — Configs parity (mostly done) | done: file dialog, drag-and-drop, QR from an image, reliability %, replace-library and password sheets, search / sort, add menu, row menu (copy, JSON, QR, export, Lock and Share, edit), config editor, group rename / pin / URL / share / delete with Undo, usage card, selected-config dock. Open: QR from screen, `v2open://` deep links | everything on the Mac Configs page works |
| 3 — Settings parity (partly done) | done: routing (route sets, presets, rule toggles / order / simple editor), DNS items and options, reconnect / Smart history / kill switch toggles. Also done: geo assets, Xray advanced and balancers, MTU optimizer, network / speed-test settings, backups, logs, diagnostics, WARP, Clash status, On-Demand (Wi-Fi name from the core). Open: matcher-chip rule editor, advanced route fields | Settings and sub-pages match the Mac |
| 4 — Tools (done) | done: Speed tab, clean-IP scanner, fragment finder, WARP, Lock and Share, catalog tools; every screen uses the Mac design and appearance options | Tools page matches the Mac |
| 5 — Platform features (mostly done) | done: kill switch (Windows Firewall rule / blackhole routes), OpenVPN inside sing-box, sidecars, start at login, start minimized, close to tray, localized tray. Open: per-app rules by process name, NaiveProxy (cronet) | — |
| 6 — Release (partly done) | done: CI x64 + ARM64 bundles, Authenticode / AppImage signing when the secrets exist (`WINDOWS_CERTIFICATE`, `APPIMAGE_SIGN_KEY`), release file names, in-app update check and download (SHA-256 from the release asset). Open: buy the code-signing certificate, signed update manifests, apt repository, screenshot tests (EN, FA/RTL, light) | tagged release builds from CI |

Known limits (also in [README.md](README.md)):

- Nothing is verified on real Windows / Linux machines yet (built and unit-tested from macOS).
- Unsigned builds: Windows SmartScreen warns until a code-signing certificate is configured.
- Windows: ping tunnel needs V2Open started as administrator; routing changes reconnect.
- NaiveProxy is not built for desktop.
