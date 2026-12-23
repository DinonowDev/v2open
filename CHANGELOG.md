# Changelog

All notable changes to V2Open are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

How to edit this file: [docs/versioning.md](docs/versioning.md).

## [Unreleased]

## [1.10.4] - 2026-12-23

- Windows, Linux and macOS: **V2Open connects while another VPN client is using its ports.** With v2rayN open, connect failed with `port already in use: 10808 (xray.exe)`. V2Open now leaves the other app alone, uses the next free port for that connection (sing-box, the system proxy, tests and the Clash page all follow it) and says so on Home. The saved SOCKS / HTTP / Clash API ports do not change, so the next connect goes back to them once they are free. A port known to belong to another program is no longer waited on for 3 s, and crash clean-up checks the ports the system proxy was really set to. Core: `runtime.moved_ports`. Not on Android, whose tunnel opens no local SOCKS / HTTP ports.

## [1.10.3] - 2026-12-22

- Linux: **the AppImage carries update metadata for AppImage managers and AppImageUpdate** ([#65](https://github.com/DinonowDev/v2open/issues/65)). Its desktop entry now has `X-AppImage-Name`, `X-AppImage-Version` (the app version, written at build time by `desktop/scripts/sync-assets.sh`), `X-AppImage-Arch`, `X-AppImage-Homepage` and `X-AppImage-UpdateURL`, and the AppImage embeds the update information `gh-releases-zsync|DinonowDev|v2open|latest|V2Open-*-linux-<x64|arm64>.AppImage.zsync`. Each release also ships `V2Open-<version>-linux-<x64|arm64>.AppImage.zsync`, so tools such as AppManager and AppImageUpdate can find new releases and download only the changed blocks. The `.deb`'s desktop entry gets the same keys (Tauri uses one template for both; other tools ignore them). Building the Linux bundles now needs `zsyncmake` (`apt install zsync`); the Docker build image is rebuilt with it. AppImages up to 1.10.2 carry no update information, so moving from them to 1.10.3 is one manual download; later releases update in place.

## [1.10.2] - 2026-12-21

- **v1.10.1 was tagged but never published,** so this is the first release with its fixes: VPN (TUN) mode in the Linux AppImage, Connect after the kill switch, proxy mode after a TUN session, engines in the Intel macOS zip, and the port-in-use fix. See [1.10.1] below.
- CI: **the Android builds run on Ubuntu instead of macOS.** The v1.10.1 release stayed unpublished because GitHub had no macOS arm64 runner free for its Android job, which the GitHub Release waits for. The `Android` job in `release.yml` and the `Android` workflow now use `ubuntu-latest`, and the Android build scripts find the NDK's compilers and the default SDK folder on Linux as well as macOS (they hard-coded `darwin-x86_64` and `~/Library/Android/sdk`).

## [1.10.1] - 2026-12-21

- Windows, Linux and macOS: **switching between VPN (TUN) and proxy mode no longer fails with a port error.** The next connect could start sing-box while the previous engine (the elevated TUN one stops on its supervisor's next half-second check), a leftover sing-box from a crash, or another app such as v2rayN still listened on 10808, and it died with a raw, coloured `FATAL … bind: Only one usage of each socket address` error. `connect` now waits up to 3 s for the SOCKS, HTTP and Clash API ports to free up, stops a leftover V2Open sing-box (same binary path only) that holds them, and otherwise fails with `port already in use: 10808 (v2rayN.exe)`. Errors read from sing-box no longer carry its colour codes (`[31mFATAL[0m`), and the log cleaner keeps non-ASCII text intact.
- Linux: **VPN (TUN) mode works from the AppImage.** The AppImage's files sit on a FUSE mount that only the user can read, so the root (pkexec) tunnel got "Permission denied" starting sing-box and VPN mode, the default, never connected. The AppImage now runs its engines from a copy in `~/.local/share/V2Open/engines/appimage`, made once per version. The `.deb` was not affected.
- Windows and Linux: **Connect works again after the kill switch has blocked traffic.** The block (blackhole routes, or the Windows Firewall rule) also stopped sing-box from reaching the server, and pressing Connect did not lift it, so every try failed until Disconnect. `connect` now lifts the block for the attempt and puts it back if the attempt fails.
- Linux and macOS: **proxy mode starts after a VPN (TUN) session.** The root tunnel created `core.log` (and the FakeIP cache) owned by root, so the next proxy-mode connect failed with "Permission denied (os error 13)" and Clear logs did nothing. The core now creates the log as the user before the root tunnel starts, and replaces files it cannot write.
- macOS (Intel): **the x86_64 release zip has its engines again.** Since v1.8.0 the Intel `V2Open-…-macos-x86_64.zip` shipped without sing-box, Xray or any helper, so it could not connect. The build's architecture check read `file`'s error message for the missing engine, which repeats the path `binaries/macos-x86_64/…` and so "matched" x86_64; the engine download was skipped. A missing file no longer matches, and `scripts/verify-macos-bundle.sh` fails a release whose app has no `sing-box` or `xray`. `scripts/fetch-macos-engines.sh` could not have filled the gap anyway: its `go install` of dnstt-client stopped with "cannot install cross-compiled binaries when GOBIN is set" on the arm64 runner; it now installs into a scratch GOPATH.
- Linux: `desktop/scripts/build-linux-docker.sh` builds again (it did not copy `macos-app/Resources/speedometer`, which `sync-assets.sh` needs for the Speed tab, or the app icons other than `default.png`, which the tray embeds).
- Linux: the window no longer comes up blank on NVIDIA and some Wayland setups (WebKitGTK's DMA-BUF renderer is turned off unless `WEBKIT_DISABLE_DMABUF_RENDERER` is already set).
- README (English and Persian): Windows and Linux download tables (x64 and ARM64 installer, MSI, AppImage, .deb) with install steps, Windows and Linux screenshots, and a download banner with all four platforms. `bump-version.sh` now moves those download links to the new version and `check-version.sh` fails on a stale one.
- Windows and Linux: the Speed page fits the window like on the Mac. After a test, the download and upload cards sat under the tab bar; the gauge now shrinks (150–220 pt) to make room.

## [1.10.0] - 2026-12-20

- macOS and Android: **a web address on the clipboard is no longer imported as an HTTP proxy.** Pasting text with a link like `https://github.com/user/repo` added a bogus "http github.com:80" config; an `http(s)://` link now counts as a proxy only without a path and with a port or a user. A single `http://user:pass@host:port` proxy link is imported as a config instead of being fetched as a subscription.
- Android: **OpenVPN configs with `tls-cipher` in OpenVPN's own spelling connect again** (e.g. `TLS-ECDHE-ECDSA-WITH-AES-128-GCM-SHA256`, as OpenVPN Access Server writes it). The phone's OpenVPN client only knows OpenSSL names and refused to start ("unsupported tls-cipher name"); the core now translates the names and leaves out ones it does not know (`DEFAULT`, TLS 1.3 suites), falling back to the defaults if none are left.
- macOS and Android: **the speed test measures upload on slow uplinks** (it showed "—"). Each upload post was a fixed 64 KB, which took longer than the 6 s stall limit at ~12 KB/s, so the first post failed and nothing was counted; posts now start at 16 KB and grow up to 1 MB while they finish quickly.
- macOS and Android: the speed test's **"Not on V2Open VPN" hint only shows while disconnected** (it showed while connected too), and the Logs page labels the log's file size **Size** instead of "Memory Usage" (new locale key `logSize`).
- Android: **switching configs while connected takes about 2 s instead of ~18 s, and the notification keeps live speeds meanwhile.** Planning the new config first killed the running tunnel's xray, so the old tunnel was dead while the new config's addresses were probed through it (each probe waited out its timeout) and the notification showed frozen speeds. The old tunnel's helpers now run until the new tunnel is up (`mark_connected`), and the new xray listens on the other local port range (18180+ / 18080+).
- Android: **speeds, traffic totals and memory on Home and in the notification work again** (they stayed at "—", 0 B and zero while connected). The core's Clash API watcher wrote its samples to `$TMPDIR/v2open-traffic.json`, which an Android app cannot write, so nothing ever arrived; samples now stay in the core's memory (on the Mac too, where every V2Open copy on the machine used to share that one file). Memory on the phone is the app process's own, since sing-box runs inside it. Debug builds now install as `app.v2open.dev` (version `…-dev`) next to the released app, so testing one no longer means uninstalling it.
- Linux: **the `.deb` installs on Ubuntu 24.04+ and Debian 13.** It required `policykit-1`, a package those releases no longer have (it became `pkexec` and `polkitd`), so `dpkg -i` stopped with "dependency problems". pkexec is now a Recommends (`pkexec | policykit-1`): apt still installs it, and without it only VPN (TUN) mode is missing. `desktop/scripts/check-deb-deps.sh` (run by `scripts/test.sh`) keeps dropped packages out of the hard dependencies.
- macOS: **the connection timer on Home ticks every second again.** It froze for 5-10 s at a time and then jumped (e.g. 00:02:09 → 00:02:18): Home redraws on every runtime update, about once a second, and the timer's own one-second clock was created inside the view and restarted on each redraw before it fired. It now uses a `TimelineView`. Logs, Clash status and Diagnostics, which auto-refresh the same way, keep their refresh clock across redraws too.

- Android: **a tunnel that drops by itself reconnects**, like the Mac. When libbox stops without a Disconnect, or a helper (xray, DNSTT, MasterDNS, ping tunnel) dies, the VPN service asks the core (new `tunnel_dropped`, `tunnel_health`) and tries again at once, then after 5, 10, 20, 40 and 60 s, keeping the old tun open in between so apps never go out in the clear; the notification says **Reconnecting…**. **Settings → Reconnect if the tunnel drops** (`auto_reconnect`) is now a toggle on both platforms
- macOS and Android: **connection quality history.** Every ping, connect and drop is remembered per server (`quality.json`, keyed by protocol, address and port so it survives subscription refreshes). Config rows show **Reliability N%**, and Smart Connect and **Auto connect to best server** weigh each ping with it, so a fast server that keeps failing loses to a slightly slower one that works (**Settings → Use connection history**, `smart_use_history`, on by default). New RPCs `quality`, `quality_reset`
- macOS and Android: **Clean IP scanner** (Tools). Tests a sample of Cloudflare edge IPs (or your own ranges) from this network with TCP connects and `/cdn-cgi/trace` (which also names the data centre), lists the fastest, and **Use** puts one into the selected config with its domain kept as SNI and host. New RPCs `scan_clean_ips` (outside the core lock) and `clean_ip_apply`
- macOS and Android: **Find fragment settings** (Tools). Sends the selected config's real TLS handshake to its server whole and cut 8 ways, shows which TLS fragment settings get past the network's filter, and turns fragment on with the best one. New RPCs `find_fragment` (outside the core lock) and `fragment_apply`
- Android: **Android TV.** The app shows in the TV launcher (leanback banner, no touchscreen required) and a focus ring follows the remote's D-pad on every control
- Android: `build-release.sh` also builds a signed **Play bundle** (`V2Open-<version>-build<N>-android.aab`), uploaded by the release workflow as the `release-android-aab` artifact (not attached to the GitHub Release)
- Windows and Linux: **desktop app (Tauri 2, first milestone)** in `desktop/`. The Rust core now builds for `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`; a Tauri shell calls it through the same C ABI with one `rpc` command, and a plain HTML/JS UI (same colours, Inter/Vazir, locale keys and RTL as the Mac) has Home (connect, status, timer, live speed), Configs (import from text or clipboard, groups, select, ping, delete, update subscription), Settings (language, theme, mode, about) and a tray menu. Proxy mode sets the Windows system proxy (registry) or GNOME's (`gsettings`) and restores it on disconnect, exit and the next launch; TUN mode needs the app run as administrator on Windows and asks polkit (`pkexec`) on Linux. New CI workflow `desktop.yml` builds the Windows (NSIS/MSI) and Linux (deb/AppImage) bundles. Status and roadmap: `desktop/README.md`, `desktop/ROADMAP.md`.
- Windows and Linux: **desktop parity**. Tools tab (speed test, clean-IP scanner, fragment finder), Routing and DNS pages, import from a file dialog, drag-and-drop or a QR image, reliability on config rows, auto-reconnect (a Rust monitor thread drives `tick`, also while the window is in the tray), start at login, start minimized, close to tray, single instance, a localized tray menu with status, and an update check that downloads the right installer from GitHub Releases (SHA-256 checked). Core: pings, the clean-IP scanner, the fragment finder and quality history go through the physical adapter (`IP_UNICAST_IF` / `SO_BINDTODEVICE`), not the tunnel; VPN (TUN) mode on Windows asks for administrator rights with one UAC prompt per connect instead of needing the whole app elevated; no console windows for any helper; browsers pick up the Windows proxy without a restart (WinINet refresh); KDE Plasma system proxy; kill switch (Windows Firewall rule / blackhole routes, LAN stays reachable); OpenVPN profiles run inside sing-box; DNSTT, MasterDNS and ping tunnel start on desktop. Engines are built from source (`desktop/scripts/build-engines.sh`: extended sing-box, Xray, sidecars, signed `wintun.dll`); CI builds x64 and ARM64, signs when certificates are configured and attaches `V2Open-<version>-<os>-<arch>` files to GitHub Releases.
- Windows and Linux: **the remaining Mac screens.** Configs now has the Mac layout: search, sort (default, name, ping, download, upload, time; Ping all sorts by ping), an add menu (clipboard, QR image, subscription, text, file, Clash YAML, `.ovpn`, manual editor, WARP), collapsible group cards with the subscription usage rings and ping / update / rename / pin / copy links / share / delete with **Undo**, a row menu (copy link, show QR, Xray and sing-box JSON, `.ovpn` and original-file export, Lock and Share, edit, delete), the selected-config dock with live speed, and the config editor (every protocol, transport, TLS / Reality / ECH, SS plugins, AmneziaWG, chain hops, WARP licence). New pages: Logs, Diagnostics, Backup and restore, WARP, Clash API status, On-Demand rules, Advanced, Network (inbounds, MTU optimizer, interface), Speed test settings, Geo assets, Xray advanced and balancers; the Tools tab links them. On-Demand works on desktop: the core reads the Wi-Fi name (`netsh wlan show interfaces` on Windows, `nmcli` then `iwgetid` on Linux, cached 10 s) into `runtime.ssid`, and `tick` applies the rules while V2Open runs, also in the tray. Shell commands `save_file`, `save_text_file` and `qr_svg`. New locale keys `onDemandExplainerDesktop`, `ovpnFileHintDesktop`.
- Windows and Linux: **the Mac's design.** Every screen now copies the Mac app: the full-width glass tab bar (Home, Configs, Speed, Settings), Home's power button with rings (or the classic slider), Smart Connect row, selected-config card and memory / upload / download tiles, Settings in the Mac's order with stacked dropdowns, config rows with the protocol square, created date and boxed ping / menu buttons, and the Mac field, button and card metrics on every pushed page. **Speed** is a tab again, as on the Mac, with the Mac's gauge (`speedometer/index.html`, copied by `sync-assets.sh`), GO button, latency strip, mode chip and unit switch; Tools moved to Settings → Data → More as on the Mac, with the file paths (shown in the file manager through the new `reveal_path` shell command, limited to `config.json` and `core.log`), the network / LAN / logs snapshot and the catalog tools (Lock backup, Open locked file, Lock / Unlock group, Copy Xray JSON). The Mac's appearance options work on desktop too: glassy cards, connect button size, app icon (window and tray, new shell command `set_app_icon`), classic slider, fixed connect button and Home only, and Reset appearance.
- Windows and Linux: **the Mac's remaining Settings.** Log level; notifications for an unexpected disconnect, connection errors and subscription limits (expired, ≤ 3 days left, ≥ 90 % data used; each sent once, remembered in `notices-sent.json`), shown by the shell's monitor thread with the system's notifications (`tauri-plugin-notification`) also while V2Open is in the tray; Allow insecure, Prefer IPv6, Stop on sleep and Reconnect after wake (a wake is a wall-clock jump between monitor ticks, then a stale tunnel is stopped and, if asked, connected again); Device ID (copy) and Send device ID; Mux with concurrency; subscription auto-update and its interval (the core's `tick` already runs it); throughput test on ping; Reset settings and Erase all data.
- Releases: the tag's Release workflow now builds the Windows and Linux bundles and attaches them to the GitHub Release (v1.9.0 had none: a release made with `GITHUB_TOKEN` does not start the desktop workflow's `release` trigger). A failed desktop bundle does not hold back the Mac and Android files.
- macOS, Windows and Linux: the speed gauge's numbers no longer stay where they were after the window is resized (they floated beside the arc in a wide window). Resizing a drawn gauge made ECharts throw; the gauge now clears and draws again on resize.

## [1.9.0] - 2026-12-18

- macOS: **a tunnel that drops by itself reconnects** (new `auto_reconnect`, on by default). When sing-box stops without a Disconnect, the core starts it again at once, then after 5, 10, 20, 40 and 60 s, with no password prompt; the menu bar shows **Reconnecting…** (Disconnect stops it) and Home the try. Only after 5 failed tries does it show "the tunnel stopped unexpectedly", now with sing-box's last word: the TUN supervisor writes `v2open: sing-box exited by itself (status N)` to `core.log`, so the next drop shows why. Proxy mode now notices a drop at all (its dead sing-box stayed a zombie that looked alive). Not on Android, where sing-box runs inside the app's VPN service.
- Android: **config pings were fake while connected** (4-5 ms for every config, even a subscription's "username" placeholder). The core's ping sockets went into V2Open's own VPN, where sing-box's tun stack completes the TCP handshake itself. They now leave the VPN through `VpnService.protect` (a JNI callback, `V2Core.protect`); if that fails the ping counts as a timeout instead of a fake number, and the system `ping` fallback is not used while the VPN is up. Smart Connect's server race measures the real servers too.
- macOS and Android: **the speed test no longer sits on Download at 0 for minutes, and the jitter is real.** A stalled test server made each of the three download URLs (and each proxy) wait out a 48 s timeout; a transfer now ends after 6 s without data and the whole download phase after 30 s. The jitter was the difference between the first request (which opens the TCP + TLS connection) and the second, e.g. 1244 ms next to a 138 ms ping; ping and jitter now come from four requests after a warm-up.
- macOS and Android: **a subscription you renamed keeps your name** after a refresh; the panel's `profile-title` used to put the old name back. The panel title still applies to groups you never renamed.
- macOS and Android: **the selected config no longer gets deselected** after closing and reopening the app ("no config selected" at Connect). The apps refresh subscriptions at launch and every refresh gave each config a new id; configs that are still in the subscription now keep their id, ping and speed results (matched by link, or by server and name when the panel rotated a UUID), and if the selected one left the subscription the group's first config is selected. A refresh also writes the library once instead of once per config.
- macOS and Android: **"unknown uTLS fingerprint: unsafe" no longer stops the tunnel** (Smart Connect failed when one such config was in the group). Xray's `fp=unsafe` / `none` mean plain TLS and now connect without uTLS; REALITY and ShadowTLS, which need one, and any other fingerprint sing-box does not know use `chrome`.
- macOS: **one admin password per run.** The TUN start, stopping a stuck tunnel, the kill switch, the ping tunnel and OpenVPN each opened their own password prompt (a single Connect often asked three times). The first of them now starts a small root helper with one prompt; the rest go through it without asking until you quit V2Open. The helper only runs requests signed with a random per-run secret (replays are refused), answers into a folder only root can write, and exits with the app.
- macOS: **switching configs while connected no longer drops the new tunnel with "the tunnel stopped unexpectedly".** The old tunnel's root supervisor, still stopping, deleted the new start's `core.hold` and `core.pid` and killed its xray bridges, so the new sing-box stopped a few seconds later. Each TUN start now writes its own token into `core.hold`, and a supervisor only cleans up what is still its own (xray bridges only when the app itself died).
- macOS and Android: **picking another config while connected moves the tunnel to it**, so the menu bar, Home and the Android notification name the config really in use (Smart Connect keeps its own pick).
- Android: **Home no longer stays on Connected after Disconnect, and the button changes at once.** The power button, docked button, timer and Tools read the core's `runtime.connected`, which the VPN service updates late: the app's one refresh after a stop ran before the service's `disconnect` reached the core, and polling had stopped, so Home kept showing Connected (and a second tap did nothing visible). They now follow the VPN service's own state the moment it changes; speeds and the timer clear right away, and the core is read again once its `disconnect` landed. Not needed on the Mac, where the core runs the tunnel itself.
- Android: **the VPN notification follows the tunnel's real state.** It said "Connected to {name}" while still connecting (or switching), and only changed at the next speed update, which never came with the screen off. It now shows "Connecting · {name}" until sing-box is up, switches to "Connected to {name}" at once, and a switch or reload stops the old speed updater so it can't post the old notification over the new one.
- macOS: **quitting a second copy of V2Open no longer stops the tunnel of the copy that is connected.** Two copies (for example the installed app and a dev build) share one data folder; quitting or disconnecting one deleted the shared `core.hold`, so the other's sing-box stopped and it showed "the tunnel stopped unexpectedly". `disconnect` now keeps the hold of another copy's live tunnel, and quitting no longer deletes the other copy's `ui.lock`. When another copy really does take over the tunnel (you connect in it), the first copy now says **another V2Open copy took over the tunnel** and does not reconnect, so the two no longer fight over it. Android is not affected (one VPN service per app).
- Android: **Connecting can be cancelled and no longer spins forever.** Tapping the power button (or the slide-to-connect bar, the docked button, the tile or the widget) while it says Connecting cancels the attempt ("Connection cancelled"); the button used to be disabled until the attempt ended. A config build that takes over 60 s (best-server ping, WARP sign-up, a helper that never listens) or a sing-box start that takes over 45 s now stops with "Connecting took too long and was stopped" instead of staying on Connecting. A cancelled build no longer starts after a newer Connect, nor stops that Connect's helpers. On the Mac the button stays disabled while connecting (its `connect` holds the core until it ends).
- CI: a newer push to the same PR or branch cancels the older **CI** run (`concurrency`), and **CI** / **Android** skip tier promotion PRs (`dev` → `stage`, `stage` → `production`), whose code was already tested on `dev`. A release used to queue about 20 macOS runs, most of them on the same code.

## [1.8.0] - 2026-12-15

- macOS and Android: **every config is pinged when the app opens**, and again each time you come back to it (not on a quick switch under 30 s), then every minute as before. On Android the first round used to run before the configs had loaded, so nothing was pinged until a minute later; on both platforms the quiet round is now one parallel `ping` call instead of one config at a time.
- Security (macOS): **a ping-tunnel profile could run commands as root.** Its host and password were written into the root helper script in double quotes, where bash still runs `$(…)` and backticks; a hostile subscription could take over the Mac after the usual password prompt. Every value in the root scripts (ping tunnel, tun supervisor, OpenVPN) is now single-quoted. Helper arguments that start with `-` (DNSTT domain, ping host) are refused.
- Security (macOS and Android): **links ask before importing.** `vless://…`, `sub://…`, `v2open://import?text=…` and the other link schemes opened from a browser or another app show **Add configs from a link?** with the link first; a web page could otherwise add configs or make the app fetch a subscription URL. Files you open and Share still import directly.
- Security (macOS and Android): restoring a backup or a `.v2box` pack from someone else keeps this device's **LAN sharing**, **Allow insecure**, **Allow automation apps**, HWID and **Send HWID**; geo asset names from settings must be plain `.dat` / `.srs` file names (a pack could write or delete files outside the geo folder). Geo downloads stop at 256 MB, `.v2box` archives at 64 MB unpacked, AmneziaVPN `vpn://` links at 1 MB inflated, and NPV files may not ask for more than 5M PBKDF2 rounds. User page, support and moved-to links from subscription headers must be `http(s)://`.
- Security (macOS): the in-app updater checks the whole new bundle with `codesign --verify --deep --strict` (and, for Developer ID builds, the same team signed by Apple) instead of only reading its team id, and no longer clears quarantine on a Developer ID update; hashing, unzip and checks run off the main thread.
- macOS: after a crash or force quit while connected, the next launch turns off a system proxy left pointing at a dead V2Open port and removes the kill switch's blocking routes (new `recover`), as long as no session is running.
- Tests: `test-ui.sh` ignores saved window state, so a dev-app window left minimized no longer fails every screenshot with "no window".
- macOS performance: link and file imports (a `sub://` link fetches inside `import`), NPV passphrase imports, Disconnect, the Advanced page's interface list and the Logs page no longer call the core on the main thread; the window keeps reading state in the background while a connect holds the core; the Logs page filters, classifies and highlights only when the text or filters change.
- Android: a quick Disconnect then Connect no longer leaves the tunnel up with dead xray (the old `disconnect` ran after the slow close and killed the new session's helpers); a connect cancelled while its config was built stops the helpers it started; reloading the tunnel (App tunnel edits) keeps the old VPN interface until the new one is up, so apps never go out in the clear meanwhile; a start failure no longer tears down a Connect tapped right after it; Smart Connect shows "Smart" in the notification, widget and Home; reopening from Recents does not repeat the last import or connect; a core that fails to open shows an error instead of crashing; QR images and failed export / geo copies are removed from the cache; On Demand ignores signal-strength changes; the About icon and cloud folder check load off the main thread.
- Security (macOS and Android): **a link or another app can no longer replace your library silently.** Importing a whole library (a backup's JSON, e.g. through `v2open://import?text=…` or Share) used to overwrite every config, setting and route at once; both apps now ask **Replace the current library with this backup?** first (`import` returns `library import needs confirmation` until `replace: true`).
- Security (macOS and Android): the tunnel's local control ports now need a random per-device secret (`local.secret`): the sing-box Clash API (any app on the phone could list your connections or switch the route to direct), the xray front and Naive / OpenVPN helper SOCKS inbounds, and the core's SSR and race SOCKS servers (other apps could proxy through your server around the per-app rules).
- Security (Android): another app can no longer make V2Open connect by opening it with the widget's "connect" action; only the app's own widget, tile, alerts and shortcuts can (automation apps still use **Allow automation apps**). The library is left out of Google cloud backup and device transfer. Shared or opened files over 20 MB are refused instead of crashing the app. Release builds without the release keystore are left unsigned instead of falling back to the debug key (CI test builds opt in with `V2OPEN_ANDROID_ALLOW_DEBUG=1`).
- Security: a panic in the core now returns `internal error` instead of aborting the app and dropping the VPN. A plain `http://` subscription imports with a warning, and the iCloud / cloud folder auto-sync row says the files there are not encrypted.
- Performance: **Ping all** no longer rewrites the library once per config (results are written at most every 2 s); `pick_best` (Android's "Auto connect to best server" on every connect) probes outside the core lock; new `set_many` writes **Reset appearance** in one go; the Logs page reads only the end of `core.log`.
- Android performance: Logs and Diagnostics stop polling when the app is left; the Logs page filters and highlights off the main thread and only when the text changes; On Demand, the cold start (core open, geo copy, locales), QR codes, the app icon check and the update version check no longer run on the main thread; the widget redraws with one `state` call through one worker instead of a thread and four `state` calls per change; background auto-ping is one `ping` call; the App tunnel picker loads icons only for rows on screen; Home only redraws the speeds every second; the VPN notification stops updating while the screen is off; app lookups for site rules are cached per connection.
- Android: **no more lag while connected, and Disconnect is instant.** While connected the app polled the whole library (`state`: every group, route and geo file) every second; it now polls the new light `runtime` RPC and reads the full state every 30 s, so tabs switch smoothly. The Configs page builds one list row per config on screen instead of whole groups at once, and background auto-ping updates the list once per round instead of once per config. Disconnect removes the VPN notification and flips the button right away and closes sing-box in the background (tun first); before, the app waited for sing-box to finish closing, and a Disconnect while still connecting, or a speed update arriving during the close, could leave the "Connected" notification behind. Tapping the button while connecting now cancels.

- CI: the **PR merge labels** workflow sets a git identity before promoting merge tags after a `stage` / `production` merge; the step failed with "empty ident name" and left the `on-stage/*` / `on-production/*` / `sync/*` tags to be pushed by hand.

## [1.7.0] - 2026-12-13

- README (EN and FA): **Downloads and stars** section with charts for downloads per release, total downloads over time and GitHub star history. A daily workflow (`.github/workflows/stats.yml`, `scripts/stats_chart.py`) renders the download charts in light and dark and keeps them, with `history.csv`, on the `stats` branch.
- Android: switching tabs and scrolling no longer lag while connected. The app polls the core every second; each poll recomposed the whole page and the Configs list rebuilt every group (a full JSON copy). Pages now skip work when nothing they show changed, the Configs list is only rebuilt when the groups, search or sort change, and mixed Persian/Latin text is cached.
- macOS and Android: **update prompt at launch.** The app checks GitHub right after it starts and, when a newer release is out, opens a prompt with **Download and Install**, **Remind me later** (asks again the next time you open the app) and **Skip this version** (quiet until a newer release). Before, the check waited 5 seconds and only showed a small banner on Home whose **Later** button skipped that version for good; the banner's **Not now** now only hides it until the next launch.
- Android: release APKs are now minified with R8 (optimized code for smoother scrolling and page switches, smaller download). Debug builds are unchanged.
- Android: **OpenVPN, NaiveProxy, ShadowsocksR, DNSTT, MasterDNS and Ping tunnel profiles connect on the phone** (they showed "not supported on mobile yet"). OpenVPN runs inside the app's sing-box as a userspace client (no root, no second VPN): TLS or static key, UDP or TCP, inline certificates, `tls-auth` / `tls-crypt`, user/password; TAP, PKCS#12 and configs that point to separate files show a clear error. DNSTT, MasterDNS and the ping tunnel ship in the APK as helpers (`build-helpers.sh`), SSR runs in the core; the servers and resolvers they dial stay outside the VPN. New loopback E2E tests run the phone's OpenVPN endpoint against a real OpenVPN server.
- Android: subscription groups show the Mac's usage card (data left and days left rings, expiry date; Persian calendar in Persian).
- Android: editing App tunnel apps or browser sites while connected now restarts the tunnel with the new list after a moment, instead of waiting for the next connect.
- Android: **in-app update like the Mac.** The update banner (Home and About) now has **Download and Install**: the app downloads the release APK for the phone, checks it against the SHA-256 GitHub publishes for the asset and against the app's own signing certificate, then opens Android's installer (Android always asks you to confirm). The first time, Android asks you to allow V2Open to install apps. **View release** opens the release page. With **Check for updates** on, a background job also checks GitHub every 6 hours while the app is closed and posts one notification per new version (none for a version you dismissed with **Later**); debug builds never check by themselves. New permission: `REQUEST_INSTALL_PACKAGES`. macOS already downloads, verifies and installs updates itself; nothing changes there.
- Android: the fixed connect button (Settings → Fixed connect button) now sits in the tab bar's row, at its trailing end and as tall as the bar, as on macOS, instead of floating over the bottom-right of the page. Pages no longer reserve extra room above the tab bar for it. On Home it is hidden and the big connect button stays on the page; with **Connect button on Home only** the docked button does not show (both as on macOS).

## [1.6.0] - 2026-12-12

- Speed test: Ping no longer shows a fake 1 ms while connected. ICMP now leaves through the physical interface (inside the tunnel the TUN stack answered locally), only real echo replies count, and a ping without a parsable time shows "—" instead of 1 ms.
- Default language is now English for new installs (was Persian). Existing installs keep their chosen language.
- Configs: **Ping all** and a group's ping button switch the list to **Ping** sort, so servers reorder fastest-first as results come in. The menu-bar server list now follows the same sort as the Configs page (it was always in import order). Android: **Ping all** and group ping switch to **Ping** sort the same way.
- Configs: subscription groups show a usage card under the group header: a ring with the data left (percent, "15 GB left", "5 GB / 20 GB used") and a ring with the days left plus the expiry date, read from the panel's `subscription-userinfo` header on add and update. Unlimited plans show ∞, plans without expiry show "No expiry", and the card turns orange/red when data or time runs low, is used up or has expired. The core adds a computed `usage` object to every group in `state`; `subscription-userinfo` values sent as floats now parse. Android: not shown yet (the core `usage` data is ready for it).
- macOS window: drag the window wider (up to 1280 pt); today's width (418 pt) is the minimum and the height is unchanged. Pages stretch to the new width.
- macOS: the fixed connect button (Settings → Fixed connect button) now sits in the tab bar's row, as tall as the bar, instead of floating over the bottom-right of every page. On Home it is hidden and the big connect button stays on the page. On the Speed page the download/upload cards no longer leave an empty gap under them. Android has no fixed connect button, so nothing changes there.
- Speed test (macOS): after a test the page no longer overflows the window; the gauge shrinks so the location card and the download/upload cards stay above the tab bar.
- Docs: **Android app in the README and docs.** Both READMEs (EN / FA) now cover macOS and Android: Android download steps (which APK to pick, unknown sources, Android 8.0+), Android screenshots, macOS / Android / downloads badges, Android build commands and repository layout. The download banner (`download-cta*.png`, `scripts/render-download-cta.py`) shows the Mac window and the phone with a button for each platform. User guide: new **Install** section for both platforms.
- CI: new **Android** workflow (`.github/workflows/android.yml`): builds the APKs (per ABI + universal) and runs the Android unit tests on pull requests that touch the app or the core; every push to `production` and a manual **Run workflow** upload the **`V2Open-android`** artifact (14 days), signed with the release key on `production`.

## [1.5.2] - 2026-12-12

- Mac: **Browser site rules cover the whole service.** A site you add (chatgpt.com → VPN) now also covers the other domains that service loads from: its CDN, API, images and login (openai.com, oaistatic.com, oaiusercontent.com, …; for x.com: twimg.com, t.co, twitter.com, …). They come from the service's group in the bundled or updated `geosite.dat` (the smallest group that lists the site; umbrella lists such as `category-*`, `geolocation-*` and `private` are never used), follow the site's VPN/Direct/Block choice and resolve the same way. Your own entries always win, and a service you set both ways (chatgpt.com → VPN, openai.com → Direct) adds nothing.
- Mac: **Fix: browser sites set to VPN did not open when the browser was excluded and the system DNS filters** (Shecan and similar). Chrome resolves names on its own, so an excluded Chrome asked the system DNS directly; for a blocked or sanctioned site that DNS answers with its own server's IP (or a 10.x address), and the VPN connection to that IP failed (or skipped the tunnel). Now an excluded app with VPN sites hands its DNS to sing-box: its VPN sites resolve through the VPN (`dns-remote`), Direct sites and everything else keep the system DNS (new `dns-system` server, read with `scutil --dns` on connect; `dns-direct` if none). Chrome may keep an old answer for a minute or so; clear it at `chrome://net-internals/#dns` if a site still fails.

## [1.5.1] - 2026-12-12

- Mac: **App tunnel changes apply while connected.** Adding or editing a browser's site rules (for example: Chrome excluded, but chatgpt.com through the VPN), adding or removing apps, or changing the mode used to be saved only for the next connect, so the running tunnel kept the old rules and the sites seemed not to work. The app now rebuilds the running sing-box config and reloads it in place a moment after you stop editing: no reconnect and no admin prompt in TUN mode (the root supervisor started with the tunnel sends sing-box SIGHUP). When only a reconnect can apply the change (Packet Tunnel extension, or a tunnel started by an older build), the app reconnects by itself. New core RPC `reload_routing`, run outside the core lock.
- CI: the legacy `main` branch is gone. CI no longer runs on pushes to `main`; macOS build artifacts upload on pushes to `production`, and the issue template links to `CONTRIBUTING.md` on `production`.
- Android: **launcher shortcuts** — long-press the app icon for **Connect** / **Disconnect** (follows the tunnel, works without opening the app), **Speed test** and **Configs**, in the app's language.
- Android: **automation apps** (Tasker, MacroDroid, Automate, `adb`) can connect and disconnect: start the activity `app.v2open/.Automation` with action `app.v2open.action.CONNECT`, `DISCONNECT` or `TOGGLE` (optional boolean extra `smart`). Off by default: turn on **Settings → Allow automation apps** (`allow_automation`); otherwise V2Open shows a hint and does nothing. The tile, widget and shortcuts now show "No config selected" instead of the core's `no profile`.
- Fix (Android): **App tunnel app picker** no longer reorders while you pick. Picking the first app (or unpicking the last) re-sorted the list, so the next tap hit the app that moved under the finger, and unpicking a system app with System apps off made it vanish. The order is now fixed when the sheet opens.
- Fix (Android): **App tunnel → Sites** — typing a site no longer happens behind the keyboard: the field, the VPN/Direct switch and **Add** scroll above it. The remove (✕) button of a picked app is read as "Delete" by TalkBack (it said "Cancel").

## [1.5.0] - 2026-12-12

First release with the **Android app** (signed APKs for arm64-v8a, armeabi-v7a, x86_64 and universal are attached next to the macOS zips).

- Release: **Android APKs in GitHub Releases**. A new `Android` job in `release.yml` builds the native libraries and signed APKs on each `v*` tag (`mobile/android/build-release.sh`): `V2Open-<version>-build<N>-android-{arm64-v8a,armeabi-v7a,x86_64,universal}.apk`, with the signing certificate's SHA-256 and checksums in the release notes. The key comes from the `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` and `ANDROID_KEY_PASSWORD` secrets; without them the release ships without APKs and says so. Local release builds sign with `V2OPEN_ANDROID_KEYSTORE` and friends, or with the debug key when those are unset.
- Android: the update banner downloads the APK for the phone's ABI (then the universal one) instead of any APK in the release.
- Android: **32-bit ARM phones** (`armeabi-v7a`). `build-core.sh`, `build-xray.sh` and `build-libbox.sh` now build arm64-v8a, armeabi-v7a and x86_64, and the APK carries all three, so older and low-end phones can install it.
- Fix (Android): the VPN now reports the network it runs over (`setUnderlyingNetworks`), following Wi-Fi ↔ mobile data changes. Android and apps see Wi-Fi or mobile data under the VPN, and the VPN is metered only when that network is, so Data Saver, "download over Wi-Fi only" and metered warnings work while connected.
- Android: **On Demand like the Mac** (Settings → Network, and Tools). Rules connect, disconnect or ignore by network type and Wi-Fi name, checked top to bottom; arrows reorder them. A small foreground service with a silent notification watches the network while it is on, so it works with the app closed; it acts when the network changes. The page asks for background location when a rule names a Wi-Fi network and for unrestricted battery use; if Android blocks a background start, a notification connects on tap. New locale keys `onDemandExplainerMobile`, `onDemandReorderMobile`, `demandLocation`, `demandLocationHint`, `demandBattery`, `demandBatteryHint`, `demandConnectBlocked`, `demandWatching`.
- Android: **Cloud folder backup** (Settings → Network → Advanced), Android's take on the Mac's iCloud card: back up to any folder in Android's picker (Google Drive, Dropbox, Nextcloud, the phone), auto sync to `V2Open-latest.json` when the app is left, restore and delete from the list. New core RPCs `backup_payload` and `restore_file`; `rpc.md` now gives the real args of `export_backup` / `import_backup` (`path`).
- Android: **Xray tab in Logs** (the Mac's sidecar tab): the log of the xray that carries the tunnel. The core's sidecar logs (`logs {kind: sidecar}`, `sidecar_logs`) now include the `xray-*.log` files next to the library, so the Mac's sidecar tab shows them too.
- Android: **Advanced page** (Settings → Network, and Tools) like the Mac's, with what applies on a phone: On Demand, Fake DNS, Kill switch (opens Android's Always-on VPN / Block connections without VPN settings), Mux, XHTTP optimization and Xray policy. Number fields (ports, MTU, intervals, Mbps) now open the number keyboard. With the fixed connect button on, every page scrolls its last rows clear of it.
- Android: **app icon picker** (`app_icon`, Settings → Appearance): the Mac's Default, Lime and Violet icons as launcher entries. The home screen icon changes once you leave the app (switching it at once would close V2Open).
- Android: **fixed connect button** (`fab_fixed`, `fab_home_only`, Settings → Appearance) like the Mac: a floating power button on every page or on Home only, in place of the big Home button. Configs also gets the Mac's **connect dock** (selected config, ping, speeds and a power button above the tab bar), hidden when `fab_home_only` is on.
- Android: **slide to connect** (`legacy_slider`, Settings → Appearance) like the Mac; it slides right to left in Persian and Arabic. Reset appearance turns it off.
- Core: new `demand_action {kind, ssid}` RPC for On Demand. **Fix:** On Demand with no rules now connects on every network, as its settings page always said (on the Mac it did nothing).
- Android: **About page like the Mac**. It shows the Xray version next to sing-box (and in **Copy versions**), has **Check for updates** with release notes, the URL schemes card (tap a chip to copy it) and **Terms of Use** / **Privacy Policy** pages worded for Android.
- Android: **app update check**. `app_update_check` (Settings → Appearance, on by default) looks at the latest GitHub release 5 s after launch, and **Check for updates** runs it by hand. A newer version shows the Mac's banner on Home and About. **Download APK** opens an `.apk` asset whose name contains `android` (the newest `buildN` wins), otherwise **View release** opens the release page. **Not now** hides that version. Debug builds skip the automatic check. New locale key `downloadApk`.
- Android: **Clash API page** (Tools, and Settings → Data → Diagnostics), like the Mac: port, totals, a live download/upload chart, proxy groups you can switch and ping, and the open connections with search, TCP/UDP/direct/proxy filters, sort by recent/download/upload, per-connection speed and close / close all. Refreshes every 3 s while open.
- Android: subscriptions with an update URL refresh **when the app starts**, and every config is **pinged once a minute while the app is on screen**, as the Mac does (no toasts; nothing runs in the background).
- Core: `clash_status`, `clash_select`, `clash_close` and `clash_delay` run outside the core lock (a `clash_delay` waits up to 4 s), so the app stays responsive while the Clash page polls. Same arguments, results and errors.
- Android: **opens links and files like the Mac**. Share links (`vless://`, `vmess://`, `trojan://`, `ss://`, `hy2://`, `tuic://`, `wireguard://`, `hiddify://`, `sub://`, `clash://`, … the Mac's whole URL scheme list) open V2Open and import; Hiddify and `sub:/` links are normalized like on the Mac. Config files (`.json`, `.yaml`, `.conf`, `.txt`, `.ovpn`, `.npvt`, `.v2box`, …) open from a file manager or chat app, or arrive through the share sheet, and go through the same import as Add → File.
- Android: **share menu like the Mac**. A config's menu adds **Share QR image** (PNG in the share sheet), **Copy Clash YAML**, **Export .ovpn file** for OpenVPN and **Export original file** when it came from a file; the group share sheet lists the original imported files to save. New locale key `shareQrImage`.
- Fix (core): the file a config was imported from (`source_file`) is now saved to disk; before, it was lost after a restart and "Export original file" disappeared from the config's menu (Mac and Android).
- Android: **notifications like the Mac**. The VPN notification has a **Disconnect** button and shows ↓/↑ speeds every 2 s. Alerts for an unexpected disconnect (another VPN took over or it was turned off in system settings), connection errors and subscription limits (expired, expiring within 3 days, 90 % of the data used, once per step), each with its Settings → Notifications switch (`notify_disconnect`, `notify_errors`, `notify_subscription`). Subscription limits are checked while the app is open and by the hourly background update.
- Android: **Auto connect to best server** (`auto_connect_best`) in Settings: connecting from the app, tile, widget or boot first picks the lowest ping (`pick_best`).
- Core: new `traffic` RPC, just the speeds and totals of the running tunnel (for the Android notification).
- Android: **site rules for browsers** in App tunnel, like the Mac: a browser in the list (Chrome, Firefox, Edge, Brave, Samsung Internet, Opera, DuckDuckGo, … or any app that opens web links) gets a **Sites** button; each site goes through the **VPN** or **Direct**, matched as domain + subdomains, exact domain or contains, and overrides the app-wide include / exclude. Saved in `per_app_domains` keyed by package name. Needs Android 10 or later (the VPN service now answers sing-box's connection-owner lookups). A note under the mode says what include / exclude does on Android. New locale keys `appsTunnelNoteMobile`, `appsDomainsNeedsAndroid10`.
- Core: `mobile_config` turns `per_app_domains` into `package_name` route rules right after `sniff`. An excluded app with VPN or blocked sites is taken out of `exclude_package` and gets a `package_name → direct` rule after its sites, so the rest of it still skips the VPN; direct-only sites on an excluded app change nothing. The Mac and Android share one rule builder (`builder::site_rules`).
- Android fixes from the Mac comparison:
  - App tunnel: the remove (×) button was a solid grey dot that hid the × (`copy(alpha =)` replaced the colour's own alpha); it now matches the Mac, has a 40dp touch area and a label. Two quick taps on × (or in the picker) no longer undo each other, and "Choose apps" has the right icon.
  - Configs: pings run one config at a time with the selected one first, each row shows its own spinner and result as soon as it is in, other rows' ping buttons keep working, and **throughput test** now really sends `throughput` (the toggle did nothing on Android). Rows show the ↓ / ↑ speeds, the selected row has its outline, rows have dividers, and a long press opens the config menu. Group subtitles show days left / expired and the last update. Back closes search before leaving the page, closing search keeps the filter (with a dot), the keyboard's Search key hides the keyboard, and the empty list has the Mac's tray icon.
  - Import: a locked `.v2box` picked under Add → File asks for its password and is unsealed (it used to fail as an NPV file); creator notes now show after every import; "password required" / "recipient key required" use the Mac's texts; `v2open://` links without `text=` import the whole link like the Mac. Renaming a group to an empty name warns, setting an update URL says "saved" like the Mac, and a failed group share shows its error.
  - Speeds use the Mac's decimal units (the same traffic showed 1.4 MB/s on Android and 1.5 MB/s on the Mac), and numbers and the timer stay in ASCII digits whatever the phone's language.
  - Rotation, dark mode or a language change no longer reset the page or start another state poller; state polling now runs every second on Home / Configs, every 4 s elsewhere, and stops while the app is off screen (it refreshes when the app comes back).
  - Toasts: tapping the action (Undo) closes the toast, action toasts stay 8 s, and an action without a label reads "Undo", as on the Mac.
  - The Quick Settings tile reads the running config off the main thread (it could freeze the UI while a ping held the core), long-pressing it opens the app, and when VPN consent is missing it connects right after the dialog. The tunnel notification, its channel, the tile and VPN-permission errors are translated.
  - RTL: forward arrows on settings rows, route rules, DNS and the group header are mirrored in Persian and Arabic; SSID / BSSID in Diagnostics stay left to right.
  - Home scrolls on short screens and in landscape; the route rule editor shows the save error above Save; Diagnostics counts raw route lines when the table has no parsed rows; Logs counts lines when the core does not; geo rows update side by side; the WARP button looks disabled while it works; the Apple-only "Apple direct" switch is hidden on Android.
  - New locale keys `npvPasswordHint`, `npvRecipient` (the Mac had them only in its built-in table), `moreActions`, `vpnChannel`, `vpnInterfaceFailed`.
- Android (work in progress): new `mobile/android` app (Kotlin, Jetpack Compose) with the same design as the Mac app: same colours, Inter/Vazir fonts, locales, RTL, Home, Configs (import from clipboard, ping) and Settings (language, theme, connect button size), on the shared Rust core over JNI. Plan: `mobile/android/ROADMAP.md`.
- Android: **Connect** works. sing-box runs in-process as libbox (built from source by `mobile/android/build-libbox.sh`) behind Android's VPN service, with the VPN consent dialog, an ongoing notification, the connection timer and live upload/download on Home. Smart Connect races the ready configs. OpenVPN, DNSTT, MasterDNS, Ping tunnel, Naive and SSR configs are not supported on mobile yet and say so.
- Android: the **Configs** page works like the Mac one: Add sheet (clipboard, QR from the camera or a photo, Clash YAML or any config file, NPV password prompt), links shared from other apps and `v2open://import`, search, sort, ping per config/group/all, subscription update (one or all), rename, pin, set update URL, copy or share links and subscription QR, delete group with Undo, and a config menu (ping, copy link, Xray/sing-box JSON, show QR, share, delete). New locale keys `cameraDenied` and `wrongPassword` (the Mac app already looked up `wrongPassword`; it now has text).
- Android: the **Settings** page matches the Mac one for what a phone uses: language, log level, theme, glassy cards, connect button size, reset appearance, allow insecure, prefer IPv6, device ID (tap to copy), send HWID, Mux and its concurrency, throughput test, Smart Connect and its strategy, Reset settings and Erase configs (with a confirm sheet), and an **About** page (app, sing-box/libbox and Android versions, copy versions, developer links). New locale key `aboutTaglineMobile`. The Android version name now reads only the first line of `VERSION` (it showed "1.4.0\n10" before), and the QR camera falls back to the front or any camera when the device has no back-facing one.
- Android: **manual config editor**, a port of the Mac editor: open it from Add → Manual config (blank VLESS/Reality) or the config menu → Edit. It has the protocol chips and the Server, Identity, Transport, Security, SS plugin and AmneziaWG sections for every protocol, a chain hop editor, the WARP license / re-register buttons, and a pinned Save that calls `save_profile`.
- Android: **Routing**, **DNS** and **geo files** pages under Settings → Network, ported from the Mac: route sets (new, duplicate, rename, delete), presets, templates, Clash rules, import/merge/export of routes, rule toggles and reorder, a rule editor (behaviour, matchers, advanced fields), the routing strategy and fragment settings; DNS remote/domestic servers, query strategy, split, final, cache, fallback and hosts, a DNS servers page with active pickers and a server editor; geo files with auto update, sources, update one or all, import from a file or URL, and rule sets. Routes and DNS apply to the Android tunnel through the shared config builder. Settings pages keep their scroll position when you come back from a sub-page, and geo dates use the Persian calendar in Persian like the Mac. New locale keys `import` and `name` (the Mac already looked them up; they now have text).
- Android: **Backup** and **Logs** pages under Settings → Data, ported from the Mac. Backup: package options (password, note, allowed device IDs, expiry, allow other devices), create backup, export/import the library as `.v2box`, import a backup file, and per backup Restore, Rename, Export and Delete, with dates in the Persian calendar in Persian. Logs: error / access / DNS tabs, a summary card, logging toggle and level, level filter, search, Live refresh, copy, export and clear. sing-box on Android writes its log to `core.log` in the app data folder, and a failed start is logged there too. New locale key `confirmDeleteBackup`.
- Android: **App tunnel** (Settings → Network) picks installed apps that are the only ones in the VPN or are left out of it, with search, system apps behind a switch, and the same modes as the Mac. A **Quick Settings tile** connects and disconnects without opening the app and shows the running config. **Start on boot** connects after the phone starts (when VPN permission was given), and **Always-on VPN** works: Android can start the tunnel by itself, and a row opens the system VPN settings. The tunnel now tells the core it is connected or stopped from the VPN service, so Home is right when the tile, boot or always-on started it, and the core is opened once per process. New locale keys `appsHintMobile`, `appsSystem`, `startOnBoot`, `startOnBootHint`, `alwaysOnVpn`, `alwaysOnVpnHint`.
- Android: **Auto update groups** and its interval (Settings → Configs, like the Mac) and geo auto-update now run in the background: a JobScheduler job calls the core's `tick` every hour with a network, so due subscription and geo updates happen while the app is closed (and after a reboot). A **home-screen widget** (2×2, resizable) shows the current config and state in the Home style, with Inter / Vazir text and RTL in Persian and Arabic; its button connects or disconnects, or opens the app to ask for VPN permission first.
- Android: the **Speed** tab and **Speed test settings** are ported from the Mac: ping / jitter / latency strip, GO button, the same ECharts gauge (the Mac's `speedometer` page in a WebView, Inter included), live download and upload, exit IP and country with a protected / not protected card, Mbps / MB/s switch, and the method (HTTP, TCP, ICMP), concurrency, timeout and endpoint settings. A test keeps running when you switch tabs.
- Android: **WARP** (Settings → Network → WARP, and **WARP** in the Add sheet) is ported from the Mac: create a WARP or WARP-on-WARP profile with an optional WARP+ license, the **WARP after config** chain and its target, and the list of WARP profiles (tap to edit). WARP connects through the phone's own sing-box.
- Android: the in-app sing-box (libbox) is now built from the same **sing-box extended** release the Mac launches (`v1.14.3-extended-2.7.3`), so **AmneziaWG** profiles and WARP with handshake noise connect on Android, and configs behave as on the Mac.
- Android: **Xray** runs on the phone as on the Mac: the app ships Xray-core `v26.10.21` (`libxray.so`, built by `mobile/android/build-xray.sh`) and the core puts it in front of sing-box for VLESS, VMess, Trojan, Shadowsocks, Hysteria2 and WireGuard profiles; its server addresses stay outside the VPN. The bundled `geoip.dat` / `geosite.dat` are seeded on first start. **Settings → Network → Xray policy and balancer** is the Mac's Xray advanced page (noise, policy, observatory, balancers).
- Core: WARP keys are now made in Rust (X25519, `x25519-dalek`) instead of `sing-box generate wg-keypair`, so phones need no sing-box binary; the Mac behaves the same. `mobile_config` keeps WireGuard `amnezia` blocks (WARP noise and full AmneziaWG), since the phone's libbox is the same sing-box extended as the Mac.
- Core: `mobile_config` takes `xray_bin` (the phone's xray executable) and runs the Mac's `front_xray` in front of sing-box: xray-capable profiles go through local xray SOCKS ports, their server addresses are added to the tun's `route_exclude_address`, pids are kept in `xray.pids` (leftovers are killed on the next connect) and `disconnect` stops them. The reply gains `engine`.
- Android: **Diagnostics** (Settings → Data → Diagnostics) is ported from the Mac: health card, network / interface / gateway tiles, logging toggle, Wi-Fi SSID and BSSID with the location permission, active interfaces (the VPN's `tun0` marked TUN), system proxy, DNS (device, tunnel, endpoint, bootstrap), routing table, config files and the live config, and **Copy diagnostics**. Tapping a file copies its path (a phone has no Finder).
- Core: `diagnostics` takes an optional `device` object: the network facts the phone app reads from Android (network kind, uplink interface, gateway, SSID, interfaces, DNS servers, routes, HTTP proxy), used instead of the Mac's ifconfig / scutil / netstat / route. `mobile_config` now also writes the tunnel config to `config.json`, so Diagnostics lists and shows it like on the Mac. `tun*` interfaces count as tunnels; `wlan*` is Wi-Fi and `rmnet*` / `ccmni*` cellular.
- Core: on Android / iOS the speed test measures inside the app's own tunnel. There is no local SOCKS/HTTP inbound on the phone, so HTTP mode used to fall back to a direct test and say "not protected"; it now measures through the VPN and reports `vpn_active: true`. The ICMP fallback uses Android's `ping -W` (`-t` is TTL there).
- Core: `tick` no longer runs the macOS `networksetup` / `route` commands on Android (`platform::status` returns an empty status there), so the mobile apps can call it for background group / geo updates.
- Android: **Tools** page (Settings → Data → Tools), a port of the Mac's: connection snapshot (network, app tunnel, log level), shortcuts, **Lock backup** / **Open locked file**, **Lock group** / **Unlock group** (with a group picker when there are several), and **Copy Xray JSON**. The config menu has **Lock and Share**: password, note, allowed device IDs and expiry, saved as a `.v2box` file or copied.
- Android: **Network** page (Settings → Network → Network), from the Mac's Network settings: tunnel MTU, enforce routes, include local networks, XHTTP optimization, logging to file, and the **MTU optimizer** (optimize on connect, last result, Run MTU test). SOCKS/HTTP/LAN and the Clash port are left out (the phone tunnel has no local listeners), as are the MasterDNS sidecar fields and the macOS-only tunnel options.
- Core: `optimize_mtu` runs its requests without the core lock, so other calls and the UI no longer wait up to a minute behind it; **Optimize MTU on connect** after `mark_connected` does the same. On mobile the search goes direct instead of through the local HTTP port the phone tunnel does not have (every probe used to fail and the MTU dropped to 696).
- Core: the TUN MTU test no longer borrows the MasterDNS **Min upload / Max download MTU** fields as its search range. With their defaults it could never find more than 1020, even on a network that carries 1500; it now searches the whole 576–1500 range. When the test endpoint does not answer at all (offline), it reports `the MTU test endpoint did not answer` and keeps the MTU instead of dropping it to the minimum.
- macOS: **Run MTU test** and the LAN interface list on Network settings run off the main thread, so the window no longer freezes while they work; the button shows `…` while the test runs and the toast shows the new MTU.
- Core: new settings `per_app_packages` (Android package names, default `[]`) and `start_on_boot` (default `false`). `mobile_config` puts `per_app_packages` on the tun inbound as `include_package` / `exclude_package` for `per_app_mode` `include` / `exclude` and leaves out the Mac's process-name rules, which Android cannot match.
- Core: `.v2box` packages (`export_package` / `import_package`) are now zipped and unzipped in-process (`zip` crate plus a small ZipCrypto writer) instead of calling the system `zip` / `unzip` commands, so they work on Android. Archives stay readable by `unzip`, and password-protected ones use the same ZipCrypto scheme as before.
- Core: `logs` now reports `path`, `size` and `exists` for `core.log` when it shows `core.log` because the kind's own file is empty; the Mac Logs page showed **Missing** next to text in that case. On mobile, `mobile_config` sends the sing-box log to `core.log`.
- Core: new RPC `mobile_config` returns a ready sing-box `tun` config for the mobile apps (run in-process with libbox) without starting any process; configs that need a helper process (OpenVPN, DNSTT, MasterDNS, Ping tunnel, Naive, SSR) return `this config type is not supported on mobile yet`.
- Core: `v2core` now builds for Android (and is allowed on iOS) so the mobile apps can share it. On Android the macOS-only interface binding (`IP_BOUND_IF`) is skipped, and `native/core/src/android.rs` exports JNI entry points (`Java_app_v2open_core_V2Core_init` / `_call`) over the same RPC. macOS behaviour is unchanged.

## [1.4.0] - 2026-12-10

- Configs: each group header shows badges for the kinds of config in it (V2Ray, OpenVPN, WireGuard, NPV, SSH, DNSTT). A profile imported from a file has **Export original file: <name>** in its menu, which saves that file unchanged (RPC `save_profile_file`).
- OpenVPN: imported `.ovpn` profiles go to their own **OpenVPN** group instead of Local (existing ones are moved there on launch), and the row tag reads **OVPN**. A profile's menu and Share sheet have **Export .ovpn file**, which saves a standalone config other OpenVPN clients can import, with the saved login inline (RPC `export_ovpn`).
- Configs: the group **Share** button (was Export) opens a menu: copy the subscription link, copy all current config links (the last update for subscriptions), save them as a file, or export the original imported file (Clash YAML, `.ovpn`, `.npvt`, JSON, …) unchanged. Imported files are remembered per group (up to 20); locked groups cannot be shared until unlocked.
- Sheets (rename group, add config, …) no longer slide under the bottom tab bar: the tab bar hides while a sheet is open.
- QR scan with the camera no longer crashes the app: scanning now uses Vision on camera frames, asks for camera permission first, and the app has the camera entitlement.
- Settings: **Reset settings** and **Erase configs** now ask for confirmation before running.
- Routing: the route-order button is now **Reorder** / **Done** with clearer hint text and bigger ↑/↓ buttons; it is hidden when there is fewer than two rules.
- About: redesigned. One header card shows the app icon, version and build (click to copy), signing badge, **Check for updates** and **Copy versions** (now also includes the macOS version); engine versions and engine updates follow; the duplicate version plate is gone. Engine updates no longer block the UI.
- App tunnel: **site rules** for browsers (Safari, Chrome, Firefox, Edge, Brave, Arc, Opera, Vivaldi, …). Open the globe button on a browser in the per-app list and add domains or pasted links, each sent through the VPN or direct, matched as domain + subdomains, exact domain, or keyword. They override the browser's app-wide include/exclude. Saved as `per_app_domains` (kept in backups and exports) and built as sing-box rules that AND the browser's process with the domains; also applied when Xray is the engine, because sing-box fronts it.

### Fixed

- Per-app exclude/include had no effect on most apps: rules matched only the main executable name, but Chrome, Edge, Brave and Electron apps open their connections from `<Name> Helper` processes, and Safari from `com.apple.WebKit.Networking`. Rules now use `process_path_regex` on the executable, the app bundle (its path is saved as `per_app_paths`) and known helpers. Connecting with per-app rules skips the Packet Tunnel extension, which cannot tell apps apart, and per-app DNS rules no longer override `hosts` entries.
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

[Unreleased]: https://github.com/DinonowDev/v2open/compare/v1.10.4...HEAD
[1.10.4]: https://github.com/DinonowDev/v2open/compare/v1.10.3...v1.10.4
[1.10.3]: https://github.com/DinonowDev/v2open/compare/v1.10.2...v1.10.3
[1.10.2]: https://github.com/DinonowDev/v2open/compare/v1.10.1...v1.10.2
[1.10.1]: https://github.com/DinonowDev/v2open/compare/v1.10.0...v1.10.1
[1.10.0]: https://github.com/DinonowDev/v2open/compare/v1.9.0...v1.10.0
[1.9.0]: https://github.com/DinonowDev/v2open/compare/v1.8.0...v1.9.0
[1.8.0]: https://github.com/DinonowDev/v2open/compare/v1.7.0...v1.8.0
[1.7.0]: https://github.com/DinonowDev/v2open/compare/v1.6.0...v1.7.0
[1.6.0]: https://github.com/DinonowDev/v2open/compare/v1.5.2...v1.6.0
[1.5.2]: https://github.com/DinonowDev/v2open/compare/v1.5.1...v1.5.2
[1.5.1]: https://github.com/DinonowDev/v2open/compare/v1.5.0...v1.5.1
[1.5.0]: https://github.com/DinonowDev/v2open/compare/v1.4.0...v1.5.0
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
