# Android roadmap

Each phase ships on its own branch with tests and docs (CLAUDE.md rules) and matches the Mac screens
from `./scripts/test-ui.sh` (EN, FA/RTL, light).

| Phase | Scope | Done when |
| --- | --- | --- |
| 0 — Shell (done) | Compose app, same theme/fonts/locales/RTL, tab bar, Home / Configs / Settings basics, Rust core over JNI | APK runs on the emulator and matches the Mac screenshots |
| 1 — Connect (done) | sing-box as libbox (gomobile build script), `VpnService` + tun fd, core builds the Android config, connect/disconnect, live speed/traffic/timer, foreground notification, VPN permission flow | a real config connects and traffic flows through the tunnel |
| 2 — Configs (done; editor moved to 3) | import from clipboard, QR camera, file picker, share intent and `v2open://` links; subscriptions (add, update, rename, pin, delete); search, sort, row menu (share, QR, copy, edit, delete); real delay test | everything on the Mac Configs page works |
| 3 — Settings (3a done: main page + About; 3b done: config editor; 3c done: routing, DNS, geo; 3d done: backup/restore, logs) | manual config editor (Edit), mode, log level, light/system theme, glassy cards, button size, app icon, slider/FAB, routing, DNS, geo assets, backup/restore, logs, about | Settings page and its sub-pages match the Mac |
| 4 — Android-only (4a done: per-app VPN, Quick Settings tile, start on boot, always-on; 4b done: widget, background refresh) | per-app VPN (split tunnel), always-on VPN, start on boot, Quick Settings tile, home-screen widget, background subscription refresh (WorkManager), Smart Connect | works across reboot and network changes |
| 5 — Tools (5a done: speed test and its settings; 5b done: diagnostics; 5c done: WARP; 5d done: libbox from sing-box extended; 5e done: Xray engine and Xray advanced; 5f done: Tools page with lock/seal and Lock and Share; 5g done: Network page and MTU optimizer) | speed test, diagnostics, Warp, Xray advanced, other families libbox supports (WireGuard, SSH, …) | Tools page matches the Mac |
| 6 — Release (signing, release APKs, AAB and CI build done) | signing, release APK/AAB, CI build, Compose screenshot tests + instrumentation tests, user guide, Play listing | tagged release builds from CI |
| 7 — TV (7a done: leanback launcher, banner, D-pad focus ring) | Android TV launcher entry, remote navigation, a 10-foot layout for Home and Configs | usable from the couch with a remote |
