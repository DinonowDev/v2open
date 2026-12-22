# V2Open for Android

Kotlin + Jetpack Compose app that reuses the Mac app's Rust core (`native/core`) over JNI and copies its design 1:1:
colours from `macos-app/Sources/Design/Theme.swift`, Inter/Vazir from `assets/fonts`, strings from
`macos-app/Resources/Locales` (fonts, locales and the app icon are copied in at build time, not duplicated).

## Build

Needs the Android SDK (API 36), the NDK, JDK 17+ and Rust with the Android targets (`build-core.sh` adds them).
Builds on macOS or Linux; without `ANDROID_HOME` the scripts look in Android Studio's default SDK folder
(`~/Library/Android/sdk` on macOS, `~/Android/Sdk` on Linux).

```bash
./build-core.sh            # builds libv2core.so into app/src/main/jniLibs (arm64-v8a, armeabi-v7a, x86_64)
./build-libbox.sh          # builds app/libs/libbox.aar from sing-box extended (the Mac's engine), once per version
./build-xray.sh            # builds jniLibs/<abi>/libxray.so from Xray-core (the Mac's tag), once per version
./build-helpers.sh         # builds jniLibs/<abi>/libdnstt.so, libmasterdns.so, libpingtunnel.so (the Mac's sidecars)
./gradlew assembleDebug    # app/build/outputs/apk/debug/app-debug.apk (installs as app.v2open.dev, next to the released app)
./build-release.sh         # signed release APKs (per ABI + universal) and the Play .aab in dist/, as the release workflow builds them
```

Releases: the `Android` job in `.github/workflows/release.yml` runs `build-release.sh` on an Ubuntu runner on each `v*` tag and
attaches `V2Open-<version>-build<N>-android-<abi>.apk` to the GitHub Release. The signing key comes from
repository secrets ([docs/release.md](../../docs/release.md#android-signing-on-ci)).
The `Android` workflow (`.github/workflows/android.yml`) runs the same script on pull requests that touch the app or the
core, and uploads the APKs as the `V2Open-android` artifact on every push to `production` or a manual **Run workflow**.
Download steps for users: [README.md#android](../../README.md#android).

## Status

| Area | State |
| --- | --- |
| Theme, fonts, locales, RTL, light/dark | done |
| Home, Configs (import from clipboard, select, ping), Settings (language, theme, button size) | done |
| VPN tunnel (`VpnService` + sing-box libbox via gomobile), timer, live traffic, notification | done (phase 1) |
| Configs page: Add sheet (clipboard, QR camera/photo, files), share intent, search, sort, group actions (ping, update, rename, pin, update URL, copy/share, delete + undo), config menu (ping, copy link/JSON, QR, share, delete) | done (phase 2) |
| Manual config editor (Add → Manual config, config menu → Edit): every protocol, chain hops, AmneziaWG, WARP license/re-register | done (phase 3b) |
| Settings page: language, log level, theme, glassy cards, button size, reset appearance, insecure/IPv6, device ID, send HWID, Mux, throughput test, Smart Connect strategy, reset/erase, About | done (phase 3a) |
| Routing (route sets, presets, Clash rules, rule editor), DNS (servers, hosts), geo files and rule sets | done (phase 3c) |
| Backup/restore (`.v2box` export/import, restore, rename, delete), logs (tabs, filter, live, copy/export/clear) | done (phase 3d) |
| App tunnel (per-app VPN), Quick Settings tile, start on boot, always-on VPN | done (phase 4a) |
| Home-screen widget, background subscription and geo refresh (JobScheduler) | done (phase 4b) |
| App update from GitHub Releases: check at launch and every 6 h in the background, notification, in-app APK download (SHA-256 + signing-key check) and system installer | done |
| Launcher shortcuts (Connect / Disconnect, Speed test, Configs) and automation actions (`app.v2open/.Automation`, Settings → Allow automation apps) | done |
| Speed tab (gauge, ping/jitter/latency, exit IP) and Speed test settings | done (phase 5a) |
| Diagnostics (network, interfaces, proxy, DNS, routes, files, live config, copy report) | done (phase 5b) |
| WARP page (create, WARP-on-WARP, license, WARP chain) | done (phase 5c) |
| libbox from sing-box extended (same as the Mac): AmneziaWG, WARP noise | done (phase 5d) |
| Xray engine (`libxray.so` in front of sing-box, as on the Mac) and Xray advanced | done (phase 5e) |
| Tools page (`ToolsScreen`, Settings → Tools): snapshot, shortcuts, lock backup / open locked file (`seal`/`unseal`), lock / unlock group, copy Xray JSON; config menu → Lock and Share (`share_locked` to a `.v2box` or the clipboard) | done (phase 5f) |
| Network page (`NetworkScreen`, Settings → Network → Network): tunnel MTU, enforce routes, include local, XHTTP optimization, logging, MTU optimizer (on connect, last result, run). No SOCKS/HTTP/LAN/Clash port (no local listeners on the phone) | done (phase 5g) |
| OpenVPN (libbox `openvpn-client`, userspace), NaiveProxy, SSR (core bridge), DNSTT / MasterDNS / Ping tunnel (`build-helpers.sh`); App tunnel edits restart the running tunnel | done |
| Subscription usage card (data and days left) on Configs groups | done |
| Auto-reconnect when the tunnel drops by itself (libbox stop or a dead helper; core `tunnel_dropped` schedule, tun kept open between tries) | done |
| Connection quality history (**Reliability N%** on config rows, Smart Connect / best server weigh it) | done |
| Tools: Clean IP scanner (`CleanIpScreen`) and Find fragment settings (`FragmentFinderScreen`) | done |
| Android TV: leanback launcher entry and banner, D-pad focus ring on every `quietClick` control | done |
| Play bundle (`.aab`) from `build-release.sh` | done (not published to Play yet) |
| Engine updates and stock/extended sing-box choice | Mac only: the APK ships its engines |

## Layout

- `core/V2Core.kt` — JNI bridge (`native/core/src/android.rs`), same `{ok, data | error}` envelope as `V2RPC.swift`.
- `core/Model.kt` — state, navigation and locale lookup (port of `Model.swift` / `LocaleStore.swift`); core calls run on `Dispatchers.IO`.
- `vpn/BoxVpnService.kt` — `VpnService` + libbox `PlatformInterface` (opens the tun, protects sockets, reports the default network). Config comes from the core's `mobile_config` RPC.
- `ui/` — one file per macOS counterpart: `Theme.kt`, `Type.kt` (`Mix`), `Components.kt`, `HomeScreen.kt`, `ConfigsScreen.kt` + `ConfigsSheets.kt` (the Mac sheets), `Sheets.kt` (`SheetCard`, `SheetHeader`, add tiles/rows), `Qr.kt` (CameraX + ZXing scan/draw), `SettingsScreen.kt`, `AboutScreen.kt`, `ToolsScreen.kt`, `NetworkScreen.kt`. Pushed pages (`model.push`) render from `Root.kt`.
