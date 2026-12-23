# RPC reference

Swift calls Rust through `v2RPC(method:args:)` → `v2_call`. Arguments are a JSON object. Success:

```json
{ "ok": true, "data": { } }
```

Failure:

```json
{ "ok": false, "error": "human readable string" }
```

**Locking.** All methods share one `Core` behind a mutex. Methods that wait on the network are split so the mutex is *not* held while they wait (`Core::plan` → `Job::run` → `Core::finish`, in `native/core/src/app/offlock.rs`): `ping` (unless `throughput: true`), `update_group`, `update_geo_asset`, `update_all_geo_assets`, and the auto-update part of `tick`. `speed*` methods have their own unlocked path. Everything else runs under the lock, so keep new methods fast or split them the same way. Results and error strings are the same as before the split.

`data` for catalog-mutating methods is usually a full **state** snapshot (`settings`, `groups`, `routes`, `geo_assets`, `backups`, `runtime`). `Model.mergeState` / `refresh` apply it.

Do not rename or remove a method without a **MAJOR** version bump. Add new methods instead. Document every new method in this file in the same PR.

---

## Lifecycle and state

| Method | Args | Result |
| --- | --- | --- |
| `state` | `{}` | Full snapshot. Each group has `families` (distinct config kinds: `v2ray`, `openvpn`, `wireguard`, `npv`, `ssh`, `dnstt`), `source_file_count` and `usage` (see below); each profile has `family` and, when a file import added it, `source_file` (the file name) |
| `tick` | `{}` | Snapshot after traffic / due jobs. When sing-box dies by itself while connected and `auto_reconnect` is on (default), `tick` reconnects at once; a failed try leaves `runtime.phase` `reconnecting` and `runtime.error` `the tunnel stopped; reconnecting (n/5): <error>` until the next try (5, 10, 20, 40, 60 s later), and after 5 tries (or with `auto_reconnect` off) `runtime.phase` is `error` and `runtime.error` is `the tunnel stopped unexpectedly` (plus `: <last FATAL / exit line of core.log>` when there is one), or (macOS TUN) `another V2Open copy took over the tunnel` when `core.pid` now names another live sing-box (a second V2Open copy sharing the data folder connected); in that case it does not reconnect, even with the kill switch on |
| `runtime` | `{}` | Only the `runtime` object of `state` (connected, phase, speeds, totals, `connected_at`, …), after the same traffic read. Android polls it every second while connected and reads the full `state` every 30 s, so the poll does not serialize the whole library. |
| `set` | `{key, value}` | Writes `settings[key]`, saves library |
| `recover` | `{}` | `{proxy, kill_switch}`. macOS, Windows and Linux, run at launch: with no session connected, restores the system proxy from `proxy-backup.json` when nothing listens on `socks_port` / `http_port`, and removes the kill switch's block (macOS / Linux blackhole routes, the Windows Firewall rule `V2Open kill switch`) when the pid in `kill-switch.on` is gone (one admin / UAC / polkit prompt). Both stay as they are while the background agent's session runs. |
| `set_many` | `{values: {key: value, …}}` | Writes several settings with one library write (Android **Reset appearance**). Error: `missing values`. |
| `about` | `{}` | `app_version`, `sing_box`, `xray`, `engine`, `doq`, links |
| `reset` | `{}` | Settings → defaults, keep profiles |
| `erase` | `{}` | Wipe library |

**Group `usage`** (computed on every snapshot from the stored `subscription-userinfo` numbers `upload`, `download`, `total`, `expire`):

| Field | Meaning |
| --- | --- |
| `has_info` | `false` when the panel never sent any of the numbers (local groups too): hide the usage view |
| `upload`, `download`, `used` | bytes; `used = upload + download` |
| `total`, `remaining` | bytes; `total = 0` means unlimited (`remaining` is then 0) |
| `unlimited`, `exhausted` | `total == 0`; `used >= total` on a limited plan |
| `used_ratio` | `used / total`, clamped to 0…1 (0 when unlimited) |
| `expire`, `no_expiry`, `expired` | unix seconds; `expire == 0` means no expiry; `expired` when it is in the past |
| `seconds_left`, `days_left` | time to `expire`, never negative (0 with no expiry or when expired) |

`about.app_version` is `env!("CARGO_PKG_VERSION")` (the `native/core/Cargo.toml` version), which **must** match [`VERSION`](../VERSION).

---

## Catalog

| Method | Args | Result |
| --- | --- | --- |
| `import` | `{text?, data?, password?, group_id?, file_name?, replace?}` | Parse links / Clash / JSON / NPV Tunnel (`.npvt`, `.npvs`) into a group. `data` is base64 file bytes. Passphrase files return `password required` until `password` is set. A whole library (JSON with `format` `v2open` / `v2box` or a `groups` key) replaces every config, setting and route, so it returns `library import needs confirmation` until `replace: true` (both apps ask "Replace the current library…?" first; a link or another app could otherwise wipe the library). The result carries `insecure_url: true` when the text was a plain `http://` subscription (the apps warn). A restored library keeps this device's `lan_sharing`, `allow_insecure`, `allow_automation`, `send_hwid` and `hwid`, and drops `geo_assets` whose name is not a plain `.dat` / `.srs` file name. Both apps ask before importing a link opened from another app (not files or Share). An `http(s)://` link is an HTTP proxy only without a path and with a port or a user (`http://user:pass@host:3128`, imported as a config, not fetched); a web address such as `https://github.com/a/b` inside other text is skipped (`could not read that config` when nothing else is found). |
| `subscribe` | `{name, url}` | Fetch URL, import as a group |
| `save_profile` | `{profile}` | Create/update one profile object |
| `warp_create` | `{name?, license?, wow?}` | Registers a Cloudflare WARP account (two for `wow`), saves a `warp` profile; snapshot plus `created_id` |
| `warp_register` | `{id}` | Replaces the keys of a WARP profile with a newly registered account |

WARP keys are X25519 pairs made in Rust. `mobile_config` keeps WireGuard `amnezia` blocks (noise and full AmneziaWG): the phone's libbox is the same sing-box extended as the Mac.
| `warp_license` | `{id, license}` | Applies a WARP+ license to the account behind a WARP profile |
| `select` | `{id}` | `selected_id`. Only selects: the apps then call `connect` themselves when a tunnel is up (not Smart Connect) and the pick differs, to switch to it |
| `delete` | `{id}` | Delete profile or group (id) |
| `clear_group` | `{id}` | Remove the group and its profiles; ensures a local group exists for new imports. |
| `restore_group` | `{group}` | Re-insert a group snapshot (undo delete). |
| `update_group` | `{id}` | Refresh subscription from group URL. Configs still in the subscription keep their `id`, ping / speed results and lock (matched by link, then by protocol + address + port + name, so a rotated UUID keeps the id); `selected_id` survives, and when the selected config left the subscription the group's first config is selected instead of none. `profile-title` renames the group only if the user never renamed it. One library write per refresh |
| `rename_group` | `{id, name}` | Display name (local or custom label). Sets `custom_name: true` on the group, so later refreshes keep it |
| `set_group_url` | `{id, url}` | Subscription URL |
| `pin_group` | `{id, pinned}` | Pin |
| `lock_group` / `unlock_group` | `{id, password}` | Password gate |
| `profile_json` | `{id}` | Engine JSON for one profile |
| `xray_json` | `{id}` | Xray document for one profile |
| `export_group` | `{id}` | Share payload |
| `group_share` | `{id}` | `{url, links, count, files: [{index, name, binary}]}`; files are originals kept by `import` with `file_name`. Errors: `group not found`, `group is locked` |
| `save_profile_file` | `{id, path}` | Writes the file the profile was imported from (its `source_file`) unchanged. Errors: `path is required`, `profile not found`, `group is locked`, `file not found` |
| `save_group_file` | `{id, index, path}` | Writes the original imported file unchanged. Errors: `path is required`, `file not found`, `group not found`, `group is locked` |
| `export_ovpn` | `{id, path?}` | `{text, file_name, path}`: a standalone `.ovpn` for an OpenVPN profile (stored config, `# V2Open-Name:` hint, saved login as inline `<auth-user-pass>`); writes it when `path` is set. Errors: `profile not found`, `not an OpenVPN profile`, `group is locked`, `this OpenVPN profile has no config; import the .ovpn file again` |
| `export_package` | `{…}` | Catalog package. The `.v2box` zip is written in-process (no system `zip`); with a password of 4+ characters entries use ZipCrypto |
| `import_package` | `{text or path, password?}` | Inverse of export; unzipped in-process. Error: `wrong password or the archive is not a zip` |
| `share_locked` | `{id?, password}` | Sealed `.v2box` (vault magic `V2OPEN1`) |
| `seal` / `unseal` | `{password, …}` | Vault helpers |

---

## Connect

| Method | Args | Result |
| --- | --- | --- |
| `prepare` | `{id, smart?, group_id?, keep_alive?}` | Writes `config.json`; returns `path`, `socks_port`, `mtu`, `dns`, `engine`, `launch_core`, tunnel flags |
| `connect` | `{id, smart?, group_id?}` | Spawns engine in-process (dev / fallback). Stops the running engine first, then waits up to 3 s for SOCKS / HTTP / Clash API ports its own engine may still hold and stops a leftover V2Open sing-box (same binary path) holding one. A port another program keeps is swapped for the next free one for this connection only (settings stay): `runtime.moved_ports` is `[{key, from, to, program}]` (`key`: `socks_port`, `http_port` or `clash_port`; `program` may be empty), empty when nothing moved or not connected. `prepare` does the same for ports another program surely holds. Error `port already in use: <port>` or `port already in use: <port> (<program>)` only when no free port is found. sing-box errors come without ANSI colour codes. |
| `mobile_config` | `{id?, smart?, group_id?, xray_bin?, tools_dir?}` | Mobile apps: sing-box `tun` config as text for libbox (`config`), plus `profile_name`, `id`, `smart`, `engine` (`xray` or `sing-box`). With `xray_bin` (Android: the app's `libxray.so`) the core fronts every xray-capable profile with an `xray run` process like the Mac (local SOCKS on 18080+, `build_pipe` when xray owns routing) and adds the xray server addresses to the tun's `route_exclude_address`; the pids go to `xray.pids` and a later `mobile_config` kills any left over. Called while connected (a switch), it keeps the running tunnel's helpers until the new tunnel's `mark_connected` (or any `disconnect`) and starts the new xray on the other port range (18180+, then 18080+ again), so the old tunnel keeps working while the new config is planned. Up to 8 profiles are fronted; larger Smart sets are dialed by sing-box. Without `xray_bin` no processes are started. Local SOCKS/HTTP inbounds are left out. With `per_app_mode` `include` / `exclude` and a non-empty `per_app_packages`, the tun inbound gets `include_package` / `exclude_package` and no `process_name` rules. Browser site rules in `per_app_domains` (keyed by package name) become `package_name` route rules right after `sniff`; an excluded package with VPN or blocked sites leaves `exclude_package` and gets a `package_name → direct` rule after its sites. OpenVPN profiles become sing-box's userspace `openvpn-client` endpoint (libbox built `with_openvpn`; pushed routes ignored, `route_no_pull`), NaiveProxy a `naive` outbound (`with_naive_outbound`). SSR runs as the core's Rust bridge and DNSTT / MasterDNS / Ping tunnel as helpers from `tools_dir` (Android: the app's native library folder, `libdnstt.so`, `libmasterdns.so`, `libpingtunnel.so`); each becomes a local SOCKS profile, the addresses its helper dials go to `route_exclude_address`, and helper pids join `xray.pids`. Smart leaves out profiles whose helper is missing. Errors: `no profile`, `this config type is not supported on mobile yet` (subscription placeholders; DNSTT, MasterDNS, Ping tunnel without their helper in `tools_dir`), `<protocol> helper was not found in the app`, and the OpenVPN ones: `OpenVPN TAP (layer 2) configs are not supported`, `the OpenVPN config points to the file "<file>" for <directive>; …`, `OpenVPN PKCS#12 (.p12) configs are not supported on mobile; …`, `the OpenVPN config has no CA certificate`, `this static-key OpenVPN config has no ifconfig line`, `this OpenVPN server needs a username and password; …`, `this OpenVPN profile has no config; …` |
| `mark_connected` | `{id}` | Runtime connected after Packet Tunnel starts. Counts a connect in the server's quality history; after a `tunnel_dropped` reconnect it marks the try as worked (a drop within 2 min continues the streak). |
| `tunnel_dropped` | `{reason?}` → `{reconnect, try, max, delay_ms, smart, error}` | A tunnel that runs outside the core (Android's libbox) stopped without a Disconnect, or a reconnect try failed. With `auto_reconnect` on (default) the core keeps the Mac's schedule: `reconnect: true` with `delay_ms` 0 for try 1, then 5000, 10000, 20000, 40000; `runtime.phase` becomes `reconnecting` and `runtime.error` `the tunnel stopped; reconnecting (n/5)[: reason]`. After 5 tries, or with `auto_reconnect` off, `reconnect: false`, phase `error` and `error` `the tunnel stopped unexpectedly[: reason]`. A call while the tunnel was never up and no streak runs (a failed first connect) answers `reconnect: false` and changes nothing. `smart` says whether the dropped tunnel was Smart Connect. `disconnect` ends the streak. Stops the tunnel's helpers (xray, sidecars). |
| `tunnel_health` | `{}` → `{helpers_alive, dead}` | Whether every helper process of the phone's tunnel (xray, DNSTT, MasterDNS, ping tunnel) still runs; `dead` names the first that exited. Android checks it every 5 s and treats a dead helper as a drop. |
| `disconnect` | `{}` | Stop engine, sidecars, clear phase. macOS: deletes `core.hold` (which stops the TUN supervisor) only when `core.pid` names this core's sing-box or no live one, so it never stops another V2Open copy's tunnel |
| `reload_routing` | `{}` → state | Rebuild the running sing-box `config.json` from the current settings (App tunnel apps, site rules, mode, and the other sing-box-side routing) for the same profiles and make sing-box reload it in place (SIGHUP; in TUN mode through the root supervisor's `core.reload` flag, no admin prompt; Windows has no SIGHUP, so there it always answers `reload needs a reconnect`). Xray sidecars are kept, so routes applied inside a fronting Xray still need a reconnect. Runs outside the core lock. Errors: `not connected`; `reload needs a reconnect` (Packet Tunnel extension, no config built by this core, or a supervisor that did not pick up the flag within 3 s); sing-box `check` errors. |
| `ping` | `{id?, group_id?, throughput?}` | Latency (and optional throughput) on that profile, that group, or every config with no args (one call: Android's background auto-ping). Results are written to the library at most every 2 s (the rest on the next `state` / `runtime`), not once per config. |
| `pick_best` | `{}` | `{id}` of the lowest ping (respects settings). Probes every config like **Ping all**, outside the core lock, then selects the winner. With `smart_use_history` (default) each ping is weighed with the server's history first (see `quality`). Error: `no profile`. |
| `quality` | `{id}` → `{ok, fail, ema, last_ok, last_fail, connects, connect_fails, drops, seen, server, reliability}` | The connection history of the config's server (`server` = `protocol\|address\|port`; configs on one server share it, and it survives a subscription refresh that changes ids). `ok` / `fail` count answered and failed pings (halved past 40 samples so recent ones weigh more), `ema` is their moving average (ms), `connects` / `connect_fails` / `drops` count tunnel sessions of that config (not Smart Connect's pool). `reliability` is 0–100 or null with fewer than 3 samples: 60 % ping success, 40 % session success. Every `state` profile carries the same `reliability`. Smart Connect and `pick_best` sort by `ping × (1 + 2 × (1 − reliability))`. Kept in `quality.json`, written with the library; `erase` clears it. Error: `profile not found`. |
| `quality_reset` | `{}` → `{}` | Forgets every server's history. |
| `demand_action` | `{kind, ssid}` | `{enabled, action}`: what On Demand wants on this network. `kind` is `wifi`, `cellular`, `ethernet` or `other` ("" offline); `action` is `connect`, `disconnect`, `ignore` or null (On Demand off, offline, or no rule matches). The first matching line of `on_demand_text` wins; with no rules it is `connect`. Android calls it when the phone's network changes; the Mac watchdog uses the same rules. On Windows and Linux `tick` applies them from `runtime.net_kind` / `runtime.ssid`; the core reads the Wi-Fi name with `netsh wlan show interfaces` or `nmcli` / `iwgetid` (cached 10 s). |
| `traffic` | `{}` | `{connected, upload_speed, download_speed, upload_total, download_total}` of the running tunnel (bytes/s and bytes), without the rest of `state`. Android polls it every 2 s for the VPN notification. |
| `speed` | `{}` | Blocking speed probe |
| `speed_start` | `{}` | Start async probe (no Core lock for the whole run) |
| `speed_progress` | `{}` | Poll async probe |

On mobile (after `mobile_config` and `mark_connected`) the app's own traffic is already in the VPN and there is no local SOCKS/HTTP inbound: HTTP mode measures without a proxy and reports `vpn_active: true`.

Swift path: `prepare` → `TunnelManager.connect/reload` → `mark_connected`. If the extension is missing or start fails: `connect`.

Android path: `mobile_config` → libbox in `VpnService` → `mark_connected` (traffic comes from the Clash API, as on the Mac) → `disconnect` when the user stops the tunnel or it fails for good (it also stops the xray processes). When sing-box stops by itself or `tunnel_health` finds a dead helper, the service calls `tunnel_dropped` and, while it answers `reconnect: true`, waits `delay_ms` with the old tun still open and starts again with `mobile_config`; a failed try is reported with `tunnel_dropped` too.

`prepare` / connect may fail with a clear error when **WARP-after-config** is enabled but `warp_chain_id` is empty, invalid, or the same profile as the one being connected. WARP profiles without keys are registered lazily on prepare (including WARP hops inside a **chain** profile).

---

## Routing and geo

| Method | Args |
| --- | --- |
| `preset` | `{name}` — `global` / `iran` / `russia` / `white` / `black` |
| `save_route` | `{route}` |
| `delete_route` | `{id}` |
| `toggle_route` | `{id}` |
| `reorder_routes` | `{ids}` |
| `select_route_set` | `{id}` — load a named rule set into active routes |
| `create_route_set` | `{name}` — snapshot current routes as a new set |
| `duplicate_route_set` | `{id}` |
| `delete_route_set` | `{id}` — refuses when only one set remains |
| `rename_route_set` | `{id, name}` |
| `import_routes` | `{text, merge?}` — JSON rules, V2Box export, or Clash `rules:` / comma rules; `merge: true` appends |
| `export_routes` | — returns `{text}` |
| `engines_status` | `{}` — bundled vs active sing-box / Xray under Application Support |
| `engines_update` | `{target}` — `sing-box` (stock → `engines/sing-box-upstream`) or `xray` |
| `set_singbox_engine` | `{mode}` — `bundled` (default extended) or `upstream` (downloaded stock) |
| `add_geo_asset` | `{url or name}` |
| `update_geo_asset` | `{id}` |
| `delete_geo_asset` | `{id}` |
| `update_all_geo_assets` | `{}` |
| `import_geo_asset_file` | `{path}` |

---

## DNS, MTU, Xray

| Method | Args |
| --- | --- |
| `import_hosts` | `{text}` |
| `save_dns_item` | `{item}` |
| `delete_dns_item` | `{id}` |
| `set_active_dns` | `{id, role}` role = remote / domestic |
| `optimize_mtu` | `{}` → `{result: {mtu, payload}, state}`. Binary search for the largest POST body (456–1380 bytes) `speed_endpoint` answers; stores `mtu` = payload + 120 (576–1500) and `mtu_last_result`. `min_upload_mtu` / `max_download_mtu` are MasterDNS flags and do not limit it. Error `the MTU test endpoint did not answer` (MTU unchanged) when not even the smallest body got through. Runs without the core lock. Through the local HTTP inbound while connected on the Mac; direct on mobile (the app already uses the VPN). With `mtu_optimize_on_connect`, `mark_connected` runs the same search afterwards (tunnel mode, or always on mobile) and keeps the MTU if it gets no answer. |
| `scan_clean_ips` | `{count?, port?, timeout_ms?, ranges?, trace?, trace_port?, trace_host?, parallel?, keep?}` → `{results: [{ip, ms, colo}], tested, ok}`. Samples `count` (100, 1–2000) distinct IPv4 addresses from `ranges` (CIDR or bare addresses, one per line or comma separated; empty = Cloudflare's published ranges), each range in proportion to its size. Each gets two TCP connects on `port` (443; the faster counts, `timeout_ms` 1500, 200–5000) and, with `trace` (default), a plain HTTP `GET /cdn-cgi/trace` with `Host: trace_host` (`speed.cloudflare.com`) on `trace_port` (80) whose `colo=` line is required (an IP that answers TCP but is no working edge is left out). `parallel` (32, max 64) probes at once; the `keep` (20) fastest are returned. Probes leave a running tunnel like pings (physical interface on the Mac, `protect` on Android). Runs outside the core lock. Error: `no valid IPv4 range to scan`. |
| `clean_ip_apply` | `{id, ip}` → state. The config dials `ip`; when its address was a domain, that domain becomes the TLS `sni` (TLS / REALITY) and the `host` (ws, http, h2, httpupgrade, xhttp, splithttp, grpc) if those were empty, and the link is rebuilt. Errors: `invalid IP address`, `profile not found`, `remark already exists`. |
| `find_fragment` | `{id?, host?, port?, sni?, attempts?, timeout_ms?}` → `{baseline: {ok, tries, ms}, results: [{packets, length, interval, ok, tries, ms}], best, needed, sni}`. Sends a TLS 1.3 ClientHello (real X25519 key share) with the config's SNI to its server (`id`, else the selected config; or an explicit `host` / `port` / `sni`): once whole (`baseline`), then for each of 8 fragment candidates cut into pieces of `length` bytes with `interval` ms pauses, `attempts` (2, max 5) times each. A ServerHello or TLS alert counts as through; reset, EOF or silence (`timeout_ms` 4000) as stopped. `best` has the most answers, then the lowest average, or is null; `needed` is false when the plain hello always got through. Runs outside the core lock. Errors: `fragment needs a TCP config with TLS or REALITY`, `no server to test`, `profile not found`. |
| `fragment_apply` | `{packets, length, interval}` → state. Sets `fragment_enabled` and the three `fragment_*` values. Error: `invalid fragment value`. |
| `save_xray_advanced` | `{…}` Xray policy, observatory, probe fields, and optional `xray_noise_enabled` / `xray_noises` |
| `save_xray_balancer` | `{balancer}` |
| `delete_xray_balancer` | `{id}` |

---

## Notable settings (`set`)

These keys live in `settings` and are written with `set` `{key, value}` unless a dedicated RPC also accepts them (for example `save_xray_advanced`).

| Key | Default | Meaning |
| --- | --- | --- |
| `warp_chain` | `false` | After the selected proxy profile, exit through the WARP profile in `warp_chain_id` |
| `warp_chain_id` | `""` | Profile id of a `warp` config used for that chain |
| `xray_noise_enabled` | `false` | Attach Xray `freedom` UDP noise (WireGuard, Hysteria, QUIC/KCP) via `dialerProxy` |
| `xray_noises` | `[{type, packet, delay, apply_to}]` | Noise rows (`type`: `rand` / `str` / `hex` / `base64`; `apply_to`: `ip` / `ipv4` / `ipv6`) |
| `fragment_enabled` | `false` | TLS record split (sing-box route-options when not Xray-routed; Xray `freedom` fragment when Xray-routed) |
| `fragment_packets` | `tlshello` | Xray/sing-box fragment packet selector |
| `fragment_length` | `100-200` | Fragment length range |
| `fragment_interval` | `10-20` | Fragment interval / fallback delay |
| `auto_reconnect` | `true` | Reconnect a tunnel that stopped by itself (Mac: `tick`; Android: `tunnel_dropped`) |
| `smart_use_history` | `true` | Smart Connect and `pick_best` weigh pings with each server's quality history (`quality`) |

Full settings tables: [user-guide.md](user-guide.md) § Settings.

---

## Backup, logs, diagnostics

| Method | Args |
| --- | --- |
| `backup` | `{name?}` |
| `restore` | `{id}` |
| `delete_backup` | `{id}` |
| `rename_backup` | `{id, name}` |
| `export_backup` | `{id, path}` writes the backup item `{id, name, payload}` as JSON. Errors: `path is required`, `backup not found` |
| `import_backup` | `{path}` a backup item is added to `backups`; a bare payload (`{settings, groups, …}`) is restored at once and kept as a backup |
| `backup_payload` | `{}` → `{name, payload}`: the current backup without keeping it (Android's cloud folder writes it) |
| `restore_file` | `{path}` restores a backup item or bare payload without adding it to `backups`. Errors: `path is required`, `not a V2Open backup` |
| `logs` | `{kind?}` access / dns / error / sidecar (same reply as `sidecar_logs`). When the kind's file is empty it falls back to `core.log`, and `path` / `size` / `exists` then describe `core.log` |
| `clear_logs` | `{}` |
| `sidecar_logs` | `{}` `{text, path, lines, kind, exists}`: the last 200 lines of each bridge log under `bridges/`, then each `xray-<n>-<m>.log` next to the library (the xray that fronts the tunnel; the only sidecar on Android), each under a `----- name -----` line. `clear_logs` does not clear them |
| `diagnostics` | `{device?}` ifaces, tun, files, logging flag. Without `device` the core runs the Mac's ifconfig / scutil / netstat / route. The phone app passes `device` = `{network, interface, gateway, ssid, ifaces: [{name, kind?, ipv4, ipv6, up}], dns_servers: [..], routes: [".."], proxy: {host, port, pac}}` from Android's network APIs; the reply has the same keys either way |
| `processes` | `{}` `{names}` for per-app picker |
| `clash_status` | `{}` |
| `clash_select` | `{group, name}` |
| `clash_close` | `{id}` |
| `clash_delay` | `{name}` |

The four `clash_*` methods talk to the running core's Clash API (`clash_port`, with the local secret as a Bearer token, see below) without holding the core lock (see `app/offlock.rs`). `clash_close` with an empty `id` closes all; `clash_delay` probes `probe_url`; `clash_select` and `clash_close` answer with the new `clash_status`. Errors: `missing proxy name`.

---

## Implementing a new method

1. Add an arm in `Core::dispatch` in `native/core/src/app.rs` (or the area module under `app/`). If it waits on the network or a slow process, split it in `app/offlock.rs` (`plan` / `Job::run` / `finish`) so it does not hold the core lock, and extend `tests/ffi_lock_release.rs`.
2. Return `Ok(value)` or `Err(string)` — never panic across FFI.
3. Add a Swift call site through `Model.call` / `invoke`, not a second ABI.
4. Document the method in **this file**.
5. Add/adjust a Rust test if the method is pure (parse/build).
6. If the method is user-visible, add locales, [user-guide.md](user-guide.md), and a `CHANGELOG.md` line.
7. MINOR version bump when it ships (see [versioning.md](versioning.md)).

## Local listener secret

Every listener the tunnel opens on `127.0.0.1` is protected with a random secret kept in `local.secret` (mode 0600) in the data folder (`src/local_auth.rs`): the sing-box Clash API (`secret`, sent as `Authorization: Bearer …`), the xray front and the Naive / OpenVPN helper SOCKS / mixed inbounds (user `v2open`, password = secret), and the SSR and race SOCKS servers in the core. On a phone every app shares loopback; without it any app could read the user's connections, switch the route to `direct`, or proxy through the user's server around the per-app rules. The DNSTT, MasterDNS and ping-tunnel helper binaries take no credentials; their ports are random (`free_port`). The user-facing Mac SOCKS / HTTP inbounds (`socks_port`, `http_port`) are unchanged.

## Panics

`v2_call` catches a panic in the core and answers `{"ok": false, "error": "internal error"}` instead of aborting the app (and the VPN); a poisoned core lock is reused.

## Windows and Linux (desktop)

The same RPCs run on the Tauri desktop app; `desktop_os.rs` supplies the OS parts:

- **TUN** (`connect` with `mode` `tun`): the core writes a fresh token to `core.hold` and starts sing-box elevated through a supervisor that stops it when the app exits or the hold no longer holds the token, so `disconnect` and reconnects need no second prompt. Windows: a hidden PowerShell script (`tun.ps1`, `desktop_os::ps_supervisor_script`) started through **one UAC prompt per connect** (`ShellExecuteEx` verb `runas`; no prompt when the app already runs as administrator). Linux: the Mac's supervised bash script through `pkexec` (one polkit prompt per connect) or directly as root. Errors: `VPN permission was denied` (UAC / polkit prompt cancelled), `tun mode needs administrator rights` (Windows could not elevate at all), `tun mode needs root (install polkit/pkexec or run as root)` (Linux without polkit), else sing-box's last log line.
- **System proxy** (`proxy` mode): Windows `HKCU\…\Internet Settings` plus a WinINet refresh (`InternetSetOptionW`, `SETTINGS_CHANGED` + `REFRESH`), so running browsers switch at once; Linux GNOME (`gsettings`) and, when `XDG_CURRENT_DESKTOP` is KDE, Plasma's `kioslaverc` (`kwriteconfig6`, else `kwriteconfig5`; `ProxyType=1`, `httpProxy` / `httpsProxy` / `socksProxy` / `NoProxyFor`, then the `org.kde.KIO.Scheduler.reparseSlaveConfiguration` D-Bus signal). The old values go to `proxy-backup.json` and come back on `disconnect` / `recover`.
- **Kill switch** (`kill_switch`): as on the Mac, TUN mode gets sing-box `strict_route`, and when the tunnel dies and the automatic restart fails (`phase` `killswitch`) the core blocks traffic: Linux blackhole routes `0.0.0.0/1`, `128.0.0.0/1`, `2000::/3` (pkexec), Windows a Firewall block rule `V2Open kill switch` for public addresses (UAC); the LAN stays reachable. This applies in proxy mode too, like the Mac. `disconnect`, the next `connect` and `recover` remove it.
- **Probes**: pings (`ping_profiles`, `ping_race`, Smart, quality history), `clean_ip_scan`, `fragment_find` and OpenVPN handshake probes are pinned to the physical NIC so they are not measured through the tunnel: Linux `SO_BINDTODEVICE` on the lowest-metric non-tunnel default route (falls back to the NIC's IPv4 source address on `EPERM`, then unbound); Windows `IP_UNICAST_IF` / `IPV6_UNICAST_IF` on the lowest-metric non-tunnel adapter with a default route (Wintun, WireGuard, TAP and 172.19.0.x / 198.18.x addresses are skipped). Windows ICMP uses `IcmpSendEcho2Ex` from the NIC's address.
- **OpenVPN**: there is no `openvpn` binary on Windows / Linux; profiles become sing-box's userspace `openvpn-client` endpoint (the extended build, like Android), in proxy and TUN mode, with the same OpenVPN error strings as `mobile_config`.
- **Sidecars**: DNSTT, MasterDNS and NaiveProxy run as hidden child processes (`dnstt.exe`, … next to `sing-box(.exe)`). Ping tunnel: Linux runs the patched build with `-nopriv` (unprivileged ICMP, `ping_group_range`) unless the app is root; Windows needs the app started as administrator, else `ping tunnel needs administrator rights on Windows`.
- Every child process (engines, sidecars, `sing-box check` / `version`, diagnostics) is started without a console window (`platform::cmd` / `platform::quiet`).

## Root helper scripts (macOS)

The ping tunnel, the tun supervisor and OpenVPN start as root through a generated bash script (`platform::bash_detach_script`, `bash_supervised_script`, `sidecar::openvpn_script`). Every path and profile value in them is quoted with `platform::sh_quote` (single quotes); never use Rust `{:?}`, which produces a double-quoted string in which bash still expands `$(…)`.

## Root commands (macOS)

Every root action of the core (TUN supervisor start, `kill` of a stuck tunnel, kill-switch routes, ping tunnel and OpenVPN start/stop) goes through `src/elevate.rs`: the first one of a run starts a root helper with **one** admin prompt, the rest reuse it until the app quits. Requests are files in `$TMPDIR/v2open-root-<pid>/` signed with a per-run secret (SHA-256 over secret, sequence number and command hash); answers are written to its root-owned `out/`. Errors: `admin permission was denied` (prompt cancelled; `connect` still reports `VPN permission was denied`, the ping tunnel `ping tunnel permission was denied`, OpenVPN `OpenVPN permission was denied`), `the admin helper stopped`, `the admin helper did not answer`.

Each TUN start writes its own token into `core.hold`; the supervisor keeps sing-box running only while the hold holds that token, and on exit removes the hold and `core.pid` only when they are still its own (a reconnect's new start is left alone).

