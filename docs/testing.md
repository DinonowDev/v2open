# Testing

## Rust (`v2core`)

From `native/`:

```bash
cargo test -p v2core
```

| File | What it covers | Network |
| --- | --- | --- |
| `src/geosite.rs` (unit) | `geosite.dat` reader: groups, entry types, regex case kept; picks the smallest service group, never an umbrella (`category-*`, `geolocation-*`, `private`) or a bare-TLD entry. Builder unit tests expand site rules with related domains (user entries win, a service pulled both ways adds nothing) and run `sing-box check` on chatgpt.com / x.com expanded from the bundled `geosite.dat` | No (the check needs bundled `sing-box` and `geosite.dat`) |
| `tests/config.rs` | Share links, TUIC/AnyTLS/ShadowTLS/ECH/AWG/WARP configs pass `sing-box check`; per-app modes and browser site rules (an excluded browser with VPN sites hijacks its DNS and gets a `dns-system` server); `per_app_rules_route_real_connections` runs `/usr/bin/curl` through a real sing-box and checks the per-app route decisions | No (needs bundled `sing-box`, loopback only) |
| `tests/per_app_settings.rs` | `per_app_paths` / `per_app_domains` defaults and backup → restore / exported backup | No |
| `tests/clash.rs` | Clash YAML (incl. tuic, anytls, AWG, shadow-tls, ECH) | No |
| `tests/dns_balancers.rs` | DNS items and Xray balancer export | No |
| `tests/settings_defaults.rs` | Fresh-install setting defaults (language = English) | No |
| `tests/tunnel_hold_shared.rs` (macOS) | Two V2Open copies share a data folder: `disconnect` keeps `core.hold` while `core.pid` names another live process, clears a stale one; unit tests `shared_hold_tests` in `src/app.rs` cover the takeover check | No |
| `tests/ping.rs` | ICMP/TCP ping to a real host | Yes (small) |
| `tests/live_connect.rs` | SOCKS/TUN download using **saved** library | Yes, `#[ignore]` |
| `tests/live_matrix.rs` | Site matrix (Telegram / YouTube / Instagram) | Yes, `#[ignore]` |

`config.rs` tests **return early** if `binaries/macos/sing-box` or `assets/rulesets` are missing. Keep those files in place for a meaningful run.

`per_app_rules_route_real_connections` also **skips** (and says so with `--nocapture`) when macOS hides the kernel socket table from the test's child processes. That happens when the test binary (ad-hoc signed) is started by a host whose app may not see other apps' sockets; sing-box cannot match any process then. If it skips, check by hand: start sing-box from a shell with a generated config and `curl -x` through it, then look for `router: match[…] process_path_regex=… => route(direct)` in its debug log.

Ignored tests use `~/Library/Application Support/V2Open` and the currently selected profile. They can change system proxy and must tear the tunnel down in `Drop`. **Do not run them in CI. Do not commit `dev-logs/connection-matrix.txt`.**

Unit tests in `parser.rs`, `xray.rs`, `sidecar.rs`, `warp.rs`, and `engines.rs` cover link round-trips, panel/deeplink parsers, Clash rule import, engine path resolution, and live WARP-on-WARP (`#[ignore]`).

Integration tests in `native/core/tests/` (no GUI, loopback HTTP only):

| File | Covers |
| --- | --- |
| `deeplink_import.rs` | `hiddify://import/…`, `sub://` → subscribe |
| `panel_subscription.rs` | Panel headers, `X-HWID`, `moved-permanently-to`, group `usage` summary (limited, unlimited, expired) |
| `subscription_refresh.rs` | A refresh (two answers from one local mock URL) keeps a renamed group's name, the selected config and config ids (also when a UUID rotated); a selected config that left the subscription falls back to the group's first one; without a rename the panel title still applies |
| `routes_merge.rs` | `import_routes` replace vs `merge: true` |
| `engines_rpc.rs` | `engines_status`, user `engines/` paths; `engines_update_live_xray` is `#[ignore]` unless `V2OPEN_LIVE_ENGINE_UPDATE=1` |

RPC coverage (one temp library per test, loopback mocks only):

| File | Covers |
| --- | --- |
| `rpc_profiles.rs` | import / duplicate links, select, delete, `save_profile` (edit, create, duplicate remark), `profile_json`, `xray_json`, `export_group`, `pin_group`, `set_group_url`, `update_group` errors, `lock_group` / `unlock_group`, `erase`, `set` / `reset`, persistence across reopen, unknown method, WARP validation |
| `rpc_group_share.rs` | `group_share` / `save_group_file`: subscription URL, links, original imported files (`import` with `file_name`), locked groups refused, error strings |
| `rpc_profile_source.rs` | `family` / `families` in state, `source_file` set only on profiles a file import added and kept after a restart, `save_profile_file` and its errors |
| `rpc_openvpn.rs` | OpenVPN imports land in the OpenVPN group (explicit `group_id` wins; reopening moves old ones out of Local); `export_ovpn` file, re-import and errors |
| `rpc_untrusted_input.rs` | a restored library keeps the device-only settings (`lan_sharing`, `allow_insecure`, `allow_automation`, HWID) and drops geo names with `..` or folders; `delete_geo_asset` never leaves the geo folder |
| `rpc_recover.rs` | `recover` restores a proxy left on a dead port (empty backup, no real `networksetup` change) and leaves a live session's proxy and kill switch alone; the ports the proxy really used (`proxy-ports.json`) count, not the configured ones |
| `rpc_library_import.rs` | `import` refuses a whole library until `replace: true` (configs and settings untouched), plain links import directly, `insecure_url` |
| `rpc_pick_best_set_many.rs` | `pick_best` (off the lock) selects the reachable loopback config, `no profile`; `set_many` writes and saves every value, `missing values` |
| `rpc_mobile.rs` | `mobile_config`: tun-only config for libbox (no SOCKS/HTTP inbounds, Clash API on), Smart with several configs, error strings, sing-box log goes to `core.log`, `per_app_packages` → `include_package` / `exclude_package` without `process_name` rules, browser site rules (`per_app_domains` by package) → `package_name` rules after `sniff`, an excluded browser with VPN sites leaving `exclude_package`, new setting defaults, `amnezia` kept and every config passes the Mac's `sing-box check` (same extended revision as the phone), `xray_bin` fronts the profile with the Mac's xray, keeps its server out of the tun and `disconnect` stops it, `demand_action` (off, no rules, first match, SSID case, unmatched), `fake_dns` / `mux_enabled` reaching the tun config (Android Advanced page), `runtime` equal to `state.runtime` without the library and following `mark_connected` / `disconnect`, the Clash API secret in `mobile_config` |
| `rpc_tunnel_dropped.rs` | `tunnel_dropped` streak for Android's auto-reconnect: try at once, then 5/10/20/40 s, give up after 5 with "the tunnel stopped unexpectedly"; a failed first connect and `auto_reconnect` off do not retry; `disconnect` ends the streak; `tunnel_health` with no helpers |
| `rpc_quality.rs` | `quality` / `quality_reset` / `profile.reliability`: loopback pings to an open and a closed port build 100 % / 0 %; `quality.json` is written; connects and drops count for the running config; `profile not found` |
| `rpc_clean_ip.rs` | `scan_clean_ips` against a local listener and a local `/cdn-cgi/trace` (`colo=TST`); closed ports and IPs without a trace are left out; bad ranges error; `clean_ip_apply` keeps the CDN domain as SNI and host |
| `rpc_fragment.rs` | `find_fragment` against a local "filter" that drops a first read holding the whole SNI: baseline fails, a fragment candidate passes, `fragment_apply` stores it; an open server needs none; non-TLS configs and bad values error |
| `src/zipper.rs` (unit) | in-process `.v2box` zip: round trip with and without password, wrong password, CRC / DOS date, interop with the system `zip` / `unzip` when installed |
| `rpc_routing_dns.rs` | presets, `toggle_route`, `delete_route`, `import_routes` (replace + flags), export → import round trip, `delete_route_set` guards, `import_hosts`, DNS items (`save_dns_item`, `set_active_dns`, `delete_dns_item`), `save_xray_advanced`, Xray balancers |
| `rpc_backup_share.rs` | backup rename / export / delete / import / restore, raw payload import, `backup_payload` + `restore_file` (Android cloud folder), `seal` / `unseal`, password `.v2box` round trip, device / allowed-ids / expiry locks, `share_locked` for one profile |
| `rpc_system.rs` | `fp=unsafe` never reaches sing-box (`mobile_config`, Smart, REALITY, `prepare` + `sing-box check`), geo assets (download from a mock server, tiny download, file import, delete, built-in guard), logs + `clear_logs`, sidecar logs with the fronting `xray-*.log`, `about` vs `VERSION`, `processes`, `diagnostics`, `prepare` (+ `sing-box check`), WARP chain guard, `mark_connected` / `disconnect`, connect error phase, Clash RPC errors |

Unit tests also cover `vault.rs` (seal / open / tamper / lock hash) and `xray_balancers.rs` (legacy migration, export, rules). Security unit tests: `platform.rs` (`shell_quote_tests`: hostile values such as `$(…)` and backticks stay literal in bash and in a real root-style script), `app/geo.rs` (`safe_geo_name`), `app/groups.rs` (header links must be `http(s)://`), `npv.rs` (PBKDF2 round cap), `zipper.rs` (a zip bomb is refused), `local_auth.rs`, `app/logs.rs` (tail reads only the end), `app/speed.rs` (`latency_stats`: jitter is the spread between samples, not a handshake; `a_stalled_download_ends_by_its_deadline`: a local server that stops sending ends the download by its deadline), `elevate.rs` (the one-prompt root helper, started with plain bash: runs commands, refuses a wrong secret, a replayed sequence number and a changed command, exits with the app). `platform.rs` `a_new_start_survives_the_old_supervisor` starts two TUN supervisors over one hold with real sing-box (no root): the old one must not stop the new tunnel.

### E2E (loopback, real engine)

`./scripts/test-e2e.sh` (also part of `./scripts/test.sh` and `cargo test -p v2core`). Needs `binaries/macos/sing-box`; skips without it. No internet, no root, no system proxy change.

| File | Journey |
| --- | --- |
| `e2e_proxy_connect.rs` | import an `ss://` link for a local sing-box Shadowsocks server → connect in proxy mode → HTTP GET through **SOCKS** and **HTTP** inbounds reaches a local target and is seen by the server → Clash API status → `tick` → disconnect closes the inbound. Also: a `block` route rejects its domain; a wrong key delivers no traffic; `reload_routing` applies App tunnel site rules and LAN bypass to the running sing-box (same pid, SIGHUP) without a reconnect; SOCKS / HTTP ports held by another program move to free ones for that connection (`runtime.moved_ports`, traffic and a reload on the new ports, settings unchanged) and the next connect returns to them once free; `prepare` returns the moved port; connecting again while connected reuses the same ports. |
| `e2e_reconnect.rs` | sing-box killed after connect (proxy mode) → `tick` starts a new one and traffic flows again; with `auto_reconnect` off the drop is reported as `the tunnel stopped unexpectedly` |
| `e2e_mobile_openvpn.rs` | mobile OpenVPN and sidecars: an `.ovpn` (certificates in `tests/fixtures/openvpn`) becomes an `openvpn-client` endpoint that passes `sing-box check`; TLS + `tls-auth` over UDP and static key over TCP each carry a real HTTP request to a loopback `openvpn-server` of the same sing-box extended (tun swapped for SOCKS); OpenVPN error strings; SSR as a local SOCKS bridge with its server in `route_exclude_address`; DNSTT from `tools_dir` (a stand-in helper): bridge port, resolver excluded, pid in `xray.pids`, stopped on reconnect; missing helpers → unsupported, Smart skips them. |
| `e2e_ffi_journey.rs` | the same calls the Swift app makes, through `v2_init` / `v2_call` / `v2_free`: "not ready" before init, error envelopes, import → rename group → select → preset → backup → erase → restore, `speed_progress`, then a real connect + traffic + disconnect. |
| `ffi_lock_release.rs` | `update_group` waits on a slow local server while `state` and `set` are called through `v2_call`; they must answer within 1 s (the network wait runs without the core lock). |
| `ffi_lock_release_clash.rs` | `clash_delay` waits on a slow fake Clash API while `state` is called through `v2_call`; `state` must answer within 1 s; `clash_status` while disconnected and the `missing proxy name` error. |
| `ffi_lock_release_reload.rs` | `reload_routing` runs a slow `sing-box check` (a wrapper around the bundled binary) while `state` is called through `v2_call`; `state` must answer within 1 s. |
| `ffi_lock_release_scan.rs` | `scan_clean_ips` waits on a slow local `/cdn-cgi/trace` while `state` answers at once through the C ABI |
| `ffi_lock_release_fragment.rs` | `find_fragment` waits on a slow local TLS server while `state` answers at once |
| `ffi_mtu_lock_release.rs` | `optimize_mtu` searches against a slow local target (`tests/common/mtu_server.rs`) while `state` is called through `v2_call`; it must answer within 1 s. |

Fixtures are in `tests/common/e2e.rs`. E2E tests take `serial()` so they never race for ports.

```bash
cargo test -p v2core deeplink panel routes engines
cargo test -p v2core engines_update_live_xray -- --ignored   # optional, downloads Xray
```

```bash
# only if you intend to hit your own configs
cargo test -p v2core -- --ignored --nocapture
```

OpenVPN: `openvpn.rs` and `sidecar.rs` unit tests cover `.ovpn` parsing, the directive allowlist, links, the handshake ping packet (plain / `tls-auth` / `tls-crypt`, loopback UDP server), log parsing, the bridge config (`sing-box check`) and the root script (`bash -n`). Two `#[ignore]` tests skip unless `V2OPEN_OVPN_IN` points to a real `.ovpn`:

```bash
# runtime config only, no root: then run binaries/macos/openvpn --config out.ovpn to see TLS/auth succeed
V2OPEN_OVPN_IN=a.ovpn V2OPEN_OVPN_OUT=out.ovpn V2OPEN_OVPN_USER=u V2OPEN_OVPN_PASS=p cargo test -p v2core --lib -- --ignored live_runtime_config
# handshake ping probe against the real server (default route and physical interface)
V2OPEN_OVPN_IN=a.ovpn cargo test -p v2core --lib -- --ignored --nocapture live_udp_probe
# full connect (asks for the Mac password), fetches V2OPEN_OVPN_PROBE through the bridge
V2OPEN_OVPN_IN=a.ovpn V2OPEN_OVPN_PROBE=http://10.8.0.1:8080/ V2OPEN_OVPN_EXPECT=vpn-ok cargo test -p v2core --lib -- --ignored --nocapture live_openvpn_connect
```

When you change `parser`, `builder`, `routing`, DNS items, or Xray export, add or extend a **non-ignored** test with `example.com` and the sample UUID already used in `config.rs`.

---

## Swift

There is no Xcode project and no `xcodebuild test`. Helper tests compile with `swiftc`:

```bash
./scripts/test-swift.sh
```

Sources: `macos-app/Tests/SwiftTests.swift` plus the helper files listed in `scripts/test-swift.sh` (formatting, locales, tunnel app list, import URLs, route matchers, `.ovpn` inlining, log classifier heuristic, `ui.lock` ownership). Do **not** put `@main` test files under `macos-app/Sources/` or the app will fail to link.

When you add a pure helper (formatting, parsing a version string, locale lookup), add a `check("name", …)` line in `SwiftTests.swift` in the same PR.

Automated smoke (no XCTest UI host):

```bash
./scripts/ui-smoke.sh
# or: cargo test -p v2core smoke_about_engines_routing_navigation ...
```

Live engine download (optional, network):

```bash
V2OPEN_LIVE_ENGINE_UPDATE=1 cargo test -p v2core engines_update_live_xray -- --ignored
V2OPEN_LIVE_ENGINE_UPDATE=1 cargo test -p v2core engines_update_live_singbox -- --ignored
V2OPEN_LIVE_PING=1 cargo test -p v2core ping_sets_positive_ms_for_real_host -- --ignored
```

### Automated UI check

```bash
./scripts/test-ui.sh                         # builds V2Open-Dev.app, ~1 min
V2OPEN_UI_PAGES=about,logs ./scripts/test-ui.sh   # only these pushed pages (tabs always run)
V2OPEN_UI_OUT=/tmp/v2open-ui ./scripts/test-ui.sh # keep screenshots in a known folder
V2OPEN_SKIP_UI=1 ./scripts/test.sh                # skip it (e.g. over SSH)
```

The app starts with `V2OPEN_UI_SNAPSHOT=<dir>` and `V2OPEN_DATA_DIR=<temp>` (`macos-app/Sources/App/UISnapshot.swift`): it imports two sample profiles, subscribes to a loopback subscription that `test-ui.sh` serves with a fake `subscription-userinfo` header (`V2OPEN_UI_SUB_URL`, so Configs shows the usage card), opens every tab and pushed page in English and Persian (dark) and the tabs in the light theme, then drags the window wider (`wideWidth`, 860 pt) and shots the tabs again in English dark and Persian light (`<lang>-<theme>-wide-<page>.png`), then shots the tabs once more in English dark with the fixed connect button on (`fab_fixed`, `<lang>-<theme>-fab-<page>.png`), shots the launch update prompt for a made-up release in English and Persian (`<lang>-dark-update_prompt.png`, `AppUpdater.previewPrompt`), captures the real window and writes `<lang>-<theme>-<page>.png` plus `report.json`. A page fails when it is smaller than the app frame, nearly one colour (blank), identical to the previous page (stale: the main thread was blocked, or navigation did not happen), or Persian is not right-to-left. The rules are in `UISnapshotCheck.swift` and unit tested in `SwiftTests.swift`. Snapshot mode does not take the UI lock, start schedulers or updaters, or touch the real library. The app is started with `-ApplePersistenceIgnoreState YES`, so a window minimized in an earlier run (or in the dev app) does not reopen minimized and fail every page with "no window". Needs a logged-in GUI session; it skips itself without one.

Add a page to `UISnapshot.allStacked` when you add a pushed screen. Look at the PNGs when you change layout: the check catches blank, frozen and clipped-window pages, not every visual detail.

Remaining manual checks for layout:

1. Build with `./dev-macos.sh run`.
2. Exercise the changed screen end to end (tap, type, save, navigate away and back).
3. Visit every tab that reads the same `settings` / `groups` / `runtime` keys.
4. Check empty, error, and RTL (`language = fa` or `ar`) if layout changed.
5. For Packet Tunnel work, test on a signed build ([signing.md](signing.md)); unsigned dev may take the child-process fallback.

Write the path you clicked in the PR template.

**Manual E2E (features without XCTest):**

| Check | Steps |
| --- | --- |
| Engine update UI | Settings → About → Update sing-box / Xray; reconnect VPN; About shows new version |
| `hiddify://` from browser | Open `hiddify://import/https://…#name` or panel button; app imports subscription |
| `send_hwid` | Enable under Settings; refresh group; panel sees device id (or mock test in `panel_subscription.rs`) |
| Visual routing | Settings → Routing → rule sets, drag reorder, matchers, Clash import; connect and verify rule behavior |
| Panel links | Remote group with panel headers → **User page** / **Support** icons on group card |
| `clash://` | Open `clash://install-config?url=https://…`; app subscribes |
| sing-box upstream | About → Update sing-box → set runtime to Upstream; bundled extended unchanged when switched back |

---

## Scripts

```bash
./scripts/check-docs.sh       # locales + version copies
./desktop/scripts/check-deb-deps.sh  # Linux .deb: no hard Depends on packages new Ubuntu/Debian dropped (policykit-1)
./scripts/test-swift.sh       # macOS only
./scripts/test-e2e.sh         # loopback E2E (real sing-box)
./scripts/test-ui.sh          # automated UI screenshots (builds the dev app)
./scripts/test.sh             # docs + Swift + RPC smoke + E2E + UI + cargo test -p v2core
```

Android (`mobile/android`, see its README):

```bash
mobile/android/build-core.sh                         # libv2core.so for arm64-v8a, armeabi-v7a and x86_64 (needs the NDK)
mobile/android/build-libbox.sh                       # app/libs/libbox.aar from sing-box source (Go + gomobile; GOPROXY=direct if proxy.golang.org is blocked)
mobile/android/build-helpers.sh                      # jniLibs/<abi>/libdnstt.so, libmasterdns.so, libpingtunnel.so (Go + NDK; GOPROXY=direct likewise)
# Where proxy.golang.org's storage returns 403 for some modules: GOPROXY='https://proxy.golang.org|direct' (falls back to the module's own repo, still checked against sum.golang.org); for cronet-go (Naive) a sparse fetch of lib/android_* plus CRONET_DIR=<checkout> ./build-libbox.sh (see the script).
(cd mobile/android && ./gradlew assembleDebug)       # APK in app/build/outputs/apk/debug
V2OPEN_ANDROID_ALLOW_DEBUG=1 mobile/android/build-release.sh  # the release workflow's build: one APK per ABI + universal, named for the release, in dist/
(cd mobile/android && ./gradlew testDebugUnitTest)   # JVM unit tests (app/src/test): speed / byte / timer formatting, alerts, share formats, Clash connection filters, app update version / APK picking by the phone's ABI, GitHub SHA-256 digest, APK hashing and once-per-version notification (`AppUpdateTest`), App tunnel picker order (`AppPickerTest`), connect / disconnect / toggle actions for shortcuts and automation apps (`ControlTest`), On Demand rule lines (`DemandRuleTest`), app icon options and launcher aliases (`AppIconTest`), cloud folder file names and order (`CloudFolderTest`), subscription usage rings, levels and labels (`SubscriptionUsageTest`), App tunnel keys that restart the tunnel (`LiveRoutingTest`), state polls keeping the same `groups` instance when nothing changed (`StatePollTest`), when the launch update prompt opens (`UpdatePromptTest`, same cases as the Swift `update prompt …` checks), the connected poll reading `runtime` between full `state` reads (`ConnectedPollTest`), unique lazy keys for each config row on the Configs page (`ConfigRowKeysTest`), capped reads of shared files (`LimitsTest`), the link-import preview (`LinkPreviewTest`), pinging on open and not again on a quick return (`OpenPingTest`, same cases as the Swift `auto ping …` checks), what a config build does when it finishes after Cancel, a timeout or a newer Connect (`ConnectCancelTest`), the VPN notification line for Connecting / Connected and when picking a config switches the tunnel (`VpnNotificationTest`, same cases as the Swift `select: …` checks), what Home shows right after the tunnel stops (`StoppedRuntimeTest`), what the core's `protect` callback answers with no VPN, a protected socket, a failure and the "is a VPN up" query (`ProtectTest`)
```

`tests/rpc_mtu.rs` covers `optimize_mtu` against a local target that drops bodies over a size: the result, reaching 1500 with default settings, the MasterDNS bounds not limiting it, the no-answer error that keeps the MTU, and the search after `mark_connected` on mobile, which must not go through the local HTTP port. `tests/rpc_mobile.rs` covers the `mobile_config` RPC (tun-only config, Smart, error strings, sing-box log to `core.log`). `src/zipper.rs` unit tests cover the in-process `.v2box` zip (round trip with and without password, wrong password, CRC/DOS date, and interop with the system `zip`/`unzip` when installed). The Android app has JVM unit tests for its pure helpers (`app/src/test`, `./gradlew testDebugUnitTest`, e.g. `FormatTest`, `AlertsTest` for the subscription alert limits, `ShareFormatsTest` for link normalization and Clash YAML, `ClashConnectionsTest` for the Clash page's search, filters and sort); check screens by hand on the emulator against the Mac screenshots from `./scripts/test-ui.sh` (Home, Configs, Settings in EN, FA/RTL and light).

Manual Android checks on the emulator (loopback, no real configs): run a local sing-box Shadowsocks server on the Mac (`127.0.0.1`, any port), import `ss://…@10.0.2.2:<port>` with `adb shell am start -a android.intent.action.VIEW -d 'v2open://import?text=<url-encoded link>'`, then
- Connect / Disconnect from Home: the VPN key icon appears, the SS server logs connections, `adb shell ip addr show tun0` is gone after Disconnect.
- Configs: Add sheet (clipboard, Scan QR with the camera permission prompt, photo QR, file picker), search, sort cycle, ping one config / group / all, group rename, pin, update URL, copy/share, delete + Undo, config menu (copy link and JSON, Show QR, share, delete).
- Settings: change each select/toggle and check `adb shell run-as app.v2open cat files/V2Open/library.json` (`settings`); Mux concurrency saves only with Save; Reset settings keeps every config; About shows the app, libbox and Android versions.
- Editor: config menu → Edit, change name and port, Save; `library.json` has the new remark, an int port and a rebuilt link. Add → Manual config saves a new VLESS config; switching to Chain and adding a hop stores it under `data.chain`.
- Routing / DNS / Geo (Settings → Network): load the Iran preset, toggle a rule and edit its matchers, then check `routes` in `library.json`; DNS page hosts and the DNS servers page active pickers and server editor save to `settings`; on Geo files, Update one rule set (needs internet) and its date changes; leaving a sub-page returns Settings to the same scroll position.
- App tunnel / tile / boot (phase 4a): Settings → Network → App tunnel, mode Except these apps, pick Chrome; Connect, then `adb shell ip rule | grep uidrange` skips Chrome's uid (`adb shell pm list packages -U com.android.chrome`). `adb shell cmd statusbar add-tile app.v2open/.vpn.VpnTileService` and `click-tile` toggle tun0; Home shows the tile-started connection. Turn on Always-on VPN in Android's VPN settings after `am force-stop app.v2open`: tun0 comes up. Turn on Start on boot, disconnect, `adb reboot`: tun0 is up after boot.
- Speed test (phase 5a): Speed tab, GO while disconnected → gauge, live numbers and the orange "not protected" card; connect a config (a local sing-box Shadowsocks server on the Mac, `10.0.2.2` from the emulator) and run again → green "Connected" card with the exit IP; switch to TCP in Speed test settings → latency only; switch tabs mid-test and come back → still running. `rpc_mobile.rs` checks the in-tunnel plan.
- Diagnostics (phase 5b): Settings → Data → Diagnostics while disconnected → Wi-Fi, `wlan0`, IPv4 gateway (`10.0.2.2` on the emulator), device DNS; connect → health card green, `tun0` with the TUN badge, routes through `tun0`, `config.json` listed with its size; **Request location permission** → allow → SSID `AndroidWifi` and a BSSID; routing table and live config sheets open and copy. `rpc_mobile.rs` checks the `device` facts.
- WARP (phase 5c): Settings → Network → WARP → **Create WARP config** → a "Registered · free" row (if the emulator's network blocks Cloudflare, connect through the local Shadowsocks server first); select it on Configs and connect → Speed test shows a Cloudflare exit IP (`104.28.x.x`). `warp.rs` checks the Rust key pair against RFC 7748.
- sing-box extended on Android (phase 5d): `./build-libbox.sh` builds libbox from `shtorm-7/sing-box-extended` at the Mac's tag; connect a WARP profile (noise on) and a Shadowsocks profile → both carry traffic. `rpc_mobile.rs` keeps the `amnezia` block and runs every `mobile_config` through the Mac's `sing-box check` (same revision as the phone).
- Cloud folder (Android): Settings → Network → Advanced → Choose folder (Documents on the emulator, Google Drive on a phone) → Back up now writes `V2Open-backup-<time>.json`; turn Auto sync on and press Home → `V2Open-latest.json` appears; change a setting, Restore → it comes back; Delete removes the file.
- OpenVPN and sidecars on Android: `./build-libbox.sh` (now `with_openvpn,with_naive_outbound`) and `./build-helpers.sh` (`libdnstt.so`, `libmasterdns.so`, `libpingtunnel.so` in `jniLibs`); import a real `.ovpn` → connect → the Speed tab measures through it; a TAP `.ovpn` shows the TAP error. With a DNSTT profile, `ps -A | grep libdnstt` shows the helper while connected and not after disconnect.
- Subscription usage on Android: add a panel subscription that sends `subscription-userinfo` → the Configs group shows the two rings (data left, days left, expiry date; Persian calendar in Persian); a local group shows no card.
- App tunnel live reload on Android: connected, Settings → App tunnel → add or remove an app → after ~1 s the toast **Core reloaded** shows and the app follows the new list.
- Xray on Android (phase 5e): `./build-xray.sh` builds `libxray.so` (Mac's Xray tag); connect a Shadowsocks profile → `ps -A | grep libxray` shows `xray run -c …/xray-0-0.json`, the Speed tab measures through it, disconnect stops it. Settings → Network → Xray policy and balancer: noise on/add/save, add and delete a balancer. `rpc_mobile.rs` `mobile_config_fronts_xray_and_keeps_its_server_out_of_the_tun` runs the Mac's xray through `mobile_config` + `disconnect`.
- Tools (phase 5f): Settings → Data → Tools: lock group with a short password → "password is too short"; Copy Xray JSON → "Copied"; Lock backup / Open locked file through the file picker; config menu → Lock and Share → Lock and Copy → "Saved".
- Network (phase 5g): Settings → Network → Network: change MTU and Save → `settings.mtu` in `library.json`; Run MTU test → the button shows "…", the page keeps scrolling, then Last MTU is set (1500 on a normal network); with Wi-Fi off it shows "the MTU test endpoint did not answer" and the MTU stays; turn on Optimize MTU on connect and connect → `mtu_last_result` changes.
- Background update / widget (phase 4b): serve a base64 subscription on the Mac (`python3 -m http.server 18399 --bind 127.0.0.1`) as a group's update URL `http://10.0.2.2:18399/…`, turn on Settings → Auto update groups, `dumpsys jobscheduler | grep app.v2open` shows job 4201; go Home, `am kill app.v2open`, set `sub_last_auto_update` to 0 in `library.json`, `cmd jobscheduler run -f app.v2open 4201`: the group has the served configs (`force-stop` clears the job until the app opens again). Add the V2Open widget from the launcher: it shows the config and state in Inter / Vazir (mirrored in Persian); its button connects and disconnects and the tile / app follow.
- Backup / Logs (Settings → Data): Create backup, Rename, Restore (confirm sheet), Delete; Export library with password `test1234` to Downloads and check it on the Mac with `unzip -P test1234 -l`; Import library with a wrong and then the right password. Connect with log level Info, open Logs: the error tab shows `core.log` with **On disk**, level filter Error keeps only ERROR lines, Clear empties it.

`./scripts/test.sh` is the bar before you request review. GitHub Actions (`.github/workflows/ci.yml`) run docs checks on Ubuntu and Swift tests on macOS; `.github/workflows/android.yml` builds the APKs and runs the Android JVM unit tests (`testReleaseUnitTest`) on Ubuntu, on pull requests that touch `mobile/android`, `native`, locales or fonts.

---

## Desktop (Windows, Linux)

The Tauri app in `desktop/` has no automated UI test yet (roadmap phase 6). Check the build and the core on those OSes:

```bash
# Core compiles for the desktop targets (from native/). A Windows check from a Mac needs cargo-xwin
# (ring's C code needs the MSVC headers); a Linux check needs a Linux C toolchain or runs on Linux CI.
cargo xwin check -p v2core --target x86_64-pc-windows-msvc
cargo check -p v2core --target x86_64-unknown-linux-gnu
cargo test -p v2core --lib desktop_os          # reg.exe / tasklist / ip-route / IP Helper parsers, GNOME + KDE proxy,
                                               # kill-switch and PowerShell supervisor builders (any OS)
cargo test -p v2core --lib desktop_helper openvpn_runs_in_singbox   # exe_name, bind_socket_iface, OpenVPN-in-sing-box
cargo test -p v2core --lib wifi                 # netsh / nmcli / iwgetid Wi-Fi name parsers (On-Demand on desktop)

# The Tauri crate (own Cargo.lock, not in the native/ workspace)
cd desktop/src-tauri && cargo check            # macOS / Windows / Linux
cargo test --lib                               # shell: save dialogs (write_text), QR SVG decoded back with rqrr,
                                               # notifications (notify.rs: drop vs Disconnect, errors once, subscription limits, wake),
                                               # every_app_icon_decodes (Mac app icons bundled for set_app_icon),
                                               # only_core_files_are_revealable (reveal_path refuses other paths)
cargo tauri dev                                # runs the app (macOS works for UI work)
```

AppImage update metadata (needs `zsyncmake`, `brew install zsync` on a Mac): after `bash desktop/scripts/sync-assets.sh`, `desktop/src-tauri/gen/linux/V2Open.desktop` has `X-AppImage-Version` equal to `tauri.conf.json`'s version; `desktop/scripts/name-bundles.sh linux amd64 <out> <bundle dir>` writes `V2Open-<v>-linux-x64.AppImage.zsync` whose `URL:` line is the renamed AppImage. On a built AppImage, `./V2Open-*.AppImage --appimage-updateinformation` prints the `gh-releases-zsync|…` string, and `desktop-file-validate` accepts the extracted `V2Open.desktop`. `cargo test --lib update::` checks the in-app updater never picks the `.zsync` asset.

`.github/workflows/desktop.yml` runs `cargo test -p v2core --lib desktop_os` and `cargo tauri build` on `windows-latest` and `ubuntu-22.04` for pull requests that touch `desktop/`, `native/`, locales or fonts, and uploads the bundles. The integration tests in `native/core/tests/` are Unix-only (they use `std::os::unix`), so they do not run on Windows.

Manual checks on a Windows 11 / Ubuntu VM: import a loopback Shadowsocks link (local sing-box server, like the E2E tests), connect in **System proxy** mode → Internet Options (Windows) or GNOME Settings → Network → Proxy shows `127.0.0.1`; disconnect → the old values are back; kill the app while connected and start it again → `recover` restores the proxy. On KDE Plasma, System Settings → Network → Proxy shows the same values (a running Firefox / Chrome picks them up); on Windows an open Edge uses the proxy without a restart (WinINet refresh). Switch to **VPN tunnel**: on Windows without admin one UAC prompt appears (Cancel → `VPN permission was denied`), after Yes a `tun0` Wintun adapter appears (needs `wintun.dll` next to `sing-box.exe`) and disconnect removes it without a second prompt; on Linux the same with the polkit prompt. While connected in TUN mode, ping a config: the result must match the ping with the tunnel off (probes leave through the physical NIC), not ~1 ms. Kill switch on, TUN connected, kill `sing-box` from Task Manager / `sudo kill`: after the restart fails, the internet is blocked but the LAN works; disconnect (or start the app again after a crash, `recover`) lifts the block. Import an `.ovpn` and connect: it runs inside sing-box (extended build). No black console window must flash at any point (Windows). Settings → Language → فارسی mirrors the layout. On Demand: add a rule `Wi-Fi <this network's name> → Disconnect` and `Ethernet → Connect`, then switch networks with the app in the tray: it connects and disconnects within a few seconds. Configs: right-click a row → Show QR, scan it with a phone; Delete a group → Undo brings it back. Notifications: connect, kill `sing-box` with auto-reconnect off → a **Disconnected** notification (none after pressing Disconnect). Reconnect after wake on, connected, sleep the machine for a minute and wake it → the tunnel comes back. Design: put the window at 418 × 716 next to the Mac screenshots from `./scripts/test-ui.sh` (Home, Configs, Speed, Settings, Tools, Network) in English, فارسی and the light theme; Settings → Glassy cards, Connect button size, App icon (the window and tray icon change), Classic slider, Fixed connect button (next to the tab bar, hidden on Home; Home only hides it and the Configs dock), then Reset appearance. Speed → GO → the Mac gauge moves and the download / upload cards light up. Tools → click `config.json` → the file manager selects it.

---

## What “good” looks like

Every feature change updates its tests and docs in the same PR (see [CLAUDE.md](../CLAUDE.md)).


- Parser change: `cargo test -p v2core` plus a new sample link in `config.rs`
- Helper / formatting / locale lookup: a line in `macos-app/Tests/SwiftTests.swift`
- Setting change: defaults + migrate + locale keys + user guide table
- RPC change: documented in [rpc.md](rpc.md), error string stable, a `core.call` test in `tests/rpc_*.rs`
- Connect / routing / traffic change: extend `e2e_proxy_connect.rs`
- Visual change: screenshot or short recording on the PR
- Engine binary swap: [binaries.md](binaries.md) + `VERSIONS` + [NOTICE](../NOTICE) if license/upstream changed

Do not add tests that require a paid VPN account or that print real share links.
