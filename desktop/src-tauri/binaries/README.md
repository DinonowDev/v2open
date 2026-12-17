# Bundled engines (not in git)

`../../scripts/fetch-engines.sh <windows|linux>` downloads the official sing-box and Xray release
archives into this folder, plus the geo files from `binaries/macos/`. Tauri copies the folder into
the app as the `binaries/` resource; the app passes `binaries/sing-box(.exe)` to the core, which
finds `xray(.exe)` and `geoip.dat` / `geosite.dat` next to it.

| File | Windows | Linux |
| --- | --- | --- |
| sing-box | `sing-box.exe` | `sing-box` |
| xray | `xray.exe` | `xray` |
| geo | `geoip.dat`, `geosite.dat` | same |
