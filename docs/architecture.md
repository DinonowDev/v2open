# Architecture

V2Open is a **local macOS app**: SwiftUI talks to a Rust static library over a tiny C ABI. The library owns the catalog, builds engine JSON, and either launches `sing-box` / Xray itself or hands a config path to a Packet Tunnel extension.

```mermaid
flowchart TB
  subgraph ui [macos-app SwiftUI]
    App[V2OpenApp]
    Model[Model]
    Views[Home / Configs / Speed / Settings]
    RPC[v2RPC]
    TunnelMgr[TunnelManager]
    Cloud[CloudSync]
    Agent[BackgroundScheduler]
    App --> Model
    Views --> Model
    Model --> RPC
    Model --> TunnelMgr
    Model --> Cloud
    Model --> Agent
  end

  subgraph ffi [C ABI]
    Init["v2_init"]
    Call["v2_call"]
    Free["v2_free"]
  end

  subgraph core [native/core v2core]
    CoreObj[Core]
    Parser[parser]
    Builder[builder]
    Routing[routing]
    Sidecar[sidecar / ssr]
    Vault[vault]
    CoreObj --> Parser
    CoreObj --> Builder
    CoreObj --> Routing
    CoreObj --> Sidecar
    CoreObj --> Vault
  end

  subgraph engines [Bundled binaries]
    SB[sing-box]
    XR[xray]
    Extra[masterdns / dnstt-client / pingtunnel]
  end

  subgraph ne [PacketTunnel.appex]
    PTP[PacketTunnelProvider]
    Bridge[PacketBridge]
  end

  RPC --> Init
  RPC --> Call
  Call --> CoreObj
  TunnelMgr --> PTP
  PTP --> SB
  PTP --> XR
  CoreObj --> SB
  CoreObj --> XR
  Sidecar --> Extra
```

---

## Process and bundle IDs

| Build | App bundle | App ID | Tunnel ID | Output |
| --- | --- | --- | --- | --- |
| Release | `V2Open.app` | `local.v2open.desktop` | `local.v2open.desktop.PacketTunnel` | `./build-macos.sh` |
| Dev | `V2Open-Dev.app` | `local.v2open.dev` | `local.v2open.dev.PacketTunnel` | `./dev-macos.sh` |

Minimum system: macOS 13 (`LSMinimumSystemVersion`). Swift/Rust deployment target defaults to 14.0 via `macos-env.sh`, clamped down to the host OS if needed so Launch Services will still `open` the app.

Window size is fixed (`AppFrame`: 418×684) with a hidden title bar. Four tabs: Home, Configs, Speed, Settings. Deeper screens push onto `Model.stack`.

---

## Boot sequence

1. `V2OpenApp.init` installs `DevLog` and, if argv contains `--agent` / `--daemon`, runs `BackgroundScheduler` instead of the UI.
2. `Model.boot()` creates `~/Library/Application Support/V2Open/`, then `v2_init(supportDir, pathToSingBox, rulesDir)`.
3. Rust `Core::open` loads `library.json` (or seeds defaults), runs `migrate_settings`, copies bundled rulesets/geo files if missing.
4. Swift calls `state` and `about`, applies the selected app icon, attaches `MenuBarCenter`, starts `AppUpdater` when `app_update_check` is on, arms on-demand VPN rules, starts the 60s auto-ping loop and a `tick` timer.
5. `UILock` keeps a file lock so a Launch Agent daemon will idle while the UI owns the library.

If the last window closes, the app **stays open** when the menu bar icon is enabled (`menu_bar`, default on), or when geo auto-update, on-demand, persist-tunnel, or subscription auto-update is on.

---

## FFI contract

Defined in `native/core/src/lib.rs` and imported from Swift with `@_silgen_name` in `macos-app/Sources/Core/V2RPC.swift`.

| Symbol | Role |
| --- | --- |
| `v2_init(data_dir, singbox_path, rules_dir) -> i32` | Construct the process-wide `Core`. `0` is success. |
| `v2_call(method, args_json) -> *mut c_char` | JSON in, JSON out: `{"ok":true,"data":…}` or `{"ok":false,"error":"…"}`. Caller **must** `v2_free`. |
| `v2_free(ptr)` | Drops the CString. |

`v2core` is `crate-type = ["rlib", "staticlib"]` and builds for macOS, iOS, Android, Windows and desktop Linux (`compile_error` on any other OS). Swift links `-lv2core` plus C++/iconv.

### Windows and Linux (`desktop/`)

The Tauri 2 app in [`desktop/`](../desktop/README.md) links `v2core` as an rlib and calls the same `v2_init` / `v2_call` / `v2_free` from Rust; its only Tauri command, `rpc(method, args)`, runs each call on a blocking thread and returns the same envelope to a static HTML/JS UI (`desktop/ui`). Its crate (`desktop/src-tauri`) has its own `Cargo.toml` / `Cargo.lock` and is not part of the `native/` workspace. `v2_init` gets `%APPDATA%\V2Open` (Windows) or `$XDG_DATA_HOME/V2Open` (Linux) and `binaries/sing-box(.exe)` from the bundle's resources; the core finds `xray` and the geo files next to it.

OS glue for those two lives in `native/core/src/desktop_os.rs` (compiled only there, plus unit tests of its parsers and command builders on every OS): system proxy (`reg.exe` on `HKCU\…\Internet Settings` + WinINet refresh; GNOME `gsettings` and KDE `kwriteconfig5/6` on `kioslaverc`), saved to and restored from the same `proxy-backup.json` the Mac uses; process checks (`OpenProcess` / `taskkill`, `/proc`); the physical interface (`ip route`, skipping tunnels; Windows IP Helper `GetIpForwardTable2` / `GetIfEntry2`, skipping Wintun and VPN adapters) and whether the internet route is tunnelled (`ip route get`, `GetBestInterface`); elevation (`ShellExecuteEx runas`, `pkexec`); TUN start/stop; the kill-switch block (blackhole routes / a Windows Firewall rule). TUN runs sing-box's own `tun` inbound under an elevated supervisor that watches `core.hold` like the Mac's: a hidden PowerShell script on Windows (one UAC prompt per connect, none when the app is already elevated), the Mac's bash script through `pkexec` on Linux. `platform.rs` delegates to it on those OSes and owns the cross-platform pieces: `platform::cmd` / `quiet` (no console windows for any child process), `exe_name` (`.exe` on Windows), `physical_index` and `bind_socket_iface` (`IP_BOUND_IF` / `SO_BINDTODEVICE` / `IP_UNICAST_IF`), used by pings, the clean-IP scanner, the fragment finder and OpenVPN probes. `elevate.rs` (the macOS root helper) is not built there. OpenVPN runs inside sing-box (`openvpn-client` endpoint, `sidecar::openvpn_in_singbox`) instead of the `openvpn` binary.

For Android, build it as a shared library with `cargo rustc -p v2core --lib --crate-type cdylib --target aarch64-linux-android` (NDK clang as linker). `native/core/src/android.rs` exports `Java_app_v2open_core_V2Core_init` / `_call` for a Kotlin `app.v2open.core.V2Core` object; they are thin wrappers over `v2_init` / `v2_call` / `v2_free`, so Android speaks the same RPC as Swift. `.v2box` packages are zipped in-process by `src/zipper.rs` (deflate plus ZipCrypto for passwords, read through the `zip` crate), because Android has no `zip` / `unzip` commands. Mobile apps connect through `mobile_config` (`app/mobile.rs`): the core builds a `tun` config and the app runs it with libbox (sing-box as a gomobile library) inside the platform VPN service, so no engine binaries or sidecars run on the phone. On Android, `bind_socket_iface` and the OpenVPN probe binding are no-ops: sockets are kept off the tunnel with `VpnService.protect` instead of `IP_BOUND_IF`.

Special-case methods `speed`, `speed_start`, and `speed_progress` run **without** holding the `Core` mutex for the whole probe so the UI can poll progress.

Network-bound methods (`ping`, `update_group`, geo downloads, `tick` auto-updates, `scan_clean_ips`, `find_fragment`) are split into `Core::plan` (locked) → `Job::run` (unlocked) → `Core::finish` (locked) in `app/offlock.rs`; `v2_call` drops the mutex during `Job::run`. `Core::call` runs the same three steps in a row, so RPC tests cover the split path. On the Swift side, slow calls go through `Model.callAsync` (detached task) instead of `Model.call`, which runs on the main thread.

### Core modules

`app.rs` holds `Core`, its state, `dispatch` (the RPC switch), connect/disconnect and config building. Areas live in `app/`: `groups.rs` (Local and OpenVPN groups, subscriptions), `geo.rs` (geo assets), `ping.rs` (latency / benchmark), `speed.rs` (speed test), `logs.rs`, `clash.rs` (Clash API), `backup.rs` (backups, `.v2box`, iCloud catalog), `offlock.rs` (unlocked jobs), `mobile.rs` (Android tun config, `tunnel_dropped` / `tunnel_health`), `quality.rs` (per-server connection history in `quality.json`, used by Smart Connect and `pick_best`), `scanner.rs` (clean CDN IP scanner), `fragment.rs` (TLS fragment finder with a hand-built ClientHello). Child modules see `Core`'s private fields; helpers they share with `app.rs` are `pub(super)`.

Full method list: [rpc.md](rpc.md).

---

## Library format

On disk: `~/Library/Application Support/V2Open/library.json`.

Approximate shape (owned by `Core`):

```json
{
  "settings": { },
  "groups": [ { "id": "", "name": "", "url": "", "profiles": [ ] } ],
  "routes": [ ],
  "backups": [ ]
}
```

- `settings` keys are created in `defaults()` (`app.rs`) and backfilled by `migrate_settings()` (`migrate.rs`) so older files keep running.
- Adding a key: put it in `defaults()`, add a `migrate_settings` branch if an old name exists, expose it in Swift via `model.set("key", value)`, document it in [user-guide.md](user-guide.md), and add locale strings.
- `reset` restores defaults but keeps profiles. `erase` wipes the library.

Runtime (not persisted) lives in `Core.runtime`: connected flag, phase (`idle` / `connecting` / `error`), speeds, engine name, tunnel kind, SSID, etc. Swift reads it from `state.runtime`.

---

## Engines

`builder.rs` turns settings + selected profiles + route rules into a sing-box JSON document. `xray.rs` / `xray_balancers.rs` do the Xray equivalent when the engine is Xray.

| Engine | Binary in bundle | When |
| --- | --- | --- |
| sing-box | `Contents/MacOS/sing-box` | Default. TUN or proxy. |
| Xray | `Contents/MacOS/xray` | Xray outbound / advanced settings. Optional `use_xray_tun`. |

`prepare` writes `config.json` next to the library and returns the path, SOCKS port, MTU, DNS, and whether the Packet Tunnel should launch the core (`launch_core`). Swift then either:

- Starts `NETunnelProviderManager` (release / signed builds that contain `PacketTunnel.appex`), or
- Calls `connect`, which spawns the engine as a child of the app (dev unsigned path).

`mark_connected` updates runtime after the system VPN actually comes up.

---

## Packet Tunnel

`macos-app/PacketTunnel/PacketTunnelProvider.swift` is a Network Extension (`com.apple.networkextension.packet-tunnel`).

- Reads provider configuration (config path, engine, SOCKS port, MTU, DNS, include-local).
- Optionally launches `sing-box` or `xray` as a child `Process`.
- Applies `NEPacketTunnelNetworkSettings`.
- `PacketBridge` copies packets between the tunnel and the local SOCKS port when needed.
- App messages: `status` and `reload` (used by persist-tunnel so a reconnect does not tear the session down).

Entitlements: `macos-app/V2Open.entitlements` and `PacketTunnel/PacketTunnel.entitlements` (`packet-tunnel-provider`, app group `group.local.v2open`). Unsigned ad-hoc codesign is the fallback in `macos-env.sh`. How to sign for a real system VPN: [signing.md](signing.md). Engine files: [binaries.md](binaries.md).

---

## Sidecars

`local_auth.rs` holds the random secret (`local.secret`, 0600) for every listener the tunnel opens on loopback: the Clash API secret, SOCKS user/password on the xray front and helper inbounds, and RFC 1929 auth in the core's own SOCKS servers (SSR, race). `lib.rs` wraps `v2_init` and `v2_call` in `catch_unwind`. `app/recover.rs` undoes a crashed session's system proxy and kill-switch block on macOS, Windows and Linux (`recover`, run by the app at launch). Root scripts quote every value with `platform::sh_quote`.

Protocols that are not native outbounds are adapted in `sidecar.rs` (and `ssr.rs` for ShadowsocksR):

| Protocol | Helper binary | Result |
| --- | --- | --- |
| `shadowsocksr` | in-process SSR (`ssr.rs`) | Local SOCKS the engine can use |
| `masterdns` | `masterdns` | Local SOCKS |
| `dnstt` | `dnstt-client` | Local SOCKS |
| `ping` | `pingtunnel` (may ask for admin via osascript) | Local SOCKS |
| `naive` | `sing-box-naive` (stock sing-box build) | Local SOCKS; server IP bypassed in TUN mode |
| `openvpn` | `openvpn` as root (osascript prompt) + a `sing-box` bridge | Local SOCKS whose outbound binds to the OpenVPN `utun` |

OpenVPN details (`openvpn.rs`, `sidecar.rs`): the stored `.ovpn` is rebuilt from an allowlist of client directives with `route-nopull`, `script-security 1` and remotes resolved to IPs up front. The root script pins those IPs to the physical gateway with host routes (so the client's own packets never enter V2Open's tunnel), adds an interface-scoped default route (`-ifscope utunN`) that only sockets bound to the utun use, and tears everything down when `openvpn.hold` is removed or the app process exits — no second password prompt on disconnect. The bridge's DNS uses the server's pushed `dhcp-option DNS` over the utun.

`adapt_all` runs before `build_config`. On disconnect, sidecar children are killed.

---

## Connection modes

| `settings.mode` | Meaning |
| --- | --- |
| `tun` | System VPN (or core TUN if the extension is missing) |
| `proxy` | Local SOCKS (`socks_port`, default 10808) and HTTP (`http_port`, default 10807). Optional `apply_system_proxy`. |

Related flags: `kill_switch`, `include_local`, `include_all_networks`, `include_apns`, `include_cellular_services`, `enforce_routes`, `net_combiner`, `per_app_mode` (`off` / `include` / `exclude`). On Android `mobile_config` turns `per_app_packages` into the tun inbound's `include_package` / `exclude_package` instead of `process_name` rules; the app's `vpn/Tunnel.kt` builds the config for the app, the Quick Settings tile, boot and always-on, and `BoxVpnService` reports `mark_connected` / `disconnect` to the core. Background group / geo updates are a JobScheduler job (`vpn/AutoUpdate.kt`) that calls `tick`; `platform::status` returns an empty status on Android. When the app passes `xray_bin` (its `libxray.so`), `mobile_config` runs the same `front_xray` as the Mac and adds the xray server addresses to the tun's `route_exclude_address`, because a child process's sockets cannot be `protect`ed by the VPN service.

---

## Background work

`BackgroundScheduler` writes `~/Library/LaunchAgents/app.v2open.scheduler.plist` when any of these is on: geo auto-update, on-demand, persist-tunnel / reconnect-after-wake, subscription auto-update.

The agent launches the same executable with `--daemon` and calls `tick` every few seconds **only if** `UILock` is not held by the GUI.

`tick` refreshes traffic counters, runs due geo/subscription updates, and Smart Connect probes.

Sleep / wake: `NSWorkspace.willSleepNotification` may disconnect (`stop_on_sleep`, default on) and flush iCloud; `didWakeNotification` may reconnect (`reconnect_after_wake`).

---

## iCloud

`Cloud.swift` uses CloudKit container `iCloud.local.v2open.desktop` and also a copy under iCloud Drive when available (`platform.rs` `icloud_library`). Sync is opt-in (`settings.icloud`). Data is under the user’s Apple ID, not a V2Open server.

---

## Localization and theme

- `LocaleStore` loads `Contents/Resources/Locales/<code>.json`. Fallbacks: `Localization.swift` `enText` / `faText`.
- Default `settings.language` is `fa`. RTL for `fa` and `ar`.
- Theme: `dark` / `light` / `system` via `C.apply` in `Theme.swift`. `glassy` is an extra chrome flag.

Details: [localization.md](localization.md).

---

## Logging

| Log | Path | When |
| --- | --- | --- |
| Core | `~/Library/Application Support/V2Open/core.log` | Engine + `v2core` |
| Dev UI | `dev-logs/runtime.log` in the repo | `V2Open-Dev.app` or `V2OPEN_DEV_LOG=1` |
| Access / DNS / error | next to the library | When `logging_enabled` and loglevel ≠ `none` |

`DevLog` is a no-op in the release bundle identifier.

---

## Changing the architecture

If you add a process, a new FFI symbol, or a second store besides `library.json`, update this file, [rpc.md](rpc.md) if methods move, and [user-guide.md](user-guide.md) if the user sees a new mode. That is required by [CONTRIBUTING.md](../CONTRIBUTING.md).
