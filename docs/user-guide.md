# User guide

V2Open is a local catalog + engine runner. It does not provide VPN servers.

Default language is English (`settings.language = en`). Switch under **Settings → Language**.

V2Open runs on **macOS** (13+) and **Android** (8.0+). Both apps use the same core, settings keys and library format, so this guide covers both; Android differences are marked **Android**.

## Install

- **macOS** — download `V2Open-*-macos-arm64.zip` (Apple Silicon) or `…-x86_64.zip` (Intel) from [GitHub Releases](https://github.com/DinonowDev/v2open/releases/latest), unzip and move **V2Open.app** to Applications.
- **Android** — download the APK from the same release: `V2Open-*-android-arm64-v8a.apk` for most phones, `…-armeabi-v7a.apk` for older 32-bit phones, `…-universal.apk` if unsure (`…-x86_64.apk` for emulators). Open it, allow **Install unknown apps** for the browser or file manager, then open V2Open and allow the VPN request on the first connect. The same APK runs on **Android TV** (it shows in the TV launcher, and every control can be reached with the remote's D-pad). Updates install over the old app because every release is signed with the same key; the app checks for them at launch and every 6 hours (`app_update_check`), notifies you, and downloads and installs the APK that matches the phone from the update banner.
- **Windows and Linux** — the Tauri app in [desktop/](../desktop/README.md): `V2Open-<version>-windows-<x64|arm64>-setup.exe` (or `.msi`), `V2Open-<version>-linux-<x64|arm64>.AppImage` (or `.deb`) from GitHub Releases. AppImage managers (AppManager, Gear Lever, …) and AppImageUpdate recognise the AppImage and update it from the release's `.AppImage.zsync`, downloading only what changed. The same design as the Mac app, with the same tabs (Home, Configs, Speed, Settings) and pages, including Tools under Settings → Data → More and the appearance options (glassy cards, connect button size, app icon, classic slider, fixed connect button). Proxy mode sets the Windows system proxy (registry), GNOME's (`gsettings`) or KDE's (`kioslaverc`). VPN (TUN) mode asks for administrator rights once per connect on Windows (UAC) and polkit (`pkexec`) on Linux; disconnecting needs no prompt. The kill switch blocks the internet with a Windows Firewall rule or blackhole routes and keeps the LAN; arming and clearing it each ask once. Ping tunnel needs V2Open started as administrator on Windows; on Linux it runs unprivileged (`ping_group_range`, the default on current distributions) or as root. `start_minimized` (desktop only, default off) starts in the tray; closing the window keeps V2Open in the tray; start at login is the OS login item. Routing changes on Windows reconnect. NaiveProxy is not available on desktop. Status and limits: [desktop/README.md](../desktop/README.md).
- **Test builds** — every push to `production` uploads `V2Open-macos-arm64`, `V2Open-macos-x86_64` and `V2Open-android` artifacts on [Actions](https://github.com/DinonowDev/v2open/actions) (14 days, GitHub login needed).

---

## Tabs

| Tab | Screen id | Role |
| --- | --- | --- |
| Home | `home` | Connect / disconnect, timer, Smart Connect, selected profile, live speeds |
| Configs | `configs` | Groups and profiles: import, ping, sort, share, edit |
| Speed | `speedtest` | In-app latency / throughput test |
| Settings | `settings` | Appearance, connection, routing, DNS, backup, about |

Subpages are pushed on `Model.stack` (back button pops). A fixed connect button can be pinned (`fab_fixed`, optionally `fab_home_only`); on macOS and Android it sits in the tab bar's row, at its trailing end, so it never covers page content. On Home the docked button is hidden and Home keeps its own big connect button.

---

## Home

- Connect uses the selected profile (`selected_id`). With **Auto connect to best** it calls `pick_best` first. With **Smart Connect** it can rotate using `smart_strategy` (`winner` or `urltest`).
- `legacy_slider` restores slide-to-connect instead of the power button.
- Android: while the button says **Connecting**, tap it (or the slider, the tile or the widget) to cancel. An attempt that takes too long stops by itself with **Connecting took too long and was stopped**: 60 s to build the config (including **Auto connect to best**), then 45 s for the tunnel to start. On macOS the button is disabled while connecting.
- macOS: run one copy of V2Open at a time. Copies share their data folder, so connecting in a second copy (for example a dev build next to the installed app) replaces the first copy's tunnel, and the first copy shows **another V2Open copy took over the tunnel**. Quitting the second copy does not stop the first one's tunnel.
- Picking another config (Configs page) while connected switches the tunnel to it on macOS and Android; with Smart Connect the tunnel keeps its own pick.
- macOS TUN mode asks for your Mac password **once per run**: the first root action (starting the tunnel, the kill switch, a ping tunnel or OpenVPN) starts a small root helper, and later connects, switches, disconnects and kill-switch changes reuse it without asking. It stops when you quit V2Open, so the next run asks once again. (The Packet Tunnel extension, where available, asks for no password at all.)
- Android: the VPN notification shows **Connecting · {name}** while the tunnel starts or switches and **Connected to {name}** once it is up.
- Stats: memory, upload/download rate and totals from `tick`.
- Stop on sleep is on by default. Persist-tunnel and reconnect-after-wake are off by default.
- The menu bar icon is on by default. It connects, disconnects, and switches servers. **Quit V2Open** is in that menu. With the icon on, closing the window does not quit.
- A newer GitHub Release shows on Home and under **Settings → About**. **Download and Install** replaces this copy of the app (or copies it to Applications) and restarts. The zip must match this Mac (`macos-arm64` or `macos-x86_64`). The download is checked against the GitHub `sha256` digest when the release asset has one.

---

## Configs

Import menu:

| Action | RPC |
| --- | --- |
| Clipboard / paste | `import` with text |
| Subscription URL | `subscribe` |
| Manual editor | `save_profile` after editing `draft` |
| QR (camera or photo) | decoded text → `import` |
| File (JSON, links, Clash YAML, `.ovpn`, `.npvt`, `.npvs`, `.v2box`) | `import` / `import_package` / `import_backup` |
| OpenVPN (`.ovpn`, several at once) | files next to the config are inlined by `OvpnFile`, then `import` |

Groups can have a URL (`set_group_url`, `update_group`), a display name (`rename_group`; a name you set is kept when the subscription refreshes, instead of the panel's title), and a refresh keeps the selected config and each config's ping results; pin (`pin_group`), lock (`lock_group` / `unlock_group`), export (`export_group`, `share_locked`).

**Share** (on each group row) opens a menu: **Copy subscription link** (groups with a URL), **Copy all links** (the configs from the last update), **Export group** (links as a `.txt`), and **Export original file** for every file imported into that group, saved byte-for-byte so another app can import it (`group_share`, `save_group_file`). Locked groups must be unlocked first.

Group headers show a badge for each kind of config inside (**V2Ray**, **OpenVPN**, **WireGuard**, **NPV**, **SSH**, **DNSTT**); anything read from an `.npvt`/`.npvs` file counts as NPV. A profile imported from a file also has **Export original file: <name>** in its ⋯ menu, which saves the file it came from unchanged (`save_profile_file`).

**Subscription usage.** When a panel sends the `subscription-userinfo` header (most Marzban, Hiddify, 3x-ui, … panels do), the group shows a card under its header with two rings: data left (percent of the plan, GB left, and used / total) and days left (with the expiry date; Persian uses the Persian calendar). It updates every time the group is added or refreshed (core: `usage` on each group in `state`). Unlimited plans show **∞ / Unlimited**, plans without an end date show **No expiry**, and the card turns orange when less than 25% data or 7 days are left and red under 10% / 3 days, when data is used up, or after expiry. Groups whose panel sends no such header show no card. Android shows the same card on the Configs page.

**Window size (macOS).** Drag the window edge to make it wider (up to 1280 pt); it never gets narrower than the default width (418 pt). The height is fixed. Pages stretch to the new width.

Ping: per profile or **Ping all**. Optional throughput test (`throughput_test`) hits the configured hosts. Every config is pinged as soon as the app opens and again each time you come back to it (unless the last round was under 30 seconds ago), then quietly every 60 seconds (on Android only while the app is on screen). One `ping` call probes all configs in parallel.

Sort: `sort_by` = `default` / `name` / ping / newest / download / upload. **Ping all** or a group ping switches it to `ping` (fastest first; failed and untested servers last). The menu-bar server list uses the same order.

### Protocols (manual editor)

`ProtocolChipPicker` ids:

`vless`, `vmess`, `trojan`, `shadowsocks`, `shadowsocksr`, `hysteria2`, `hysteria`, `tuic`, `anytls`, `naive`, `warp`, `chain`, `wireguard`, `ssh`, `socks`, `http`, `dnstt`, `masterdns`, `ping`

Share-link schemes parsed in `parser.rs`: `vmess`, `vless`, `trojan`, `ss`, `hysteria2`/`hy2`, `hysteria`, `tuic`, `anytls`, `naive+https`/`naive+quic`/`naive`, `wireguard`/`wg`, `warp` (Hiddify style, `&&detour=` for WARP-on-WARP), `vpn` (AmneziaVPN export), `ssh`, `socks`/`socks5`, `http`/`https`, `dnstt`, `masterdns`, `ping`, `ssr`, `dnst`, `chain`, `v2box`/`v2open` (subscription URL). Plain WireGuard / AmneziaWG `.conf` text (`[Interface]` / `[Peer]`) is also accepted, as are sing-box JSON `outbounds` / `endpoints`. NPV Tunnel files (`.npvt` text, `.npvs` bundles, including passphrase-locked Gen-2 files) are decrypted locally and imported as ordinary profiles.

Transport chips for proxy protocols include `tcp`, `ws`, `grpc`, `h2`, `httpupgrade`, `xhttp`, `quic`. TLS: `none`, `tls`, `reality`.

Clash YAML proxies are accepted through `parse_clash_yaml` (including `tuic`, `anytls`, `wireguard` with `amnezia-wg-option`, `ech-opts`, and the `shadow-tls` / `obfs` / `v2ray-plugin` SS plugins).

**Chain editor** (`protocol: chain`): each hop can be VLESS, VMess, Trojan, SS (with ShadowTLS plugin fields), TUIC, AnyTLS, Naive, Hy1/Hy2, WireGuard, WARP, SOCKS, HTTP, or SSH. WARP hops must already be registered (Settings → WARP, or lazy registration on connect). ECH config can be set per hop in the security section.

Protocol notes:

- **TUIC / AnyTLS** — sing-box outbounds; TLS is always on.
- **ShadowTLS** — set on a Shadowsocks profile (Plugin → ShadowTLS, or `ss://…?plugin=shadow-tls;host=…;password=…;version=3`). The builder emits a `shadowtls` outbound and detours the SS outbound through it.
- **NaiveProxy** — the extended sing-box has no naive outbound, so each naive profile runs in a stock sing-box sidecar (`Contents/MacOS/sing-box-naive`) that exposes a local SOCKS port.
- **ECH** — toggle under Security (TLS, Hysteria, TUIC, AnyTLS, Naive). Leave the config empty to fetch it over DNS, or paste a base64 / PEM `ECHConfigList`. Links carry it as `ech=` (`1`, the config, or `name+https://dns/dns-query`). Xray gets `echConfigList`.
- **AmneziaWG** — `awg_jc` … `awg_i5` on a WireGuard profile. Any non-empty value runs the profile on sing-box (`amnezia` block); plain WireGuard keeps going through Xray, which also honours `reserved`.
- **WARP** — see below.
- **OpenVPN** — import a `.ovpn` (TUN configs only; TAP is refused). Files it references (`ca`, `cert`, `key`, `tls-auth`, `tls-crypt`, `auth-user-pass`) are read from the same folder and inlined; inline `<auth-user-pass>` moves into the profile's User / Password, which is all the editor shows. Connecting asks for the Mac password once to start the bundled client as root; disconnecting or quitting stops it without another prompt. V2Open ignores the server's routes and DNS push for the system and sends traffic through the tunnel per your routing rules. Smart Connect skips OpenVPN profiles when anything else is in the group, and the throughput test only pings them. Ping for UDP OpenVPN sends the client's first handshake packet (no login) to each `remote` outside any other VPN, and falls back to ICMP; `tls-crypt-v2` configs use ICMP only. Share link: `openvpn://<base64url config>?user=…&pass=…#name`. OpenVPN profiles are kept in their own **OpenVPN** group (tag **OVPN**), not Local. **Export .ovpn file** (profile menu or Share) saves a standalone config with the login inline, for use in other OpenVPN clients.
- **Psiphon** is not available: no Psiphon core is bundled and sing-box has no Psiphon outbound.

If you add a protocol, update this section, URL schemes below, `Info.plist`, `parse_link`, the editor picker, tests, locales, and `CHANGELOG.md`.

---

## Settings

### General

| Setting key | Default | Meaning |
| --- | --- | --- |
| `language` | `en` | UI locale code |
| `mode` | `tun` | `tun` = VPN, `proxy` = local SOCKS/HTTP |
| `loglevel` | `none` | `none` / `error` / `warning` / `info` / `debug` |
| `theme` | `dark` | `dark` / `light` / `system` |
| `glassy` | `false` | Extra translucency |
| `connect_button_size` | `medium` | `small` / `medium` / `large` |
| `app_icon` | `default` | Alternate icons from `Resources/AppIcons`; Dock uses `AppIcon.icns`. Android: the launcher icon, applied when you leave the app |
| `legacy_slider` | `false` | Slide-to-connect (Android too: Settings → Appearance) |
| `fab_fixed` | `false` | Fixed connect button in the tab bar's row (hidden on Home, which keeps its big button) |
| `allow_automation` | `false` | Android: let other apps connect / disconnect (see **Automation apps**) |
| `fab_home_only` | `false` | FAB only on Home; also hides the Configs connect dock (Android too) |
| `menu_bar` | `true` | Menu bar icon: connect, disconnect, switch servers. Closing the window leaves the app running. |
| `hide_dock_icon` | `false` | Dock icon hidden. Only applies while `menu_bar` is on. |
| `app_update_check` | `true` | Check GitHub Releases for a newer app right after launch and open the update prompt (see **Updates** below). Dev builds skip this. It also runs every 6 hours (on Android as a background job while the app is closed) and notifies once per new version. |
| `notify_disconnect` | `true` | Notification when the tunnel drops without a manual disconnect (Android: another VPN took over or it was turned off in system settings). |
| `notify_errors` | `true` | Notification on connect failure or tunnel error phase. |
| `notify_subscription` | `true` | Warn when a subscription group is expiring (≤3 days), expired, or ≥90% quota used. |
| `allow_insecure` | `false` | TLS skip verify |
| `prefer_ipv6` | `false` | Address family preference |
| `stop_on_sleep` | `true` | Disconnect on sleep |
| `persist_tunnel` | `false` | Reload Packet Tunnel instead of full stop |
| `reconnect_after_wake` | `false` | Connect after wake |
| `fake_dns` | `false` | Fake DNS: answers DNS inside the tunnel with fake IPs so sites resolve through the proxy (Mac and Android: Advanced) |
| `kill_switch` | `false` | Mac: block traffic if the tunnel drops (`strict_route`). Android uses the system's Always-on VPN + Block connections without VPN instead; Advanced → Kill switch opens that screen |
| `auto_reconnect` | `true` | Mac and Android (**Settings → Reconnect if the tunnel drops**): when sing-box stops by itself (not Disconnect, sleep or On Demand), reconnect at once and then after 5, 10, 20, 40 and 60 s; after 5 failed tries it shows **the tunnel stopped unexpectedly** with sing-box's last word from `core.log` (the TUN supervisor now writes `v2open: sing-box exited by itself (status N)`, 128+N meaning signal N). Meanwhile Home shows the try and the menu bar **Reconnecting…** with **Disconnect** to stop. No password prompt (the root helper is still running). With the kill switch on, its own reconnect-or-block applies instead. On Android the same schedule runs when libbox stops by itself or a helper (xray, DNSTT, MasterDNS, ping tunnel) dies; the tun stays open between tries so apps never go out in the clear, and the notification says **Reconnecting…**. |
| `mux_enabled` | `false` | Mux |
| `mux_concurrency` | `8` | Mux streams |
| `send_hwid` | `false` | Send `X-HWID` when refreshing subscription URLs (Hiddify / Marzban panels) |
| `hwid` | generated | Device id shown under **Settings**; copied for panel registration |

### Configs behavior

| Key | Default | Meaning |
| --- | --- | --- |
| `sub_auto_update` | `false` | Refresh subscription groups (on Android also in the background, checked hourly) |
| `sub_auto_interval_hours` | `24` | 6 / 12 / 24 / 48 / 72 |
| `throughput_test` | `false` | Extra ping metric |
| `auto_connect_best` | `false` | `pick_best` on connect (Android: also from the tile, widget and boot) |
| `smart_connect` | `false` | Observatory-style switching |
| `smart_strategy` | `winner` | `winner` / `urltest` |
| `smart_use_history` | `true` | **Use connection history**: Smart Connect and **Auto connect to best server** rank configs by ping weighed with each server's recent reliability, so a fast server that keeps failing loses to a slightly slower one that works. Config rows show **Reliability N%** once a server has 3 samples (pings, connects and drops; kept in `quality.json`) |
| `smart_interval` | `1m` | Probe cadence |
| `smart_tolerance` | `50` | Switch hysteresis |
| `probe_url` | gstatic generate_204 | Health URL |

### Network subpages

From Settings:

- **Routing** — presets `global` / `iran` / `russia` / `white` / `black` (`preset` RPC), visual rule editor (Clash-style matchers, templates, Clash `rules:` import), **named rule sets** (create / duplicate / rename / delete, switch active set; drag reorder in edit mode), geo assets. `routing_enabled`, `final` (`proxy`/`direct`), `bypass_lan`, `block_udp_443`, `apple_direct`, `domain_strategy`, `route_only`, `active_route_set_id`.
- **About → Engine updates** — download stock **sing-box** to `~/Library/Application Support/V2Open/engines/sing-box-upstream` and Xray to `engines/xray`. Setting `singbox_engine`: `bundled` (default extended in the app) or `upstream` (downloaded stock). Reconnect after switching or updating.
- **DNS** — `remote_dns`, `domestic_dns`, `query_strategy`, `dns_cache`, `dns_split` (`none` / `ir` / `cn` / …), FakeDNS, hosts file, DNS item catalog (`save_dns_item`, `set_active_dns`).
- **Inbounds / network** — SOCKS/HTTP ports, LAN sharing, Clash API port (`clash_port`, default 9097), MTU, include local/all/APNs/cellular, kill switch, fragment, sniffing.
  If another app (often another VPN client such as v2rayN) already listens on one of these ports, V2Open uses the next free port for that connection and Home shows which one, for example **Port 10808 is in use by xray.exe. V2Open is using 10809 for this connection.** The system proxy follows by itself; an app where you typed the port by hand needs the new one, or close the other client and reconnect to get your own port back. A sing-box left behind by V2Open itself is stopped automatically. Android has no local SOCKS / HTTP ports, so this does not apply there.
- **MTU optimizer** — **Run MTU test** finds the largest packet your path carries and sets the tunnel MTU (576–1500); **Optimize MTU on connect** runs it after each connect. If the test endpoint does not answer, the MTU is left as it was. The **Min upload / Max download MTU** fields above it belong to MasterDNS and do not limit this test. On Android the same page is Settings → Network → Network, without the SOCKS/HTTP/LAN ports (the phone tunnel has no local listeners).
- **Speed test settings** — `speed_mode` `http` / `tcp` / `icmp`, `speed_endpoint`, `speed_timeout`, `speed_concurrency`.
- **On demand** — `on_demand` plus rule text (`on_demand_text`) applied to the system VPN. Rules are checked top to bottom and the first one matching the network (Wi-Fi with optional names, Ethernet, cellular, any) connects, disconnects or ignores; with no rules it connects on every network.
  - **Android** — Settings → Network → On Demand (also in Tools). While it is on, a silent notification keeps a network watcher running so it works with the app closed. It acts when the network changes, so a manual connect or disconnect stays until the next change. Rules with Wi-Fi names need location set to **Allow all the time**, and Android may block a background VPN start unless V2Open's battery use is **Unrestricted**; the page offers both, and a blocked start shows a notification that connects on tap. Arrows reorder rules.
  - **Windows and Linux** — Settings → On Demand (also in Tools). The rules run while V2Open is open, also when it is only in the tray, and act when the network changes (Wi-Fi ↔ Ethernet, or another Wi-Fi name). The Wi-Fi name comes from `netsh wlan show interfaces` on Windows and NetworkManager (`nmcli`, else `iwgetid`) on Linux; without either, Wi-Fi rules with names do not match. There is no cellular network on desktop.
- **Clash API** — `clash_status`, `clash_select`, `clash_delay`, `clash_close`.
- **Per-app (App tunnel)** — `per_app_mode` `off` / `include` / `exclude`. The UI lists apps installed on the Mac; the saved value is still process names in `per_app_text`, and the app bundle of each one is saved in `per_app_paths`. A rule matches the app's executable, **any process inside its bundle** (Chrome, Edge, Brave and Electron apps connect from `<Name> Helper` processes) and known helpers outside it (Safari → `com.apple.WebKit.Networking`, which other WebKit apps such as Mail share).
  - **Where it works:** TUN mode (admin prompt), with sing-box or Xray as the engine (sing-box sits in front of Xray and applies these rules). In system-proxy mode only apps that use the system proxy reach V2Open at all, so an "include" list cannot capture other apps, and macOS can hide other apps' sockets from the core, in which case nothing matches; use TUN for per-app rules. The macOS VPN extension (Packet Tunnel) sees every connection as its own, so while the list is in use V2Open connects with its own tunnel/proxy (the **Mode** setting) instead.
  - DNS lookups on macOS go through the system resolver (`mDNSResponder`), so they cannot be tied to an app; per-app DNS rules only catch apps that resolve on their own. Chrome, Edge and Brave do resolve on their own, so an **excluded browser with sites set to VPN** hands its DNS to V2Open: those sites are resolved through the VPN (a filtering DNS such as Shecan would otherwise answer a blocked site with its own server's address, and the site would not open), while Direct sites and the rest of the browser keep using the Mac's own DNS servers (read when you connect). If a site still fails right after you add it, the browser may hold an old answer: clear it at `chrome://net-internals/#dns` (Clear host cache) or wait a minute.
  - **Site rules for browsers** — Safari, Chrome, Firefox, Edge, Brave, Arc, Opera, Vivaldi and other browsers in the list get a globe button. Open it to add domains (or paste a link; only its host is kept), each set to **VPN** or **Direct** and matched as *domain + subdomains*, *exact domain* or *contains*. Site rules override the browser's own include/exclude, so you can exclude a browser but send one site through the VPN, or include it but keep your bank direct. HTTPS hides page paths, so rules work per domain, not per URL. A site also covers **the rest of its service**: V2Open looks the site up in `geosite.dat` and adds the other domains of that service (chatgpt.com also brings openai.com, oaistatic.com, oaiusercontent.com …; x.com brings twimg.com, t.co, twitter.com …) with the same choice, so pages that load their images, API or login from other domains work too. Only the service's own group is used, never a broad list (`category-*`, `geolocation-*`, `private`); your own entries win, and a service you set both to VPN and Direct adds nothing. These extra domains are not saved in your list; they are added each time you connect or edit. Saved in `per_app_domains` as `{"<process name>": [{"value", "match": "suffix"|"domain"|"keyword", "action": "proxy"|"direct"}]}`; included in backups and exports with the other settings. They apply only while the mode is include or exclude and the browser is in the list.
  - **Changes apply while connected** — edits to the App tunnel page (apps, site rules, mode) reach the running tunnel a moment after you stop editing, with a "Core reloaded" message: no reconnect and no admin prompt. If the tunnel was started by an older build or through the Packet Tunnel extension, the app reconnects once instead.
  - **Android** — the list is package names in `per_app_packages` (Settings → Network → App tunnel), applied by Android's VPN itself, so an excluded app skips the VPN including its DNS. Browsers get the same **Sites** button (Android 10+), saved in `per_app_domains` under the package name (`com.android.chrome`); an excluded browser with VPN sites is kept in the VPN and the rest of it is sent direct by a `package_name` rule.
- **Start on boot** (Android) — `start_on_boot`, default off: connect after the phone starts if VPN permission was given. Android's own **Always-on VPN** (Settings → Network → Always-on VPN opens it) also starts V2Open's tunnel.
- **Launcher shortcuts** (Android) — long-press the V2Open icon: **Connect** / **Disconnect** (its label follows the tunnel; it connects without opening the app once VPN permission was given, else the app opens and asks), **Speed test** and **Configs**. Drag one to the home screen to pin it.
- **Automation apps** (Android) — `allow_automation`, default off (Settings → Network → **Allow automation apps**). When on, Tasker, MacroDroid, Automate or any app can start the activity `app.v2open/.Automation` with one of these actions:

  | Action | Does |
  | --- | --- |
  | `app.v2open.action.CONNECT` | Connects (nothing if already on) |
  | `app.v2open.action.DISCONNECT` | Disconnects (nothing if already off) |
  | `app.v2open.action.TOGGLE` | Connects when off, disconnects when on |

  Optional boolean extra `smart`: `true` = Smart Connect, `false` = the selected config; without it the Smart Connect setting decides. VPN permission must have been given in the app once. With the setting off, V2Open shows a hint and does nothing. From a computer: `adb shell am start -n app.v2open/.Automation -a app.v2open.action.TOGGLE`.
- **Apply system proxy** — `apply_system_proxy` (default true) when in proxy mode.

### WARP

Settings → **WARP** (also in the Add sheet). `warp_create` generates an X25519 key in the core, registers it with the Cloudflare client API, optionally applies a WARP+ license, and saves a `warp` profile. WARP-on-WARP registers a second account and nests the inner tunnel inside the outer one; the outer one carries AmneziaWG handshake noise (`jc`/`jmin`/`jmax`, default 4/40/70). Profiles imported without keys register on first connect.

| Key | Default | Meaning |
| --- | --- | --- |
| `warp_chain` | `false` | Send traffic through the selected config, then out through WARP |
| `warp_chain_id` | `""` | Profile id of the WARP config used for the chain |

### Advanced

**Xray → UDP noise**: `xray_noise_enabled` (default `false`) and `xray_noises` (`[{type: rand|str|hex|base64, packet, delay, apply_to: ip|ipv4|ipv6}]`). Noise and TLS fragment for Xray-run profiles go through a `freedom` outbound tagged `dialer` that the proxy reaches with `sockopt.dialerProxy`. Noise is only attached to UDP-based profiles (WireGuard, Hysteria2, QUIC/KCP); fragment only to TCP TLS/REALITY.

Xray policy / balancers (`xray_advanced`, `save_xray_balancer`), xhttp optimization, memory limit (`memory_limit_mb`, default 30), geo source repos, logging toggle (`logging_enabled`).

### Data

- **Backup** — local snapshots (`backup` / `restore` / `export_backup` / `import_backup`), locked `.v2box` (`seal` / `unseal` / `share_locked`), optional iCloud (`icloud`).
- **Reset** — `reset` (settings → defaults, keep profiles).
- **Erase** — `erase` (wipe library).
- **Logs / Diagnostics / About** — core logs, interface dump; About has a header with version/build (click to copy), signing status and **Check for updates**, then engine versions and updates, developer links, URL schemes and legal. On Android, **Logs** also has an **Xray** tab with the log of the xray that carries the tunnel (Clear is off there, since xray keeps the file open).
- **Remote groups** — when the panel sends `profile-web-page-url` / `support-url`, **User page** and **Support** open those URLs from the group card.

Routing preset files live in `assets/routing/*.json` and are compiled into `routing.rs` via `include_str!`.

**Not Clash Verge parity:** V2Open does not load external Clash rule-set URLs as separate profiles or mirror Clash Verge’s full profile editor. Rule sets are local named snapshots stored in `library.json` (`route_sets`).

---

## URL schemes and files

Registered in `macos-app/Info.plist`:

```
v2open, v2box, hiddify, sub, clash, clashx, vless, vmess, trojan, ss, ssr, hy2, hysteria, hysteria2,
tuic, anytls, naive+https, naive+quic, warp, vpn,
wireguard, ssh, socks, ping, dnstt, masterdns, chain
```

`hiddify://import/<url-or-link>#name` and `sub://…` open the same import path as clipboard subscribe. Legacy `hiddify://install-sub?url=…` is supported.

`clash://install-config?url=https://…` and `clashx://install-config?url=…` subscribe to the encoded HTTPS URL (optional `#` fragment as group name).

Locked catalogs and iCloud packages include `route_sets.json` plus the active `routes.json` snapshot. Local **Backup** snapshots store full `route_sets` in the payload.

`v2open://…?text=` can carry a payload. A payload or file that is a whole library (a backup's JSON) replaces every config and setting, so both apps ask **Replace the current library with this backup?** before importing it; plain links and subscriptions import without asking. A link opened from a browser or another app (`vless://…`, `sub://…`, `v2open://import?text=…`) asks **Add configs from a link?** first and shows the link; files you open and Share import directly. Restoring a backup or pack keeps this device's LAN sharing, Allow insecure, Allow automation apps and HWID settings. A subscription over plain `http://` imports with a warning: anyone on the network path can change it, so prefer `https://`. File types: JSON, YAML, `.ovpn` (imported UTI `net.openvpn.ovpn`, rank Alternate), `.npvt`, `.npvs`, `.v2box` (locked catalog, UTI `local.v2open.v2box`). Locked files start with magic `V2OPEN1`. NPV files use `NPVT1` / `NPVS`.

Camera, photo library, and (for diagnostics BSSID) location usage strings are in Info.plist.

---

## Speed test

Home tab **Speed** runs `speed` / `speed_start` / `speed_progress`. HTTP mode measures the configured endpoint through the core; TCP/ICMP modes probe the remote host directly. Concurrent streams and timeout are in Speed test settings.

Ping is the fastest of four requests after a warm-up request that opens the connection (not counted); jitter is the average difference between consecutive requests. Download tries the next test file or proxy when one stalls (6 s without data) and gives up after 30 s in all, so it never sits on 0.

Config pings always measure the server itself, outside V2Open's own tunnel (macOS: bound to the physical interface; Android: `VpnService.protect`). A config whose server can't be reached shows a timeout, not a few ms.

On Android the Speed tab looks and works the same; while connected it measures through the VPN itself.

On Android, share links (`vless://`, `hiddify://`, `sub://`, … the same schemes as the Mac) and config files open straight into V2Open from the browser, a file manager or a chat app, or can be sent to it from the share sheet. A config's menu (long press or **⋯**) has the Mac's share items: copy link, Xray / sing-box JSON, QR, **Share QR image**, **Copy Clash YAML**, **Export .ovpn file** (OpenVPN) and **Export original file**; the group share sheet lists the original files too.

The Android app runs on Android 8 or later, on 64-bit and 32-bit ARM phones. Each GitHub release has an APK per phone type: **arm64-v8a** for most phones, **armeabi-v7a** for older 32-bit phones, and **universal** (larger, works on all) if you are not sure. The in-app update banner downloads the right one by itself. While it is connected, Android still sees Wi-Fi or mobile data under the VPN, so Data Saver and apps that download only on Wi-Fi behave as without the VPN.

On Android, **Settings → About** matches the Mac: sing-box and Xray versions, **Check for updates**, the URL schemes, and the Terms of Use and Privacy Policy. When a newer release is out, Home and About show a banner and Android posts a notification (once per version; a background check runs every 6 hours while **Check for updates** is on). **Download and Install** downloads the release's `.apk` for the phone inside the app, checks its SHA-256 against GitHub's and that it is signed with the same key as the installed app, then opens Android's installer to confirm. The first time Android asks you to allow V2Open to **install unknown apps**; allow it and tap the button again. **View release** opens the release page; a release without an Android APK only offers that. **Not now** on the banner hides it until the app is started again. Settings → Appearance has the **Check for updates** switch.

**Updates.** On macOS and Android the app checks GitHub right after it starts (when **Check for updates** is on). If a newer release is out, an update prompt opens over the app with three choices: **Download and Install** (the same download and checks as the banner; the prompt shows the progress), **Remind me later** (the prompt and the Home banner stay hidden until the next time you open the app, then it asks again), and **Skip this version** (no prompt, banner or notification until a release newer than that one is out). Tapping outside the prompt or pressing Back counts as **Remind me later**. A check you start from **About → Check for updates** shows the banner there instead of the prompt. Dev builds never check by themselves.

On Android, **OpenVPN**, **DNSTT**, **MasterDNS**, **Ping tunnel**, **NaiveProxy** and **ShadowsocksR** profiles connect like on the Mac, without root. OpenVPN runs inside the app's sing-box as a userspace client (no second VPN, no OpenVPN app needed); `tun`, TLS or static-key, UDP or TCP, inline certificates, `tls-auth` / `tls-crypt`, user/password. Not supported on the phone: TAP (`dev tap`), PKCS#12 (`.p12`) and configs that point to separate certificate files (import the `.ovpn` with the files inlined). DNSTT, MasterDNS and the ping tunnel run as helpers shipped in the APK, SSR in the core; the servers and resolvers they dial stay outside the VPN. Pushed routes are ignored: V2Open's own routing decides what goes through the tunnel. Editing App tunnel apps or sites while connected restarts the tunnel with the new list after a moment (the Mac reloads it in place).

**Engines on Android.** The APK carries its own sing-box (extended) and Xray, so **About → Engine updates** and the choice between stock and extended sing-box are Mac only; a new app release updates the engines.

On Android, **Settings → Network → Advanced** (also in Tools) has the Mac's Advanced settings that apply on a phone: On Demand, **Fake DNS**, **Kill switch** (a shortcut to Android's VPN settings, where Always-on VPN and Block connections without VPN do the job), Mux, XHTTP optimization and Xray policy. LAN/proxy sharing and the macOS tunnel options are Mac only. In place of iCloud there is a **Cloud folder**: pick any folder in Android's picker (Google Drive, Dropbox, Nextcloud or the phone). **Back up now** saves `V2Open-backup-<time>.json` there, **Auto sync** keeps `V2Open-latest.json` up to date each time you leave the app (at most every 45 s), and each file can be restored or deleted from the list. The files are ordinary backups, so Settings → Backup → Import backup (on the Mac too) also reads them. Number fields (ports, MTU, intervals) open the number keyboard.

On Android, **Tools → Clash API** (also under Diagnostics) shows the running tunnel's proxies and connections like the Mac page: switch a selector, ping a proxy, search, filter and close connections. The app refreshes subscriptions with an update URL when it starts and pings every config when it opens and once a minute while it is on screen.

On Android the VPN notification shows the config, ↓/↑ speeds (every 2 s) and a **Disconnect** button. **Settings → Notifications** has the same three alert switches as the Mac (unexpected disconnect, connection errors, subscription limits); Android 13+ asks for notification permission on first start.

On Windows and Linux **Settings → Notifications** has the same three switches; the alerts come from the system's notification centre (Windows toast, the desktop's notification daemon on Linux) and also work while V2Open is only in the tray. **Stop on sleep** and **Reconnect after wake** apply when the computer wakes: V2Open notices the wake within a few seconds, stops the stale tunnel and, with the second switch on, connects again.

On Android, **Settings → Data → Diagnostics** shows the same cards as the Mac. The Wi-Fi name and BSSID need location permission (**Request location permission** on the page). Tapping a config file copies its path; there is no **Open support folder**.

On Android, **Settings → Network → WARP** (and **WARP** in the Add sheet) works like the Mac. The phone runs the same sing-box extended as the Mac, so WARP keeps its handshake noise and AmneziaWG profiles connect too.

On Android, VLESS, VMess, Trojan, Shadowsocks, Hysteria2 and WireGuard profiles go through **Xray** as on the Mac (Diagnostics lists `xray-*.json` and its logs). **Settings → Network → Xray policy and balancer** has the Mac's noise, policy, observatory and balancer settings; reconnect after changing them. Smart Connect with more than 8 configs dials them with sing-box instead.

This is **not** a guarantee of line speed and does not send results to the developer.

---

## Tools

**Settings → More**: live paths to `config.json` and `core.log`, shortcuts into logs/diagnostics/apps, catalog lock/unlock helpers.

- **Clean IP scanner** (Mac and Android): tests a sample of Cloudflare edge IPs (or your own CIDR ranges) from this network: two TCP connects on the port you pick, then `/cdn-cgi/trace` on port 80 to prove the IP is a working edge and show its data centre. The 20 fastest are listed; **Use** puts one into the selected config, keeping its old domain as SNI and WebSocket/HTTP host, which is what CDN configs (WebSocket, gRPC, XHTTP behind Cloudflare) need. Probes do not go through a running tunnel.
- **Find fragment settings** (Mac and Android): sends the selected config's TLS handshake to its server whole, then cut in 8 different ways, and shows which fragment settings get through. **Turn on with the best settings** sets `fragment_enabled`, `fragment_packets`, `fragment_length` and `fragment_interval`; reconnect to use them. Needs a TCP config with TLS or REALITY.

---

## Privacy in one page

- No account. No V2Open backend for configs.
- Library stays under `~/Library/Application Support/V2Open/` unless you export or enable iCloud. On Android it stays in the app's private storage and is left out of Google cloud backup and device-to-device transfer (it holds server credentials); move it with **Backup** or the cloud folder.
- iCloud and the Android cloud folder store the library **unencrypted**: anyone who can open that folder can read your configs. Use a locked `.v2box` to share it.
- macOS: if V2Open crashes or is force-quit while connected, the next launch turns off a system proxy left on a dead V2Open port and removes the kill switch's blocking routes (it may ask for your password once).
- macOS updates: the new app is checked with `codesign --verify --deep --strict` (Developer ID builds: same team, Apple chain) before it replaces the old one.
- The tunnel's local control ports (Clash API, xray / helper SOCKS) need a random per-device secret, so other apps on the same phone or Mac cannot read your connections or use your server.
- Android: another app can open V2Open, but it can only connect or disconnect the VPN through **Settings → Allow automation apps**.
- Speed tests and Smart Connect leave your Mac toward the hosts **you** configured (or public generate_204).
- Full text: in-app **About → Terms / Privacy**.

---

## When you change this guide

If you add a setting, protocol, tab, or scheme, update the tables above **in the same PR**, plus locales and `CHANGELOG.md`. See the [doc map](README.md).
