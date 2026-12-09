# Changelog

All notable changes to V2Open are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

How to edit this file: [docs/versioning.md](docs/versioning.md).

## [Unreleased]

### Added

- App tunnel: **site rules** for browsers (Safari, Chrome, Firefox, Edge, Brave, Arc, Opera, Vivaldi, …). Open the globe button on a browser in the per-app list and add domains or pasted links, each sent through the VPN or direct, matched as domain + subdomains, exact domain, or keyword. They override the browser's app-wide include/exclude. Saved as `per_app_domains` (kept in backups and exports) and built as sing-box rules that AND the browser's process with the domains; also applied when Xray is the engine, because sing-box fronts it.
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

- macOS Speed tab: speed unit toggle shows Mbps / MB/s labels with icons instead of clipped dots.
- macOS: refresh subscription groups with an update URL in the background when the app launches.
- Packet Tunnel and the core resolve sing-box from bundled extended or optional upstream binary under `~/Library/Application Support/V2Open/engines/`.

### Added

- Config groups: rename via `rename_group` and pencil action on the group row.

### Changed

- Smart Connect toggle/action only on Home (removed from config group toolbar).

### Fixed

- Per-app exclude/include had no effect on most apps: rules matched only the main executable name, but Chrome, Edge, Brave and Electron apps open their connections from `<Name> Helper` processes, and Safari from `com.apple.WebKit.Networking`. Rules now use `process_path_regex` on the executable, the app bundle (its path is saved as `per_app_paths`) and known helpers. Connecting with per-app rules skips the Packet Tunnel extension, which cannot tell apps apart, and per-app DNS rules no longer override `hosts` entries.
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

[Unreleased]: https://github.com/DinonowDev/v2open/compare/v1.3.4...HEAD
[1.3.4]: https://github.com/DinonowDev/v2open/compare/v1.3.3...v1.3.4
[1.3.3]: https://github.com/DinonowDev/v2open/compare/v1.3.2...v1.3.3
[1.3.2]: https://github.com/DinonowDev/v2open/compare/v1.3.1...v1.3.2
[1.3.1]: https://github.com/DinonowDev/v2open/compare/v1.3.0...v1.3.1
[1.3.0]: https://github.com/DinonowDev/v2open/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/DinonowDev/v2open/releases/tag/v1.2.0
[1.1.0]: https://github.com/DinonowDev/v2open/releases/tag/v1.1.0
[1.0.0]: https://github.com/DinonowDev/v2open/releases/tag/v1.0.0
