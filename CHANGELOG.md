# Changelog

All notable changes to V2Open are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

How to edit this file: [docs/versioning.md](docs/versioning.md).

## [Unreleased]

- Core: WARP keys are now made in Rust (X25519, `x25519-dalek`) instead of `sing-box generate wg-keypair`, so phones need no sing-box binary; the Mac behaves the same. `mobile_config` keeps WireGuard `amnezia` blocks (WARP noise and full AmneziaWG), since the phone's libbox is the same sing-box extended as the Mac.
- Core: `mobile_config` takes `xray_bin` (the phone's xray executable) and runs the Mac's `front_xray` in front of sing-box: xray-capable profiles go through local xray SOCKS ports, their server addresses are added to the tun's `route_exclude_address`, pids are kept in `xray.pids` (leftovers are killed on the next connect) and `disconnect` stops them. The reply gains `engine`.
- Core: `diagnostics` takes an optional `device` object: the network facts the phone app reads from Android (network kind, uplink interface, gateway, SSID, interfaces, DNS servers, routes, HTTP proxy), used instead of the Mac's ifconfig / scutil / netstat / route. `mobile_config` now also writes the tunnel config to `config.json`, so Diagnostics lists and shows it like on the Mac. `tun*` interfaces count as tunnels; `wlan*` is Wi-Fi and `rmnet*` / `ccmni*` cellular.
- Core: on Android / iOS the speed test measures inside the app's own tunnel. There is no local SOCKS/HTTP inbound on the phone, so HTTP mode used to fall back to a direct test and say "not protected"; it now measures through the VPN and reports `vpn_active: true`. The ICMP fallback uses Android's `ping -W` (`-t` is TTL there).
- Core: `v2core` now builds for Android (and is allowed on iOS) so the mobile apps can share it. On Android the macOS-only interface binding (`IP_BOUND_IF`) is skipped, and `native/core/src/android.rs` exports JNI entry points (`Java_app_v2open_core_V2Core_init` / `_call`) over the same RPC. macOS behaviour is unchanged.
- Core: `tick` no longer runs the macOS `networksetup` / `route` commands on Android (`platform::status` returns an empty status there), so the mobile apps can call it for background group / geo updates.
- Core: new settings `per_app_packages` (Android package names, default `[]`) and `start_on_boot` (default `false`). `mobile_config` puts `per_app_packages` on the tun inbound as `include_package` / `exclude_package` for `per_app_mode` `include` / `exclude` and leaves out the Mac's process-name rules, which Android cannot match.
- Core: `.v2box` packages (`export_package` / `import_package`) are now zipped and unzipped in-process (`zip` crate plus a small ZipCrypto writer) instead of calling the system `zip` / `unzip` commands, so they work on Android. Archives stay readable by `unzip`, and password-protected ones use the same ZipCrypto scheme as before.
- Core: `logs` now reports `path`, `size` and `exists` for `core.log` when it shows `core.log` because the kind's own file is empty; the Mac Logs page showed **Missing** next to text in that case. On mobile, `mobile_config` sends the sing-box log to `core.log`.
- Core: new RPC `mobile_config` returns a ready sing-box `tun` config for the mobile apps (run in-process with libbox) without starting any process; configs that need a helper process (OpenVPN, DNSTT, MasterDNS, Ping tunnel, Naive, SSR) return `this config type is not supported on mobile yet`.

## [1.4.0] - 2026-12-10

- Configs: each group header shows badges for the kinds of config in it (V2Ray, OpenVPN, WireGuard, NPV, SSH, DNSTT). A profile imported from a file has **Export original file: <name>** in its menu, which saves that file unchanged (RPC `save_profile_file`).
- OpenVPN: imported `.ovpn` profiles go to their own **OpenVPN** group instead of Local (existing ones are moved there on launch), and the row tag reads **OVPN**. A profile's menu and Share sheet have **Export .ovpn file**, which saves a standalone config other OpenVPN clients can import, with the saved login inline (RPC `export_ovpn`).
- Configs: the group **Share** button (was Export) opens a menu: copy the subscription link, copy all current config links (the last update for subscriptions), save them as a file, or export the original imported file (Clash YAML, `.ovpn`, `.npvt`, JSON, …) unchanged. Imported files are remembered per group (up to 20); locked groups cannot be shared until unlocked.
- Sheets (rename group, add config, …) no longer slide under the bottom tab bar: the tab bar hides while a sheet is open.
- QR scan with the camera no longer crashes the app: scanning now uses Vision on camera frames, asks for camera permission first, and the app has the camera entitlement.
- Settings: **Reset settings** and **Erase configs** now ask for confirmation before running.
- Routing: the route-order button is now **Reorder** / **Done** with clearer hint text and bigger ↑/↓ buttons; it is hidden when there is fewer than two rules.
- About: redesigned. One header card shows the app icon, version and build (click to copy), signing badge, **Check for updates** and **Copy versions** (now also includes the macOS version); engine versions and engine updates follow; the duplicate version plate is gone. Engine updates no longer block the UI.

### Fixed

- OpenVPN: connecting timed out while another VPN (e.g. OpenVPN Connect) held the system default route: the server address was pinned to that VPN's tunnel instead of Wi‑Fi/Ethernet, so the handshake went through the other tunnel and died when the server swapped sessions. The server is now pinned to the physical interface's gateway, and never to another VPN's tunnel.
- OpenVPN ping showed **timeout** for servers that drop ICMP, or while another VPN (e.g. OpenVPN Connect) was up: UDP OpenVPN profiles are now probed with a real OpenVPN handshake packet (plain, `tls-auth` or `tls-crypt`) on the physical interface, the path the connection itself uses, trying every `remote` and retrying once; ICMP is only the fallback. The built-in ICMP probe also works now (it misread replies because macOS includes the IP header).
- About showed a stale `1.0.0 (1)` in dev builds: `dev-macos.sh` now copies the version and build from `macos-app/Info.plist` on every build, and the core reports its version from `Cargo.toml` instead of a hardcoded string.

- Routing: rule-set buttons no longer wrap mid-word; the "…" menu items are full-width rows.
- Settings pages: consistent card padding and spacing for fields and actions (Network, MTU, Backup, Routing); status tiles no longer truncate titles; removed a duplicated LAN description in Advanced.
- Settings keeps its scroll position after opening and leaving a sub-page.

### Added

- Test coverage for every core RPC (`tests/rpc_*.rs`), `vault` / `xray_balancers` unit tests, more Swift helper checks, and loopback E2E tests that connect a real sing-box core to a local Shadowsocks server and send traffic through SOCKS/HTTP (`tests/e2e_*.rs`, `scripts/test-e2e.sh`, run by `scripts/test.sh`).
- `CLAUDE.md`: agent guide; every feature change must update tests and docs in the same PR.
- Automated UI check `./scripts/test-ui.sh` (part of `scripts/test.sh`): builds the dev app, opens every main screen in English, Persian (RTL) and the light theme on a throw-away library, captures the real window and fails on blank, stale or wrongly sized pages. Screenshots and `report.json` are kept for review.
- `tests/ffi_lock_release.rs`: a slow subscription refresh must not block other calls through the C ABI.
- OpenVPN profiles: import `.ovpn` files (Configs → Add → OpenVPN, the File importer, or Finder "Open With"); referenced `ca` / `cert` / `key` / `tls-auth` / `tls-crypt` / credential files next to the config are inlined. Connecting runs a bundled OpenVPN 2.7 client as root (one macOS password prompt) with `route-nopull`, so V2Open routing, presets and split tunnelling still decide what goes through it. Only an allowlist of client directives is kept; scripts, plugins, management, log paths and routes from the file are dropped. Profiles share as `openvpn://` links.
- `scripts/build-openvpn.sh` builds the OpenVPN client with static OpenSSL 3.5, LZO and LZ4; `fetch-macos-engines.sh` runs it for Intel builds.
- Visual routing editor with Clash-style matchers, quick templates, and Clash `rules:` import (merge or replace).
- `hiddify://` and `sub://` deep links; Hiddify panel subscription headers (`Profile-Title`, `profile-update-interval`, `moved-permanently-to`, `profile-web-page-url`, `support-url`).
- Settings toggle to send `X-HWID` on subscription refresh; engine updates for sing-box and Xray from **Settings → About**.
- Named routing rule sets (create, duplicate, delete, switch), drag reorder in Routing edit mode, `clash://` / `clashx://`, panel **User page** / **Support** on config groups.
- sing-box stock downloads to `sing-box-upstream`; bundled extended kept unless **Upstream** runtime is selected in About.
- Local backups and v2box catalogs include `route_sets`; legacy `engines/sing-box` migrates to `sing-box-upstream`.
- `./scripts/ui-smoke.sh` for About/Routing RPC smoke; rename rule set in Routing UI.
- Panel User page / Support in group context menu; v2box import test for `route_sets.json`; live library ping test gated behind `V2OPEN_LIVE_PING`.
- Rust integration tests (deeplink, panel, route sets, v2box, backup, clash, engines, UI smoke RPC) and Swift tests for `ImportURL` / route matchers.
- Git merge tracking: `scripts/mark-merge.sh` tags (`merged/dev/*`, `sync/stage/*`, …) and GitHub PR labels (`merged-to-dev`, `on-stage`, `on-production`).
- PR labels and `merged/dev/*` git tags promote to `on-stage` / `on-production` when tier sync merges land on `stage` or `production`.
- Enforced tier PR directions (CI `Branch flow guard`, `branch-flow-validate.sh`, pre-push hook); bootstrap/protect scripts for `dev` / `stage` / `production`.

### Changed

- The app no longer freezes while slow work runs: `ping` (without throughput), `update_group`, `update_geo_asset`, `update_all_geo_assets` and the geo / subscription auto-update in `tick` now do their network I/O outside the global core lock, so other calls (and the UI, which calls the core on the main thread) answer at once. Pings of many profiles now run in parallel (16 at a time).
- About opens instantly: the code-signing check (codesign / spctl / stapler) runs once in the background instead of three times on every redraw on the main thread; `about`, `engines_status` and Diagnostics' refresh also run off the main thread.
- Rust core: `app.rs` split into `app/{geo,groups,ping,speed,logs,clash,backup,offlock}.rs` (no behaviour change).
- macOS Speed tab: speed unit toggle shows Mbps / MB/s labels with icons instead of clipped dots.
- macOS: refresh subscription groups with an update URL in the background when the app launches.
- Packet Tunnel and the core resolve sing-box from bundled extended or optional upstream binary under `~/Library/Application Support/V2Open/engines/`.

### Added

- Config groups: rename via `rename_group` and pencil action on the group row.

### Changed

- Smart Connect toggle/action only on Home (removed from config group toolbar).

### Fixed

- Importing pasted links kept only the first word of a name with spaces (`ss://…#My Server` became `My`).
- Copy as Clash YAML quotes names, passwords, servers and other strings, so `:` or `#` in a name no longer produce invalid YAML.
- Disconnect no longer runs `kill` on a core process it already stopped ("kill: No such process" in the log).
- Page titles shrink instead of being cut off when the header has wide controls (English "Speed test").
- Two `.v2box` exports/imports in the same second could share a temp folder and delete each other's files.
- `./dev-macos.sh relaunch` did not stop the running dev app when its `--daemon` agent was also running (both pids went to one `kill`), so the old build kept running.
- `clear_group` now removes local/custom groups entirely (not only their configs); delete toast shows name with Undo (`restore_group`).
- Smart Connect no longer blocks the UI during group ping; toasts use system text so Persian labels render reliably.

## [1.3.5] - 2026-11-05

Build `9`.

### Fixed

- macOS UI: centralize runtime ticks, cache main tabs, and reduce scroll chrome work to cut navigation lag.
- Subscription import: recognize panel subscription URLs (including `users-profile` links with `#` fragments), store update URLs from NPV/import, and infer missing group URLs on refresh.
- Remote subscription groups: **Delete subscription** removes the whole group instead of leaving an empty shell.

## [1.3.4] - 2026-11-05

Build `8`.

### Fixed

- Clash connections view: nested filter/sort types so release builds compile with Swift access control.

## [1.3.3] - 2026-11-05

Build `7`.

### Added

- Intel `masterdns` sidecar: built from [MasterDnsVPN](https://github.com/masterking32/MasterDnsVPN) during `fetch-macos-engines.sh` when Go is installed.
- [scripts/setup-github-secrets.sh](../scripts/setup-github-secrets.sh) uploads Apple signing secrets via `gh secret set` when local cert paths are in env vars.
- System notifications for unexpected disconnect, tunnel errors, and subscription refresh (Settings toggles). Update notifications reuse the same helper.
- About shows whether this copy is notarized, Developer ID–signed, or ad hoc (`SigningInfo`).
- [scripts/verify-macos-bundle.sh](../scripts/verify-macos-bundle.sh) prints codesign, stapler, and Gatekeeper status for a built `.app`.

### Changed

- README version table stays in sync with `VERSION` (`check-version.sh` / `bump-version.sh`).
- Release workflow skips the flaky remote TCP ping test (same as `pre-release-check.sh`).
- Clash / sing-box external controller view: search, filters, live speeds, and a short traffic chart.
- Clash API responses normalize connection metadata (host, process, network, rule fields) for the UI.
- CI build jobs run `verify-macos-bundle.sh` and attach a signing report to release notes when present.

## [1.3.2] - 2026-11-05

Build `6`.

### Fixed

- CI ping regression test no longer treats a fast datacenter link to `8.8.8.8` as a TUN-local path; TCP ping display uses microsecond timing with millisecond rounding.

## [1.3.1] - 2026-11-05

Build `5`.

### Removed

- The extra `id:` line when copying a share link or exporting group links, so pasted text stays a plain URI for other clients.

## [1.3.0] - 2026-11-05

Build `4`.

### Added

- NPV Tunnel configs import as ordinary profiles. `.npvt` and `.npvs` (NPVT1, open NPVO1, NPVS Gen-1, and Gen-2 including passphrase files) can be added from a file, Finder, the clipboard, or a QR code. A locked file asks for its passphrase. A file bound to another device is refused.
- Chain hop fields in the editor: TUIC heartbeat, 0-RTT, and disable SNI; Naive ShadowTLS SNI; SSH reserved and MTU; the full AmneziaWG key set; WARP ECH query server name.

### Changed

- The Home connection timer reads the engine `connected_at` time, so it keeps counting after the app becomes active again.
- Copying a share link appends a unique `id:` stamp so each copy can be told apart.

## [1.2.0] - 2026-11-03

Build `3`.

### Added

- Menu bar icon to connect, disconnect, and switch servers. Closing the window leaves the app running; Quit is in the menu. Optional Dock hiding.
- Update check against GitHub Releases, with a Home and About prompt, a system notification, and download-and-install that verifies the asset digest.
- Intel release zip (`macos-x86_64`) next to the Apple Silicon zip. Official sing-box, Xray, and pingtunnel are fetched at build time; dnstt-client is built when Go is available. MasterDNS is included only if an Intel `masterdns` binary is supplied.
- Release signing and notarization when Apple Developer ID, provisioning profiles, and notary credentials are configured. See [docs/signing.md](docs/signing.md) and [docs/apple-ci-secrets.md](docs/apple-ci-secrets.md).
- TUIC and AnyTLS: `tuic://` and `anytls://` links, Clash YAML, sing-box JSON, the manual editor, and sing-box outbounds. TUIC from Clash no longer fails with "unsupported protocol tuic".
- ShadowTLS v1–3 on Shadowsocks profiles (`plugin=shadow-tls;…`, Clash `plugin: shadow-tls`, editor). simple-obfs and v2ray-plugin options are passed to sing-box too.
- NaiveProxy: `naive+https://` / `naive+quic://` links and editor. Runs in the stock sing-box, now bundled as `sing-box-naive`, as a local SOCKS sidecar.
- ECH for TLS, Hysteria2, TUIC, AnyTLS and Naive: editor toggle, `ech=` link parameter, Clash `ech-opts`, sing-box `tls.ech`, and Xray `echConfigList`.
- AmneziaWG: `Jc`/`Jmin`/`Jmax`/`S1`–`S4`/`H1`–`H4`/`I1`–`I5` from WireGuard links, `.conf` text, AmneziaVPN `vpn://` exports, Clash `amnezia-wg-option`, and the editor.
- Built-in WARP: automatic Cloudflare account registration, optional WARP+ license, WARP-on-WARP, Hiddify-style `warp://` links, and a "WARP after config" chain that exits through WARP behind any other profile.
- Xray UDP noise editor (Settings → Xray advanced). Noise and TLS fragment are applied to Xray-run profiles through a `freedom` dialer outbound.

### Changed

- Profiles that Xray cannot carry exactly (AmneziaWG, Shadowsocks with a plugin or ShadowTLS, Hysteria v1, Hysteria2 with obfs or port hopping) now run on sing-box.
- Xray WireGuard outbounds now get `reserved`, MTU, keepalive, pre-shared key, allowed IPs, and both IPv4 and IPv6 addresses.
- The fragment setting now also applies to Xray-run TLS/REALITY profiles.
- WARP-after-config validates the selected profile at connect time; chain editor supports TUIC, AnyTLS, Naive, WireGuard, and WARP hops.
- Contributor docs: `development.md` (engines + protocol checklist), `rpc.md` (WARP/noise/fragment settings via `set`).
- README install steps for both `macos-arm64` and `macos-x86_64` zips; CI and Release workflows build both architectures.

### Fixed

## [1.1.0] - 2026-10-30

Build `2`.

### Added

- GitHub Actions: CI builds and tests on macOS (`cargo test`, Swift tests, `./build-macos.sh`); main-branch workflow artifacts; tag-triggered Releases with downloadable zip.
- App tunnel can pick installed Mac apps from a searchable list with their icons instead of typing process names.
- Project documentation, contributing rules, branching / PR guide, SemVer source file (`VERSION`), GitHub issue/PR templates, locale/version check scripts, MIT `LICENSE`, third-party `NOTICE`, Swift helper tests, and CI for docs + Swift tests.
- URL schemes for `v2open`, `v2box`, `vless`, `vmess`, `trojan`, `ss`, `ssr`, `hy2`, `hysteria`, `hysteria2`, `wireguard`, `ssh`, `socks`, `ping`, `dnstt`, `masterdns`, and `chain`.
- Alternate app icons shipped in the bundle.
- Locale JSON files for ten languages, loaded at runtime.
- Background scheduler (Launch Agent) for geo auto-update, on-demand, persist-tunnel, and subscription auto-update.
- Smart Connect, persist-tunnel, and reconnect-after-wake settings.
- DNS item list, DNS balancers, and Xray advanced / balancer UI.
- Light, dark, and system themes plus glassy chrome.
- Packet Tunnel Network Extension with reload support.

### Changed

- README: UI screenshots, project links (docs, contributing, issues, releases), donation addresses aligned with [DinonowDev/LazyDisk](https://github.com/DinonowDev/LazyDisk); download hero banner and install steps moved to the top.
- App icon replaced with a dimensional cyan tunnel mark, plus matching lime and violet alternates, shipped as the bundle `.icns`.
- `v2core` crate version aligned with the app marketing version (`1.1.0`).
- macOS app version string set to `1.1.0`.
- Dev and release build scripts copy locales, icons, speedometer assets, and engine binaries into the app bundle.

### Fixed

- CI: remote TCP ping self-test accepts fast WAN handshakes (>1 ms) on GitHub runners instead of requiring ≥5 ms.

## [1.0.0] - 2026-10

Build `1`.

### Added

- Initial macOS SwiftUI client, Rust `v2core`, bundled `sing-box` / Xray, routing presets, and local library.

[Unreleased]: https://github.com/DinonowDev/v2open/compare/v1.4.0...HEAD
[1.4.0]: https://github.com/DinonowDev/v2open/compare/v1.3.5...v1.4.0
[1.3.5]: https://github.com/DinonowDev/v2open/compare/v1.3.4...v1.3.5
[1.3.4]: https://github.com/DinonowDev/v2open/compare/v1.3.3...v1.3.4
[1.3.3]: https://github.com/DinonowDev/v2open/compare/v1.3.2...v1.3.3
[1.3.2]: https://github.com/DinonowDev/v2open/compare/v1.3.1...v1.3.2
[1.3.1]: https://github.com/DinonowDev/v2open/compare/v1.3.0...v1.3.1
[1.3.0]: https://github.com/DinonowDev/v2open/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/DinonowDev/v2open/releases/tag/v1.2.0
[1.1.0]: https://github.com/DinonowDev/v2open/releases/tag/v1.1.0
[1.0.0]: https://github.com/DinonowDev/v2open/releases/tag/v1.0.0
