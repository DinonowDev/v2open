// The one bridge to the Rust core: `rpc(method, args)` → `{ok, data | error}` (docs/rpc.md), plus a
// few desktop commands of the Tauri shell (file dialog, QR, tray labels, updater, autostart).
// Outside Tauri (the page opened in a plain browser for layout work) an in-memory mock answers.

const tauri = window.__TAURI__;

export const inTauri = Boolean(tauri && tauri.core);

export async function rpc(method, args = {}) {
  if (inTauri) {
    try {
      return await tauri.core.invoke("rpc", { method, args });
    } catch (err) {
      return { ok: false, error: String(err) };
    }
  }
  await new Promise(r => setTimeout(r, MOCK_DELAY[method] || 0));
  return mock(method, args);
}

/** Like rpc, but throws the core's error string. */
export async function call(method, args = {}) {
  const reply = await rpc(method, args);
  if (!reply || !reply.ok) throw new Error((reply && reply.error) || "internal error");
  return reply.data;
}

/** A desktop shell command (src-tauri). Throws its error string. In a browser: `mockNative`. */
export async function native(command, args = {}) {
  if (inTauri) {
    try {
      return await tauri.core.invoke(command, args);
    } catch (err) {
      throw new Error(typeof err === "string" ? err : (err && err.message) || String(err));
    }
  }
  return mockNative(command, args);
}

export async function platform() {
  if (inTauri) {
    try { return await tauri.core.invoke("platform"); } catch { /* fall through */ }
  }
  return { os: "browser", arch: "", shell_version: "dev", data_dir: "", engine: "", engine_found: false };
}

export async function readClipboard() {
  if (inTauri) {
    try { return await tauri.core.invoke("plugin:clipboard-manager|read_text"); } catch { /* fall through */ }
  }
  try { return await navigator.clipboard.readText(); } catch { return ""; }
}

export async function writeClipboard(text) {
  if (inTauri) {
    try { await tauri.core.invoke("plugin:clipboard-manager|write_text", { text }); return true; } catch { /* fall through */ }
  }
  try { await navigator.clipboard.writeText(text); return true; } catch { return false; }
}

/** Subscribe to a Tauri event (`core-changed`, `core-tick`, `update-progress`, `tauri://drag-drop`, …). */
export function listen(event, handler) {
  if (inTauri && tauri.event) tauri.event.listen(event, e => handler(e.payload));
}

/** Called when the core changed outside the UI (tray menu, startup, monitor). */
export function onCoreChanged(handler) {
  listen("core-changed", handler);
}

// --- Mock (browser preview only) ------------------------------------------------------------
const MOCK_DELAY = { scan_clean_ips: 900, find_fragment: 900, ping: 500, speed_start: 50 };

const mockState = {
  settings: {
    language: new URLSearchParams(location.search).get("lang") || "en",
    theme: new URLSearchParams(location.search).get("theme") || "dark",
    mode: "proxy", selected_id: "p1",
    auto_reconnect: true, smart_use_history: true, smart_connect: false, kill_switch: false,
    routing_enabled: true, domain_strategy: "AsIs", fragment_enabled: false,
    fragment_packets: "tlshello", fragment_length: "100-200", fragment_interval: "10-20",
    active_route_set_id: "rs1", remote_dns: "https://1.1.1.1/dns-query", domestic_dns: "223.5.5.5",
    remote_dns_id: "d1", domestic_dns_id: "d2", enabledDnsServer: "d1",
    dns_items: [
      { id: "d1", name: "Cloudflare", type: "https", server: "1.1.1.1", path: "/dns-query", addresses: [], enabled: true, role: "remote" },
      { id: "d2", name: "AliDNS", type: "udp", server: "223.5.5.5", path: "", addresses: [], enabled: true, role: "domestic" },
    ],
    hosts: { "example.com": "93.184.216.34" },
  },
  groups: [
    { id: "g1", name: "Local", kind: "local", url: "", profiles: [
      { id: "p1", remark: "Frankfurt VLESS Reality", protocol: "vless", address: "example.com", port: 443, ping: 84, reliability: 96 },
      { id: "p2", remark: "Amsterdam Trojan", protocol: "trojan", address: "example.com", port: 443, ping: 236, reliability: 61 },
      { id: "p3", remark: "Tokyo Hysteria2", protocol: "hysteria2", address: "example.com", port: 8443, ping: 0, reliability: null },
    ] },
    { id: "g2", name: "My subscription", kind: "subscription", url: "https://example.com/sub", profiles: [
      { id: "p4", remark: "Helsinki Shadowsocks", protocol: "shadowsocks", address: "example.com", port: 8388, ping: -1, reliability: 22 },
    ] },
  ],
  routes: [
    { id: "r1", remark: "Iran direct", behavior: "direct", domains: ["geosite:ir", "domain:ir"], ips: ["geoip:ir"], enabled: true, port: "", network: "", protocol: "" },
    { id: "r2", remark: "Block ads", behavior: "block", domains: ["geosite:category-ads-all"], ips: [], enabled: true, port: "", network: "", protocol: "" },
    { id: "r3", remark: "Google via proxy", behavior: "proxy", domains: ["geosite:google"], ips: [], enabled: false, port: "", network: "", protocol: "" },
  ],
  route_sets: [{ id: "rs1", name: "Default", rule_count: 3 }, { id: "rs2", name: "Travel", rule_count: 1 }],
  runtime: { connected: false, phase: "idle", upload_speed: 0, download_speed: 0, connected_at: 0, profile_name: "", error: "", network: "ethernet", config_path: "/home/user/.local/share/V2Open/config.json", log_path: "/home/user/.local/share/V2Open/core.log" },
};
let mockSpeed = null;

// Page modules add their own mock answers (browser preview only): `registerMock((method, args,
// state) => reply | undefined)`. The first handler that answers wins, before the built-in cases.
const extraMocks = [];
export function registerMock(handler) { extraMocks.push(handler); }

function ok(data) { return { ok: true, data }; }
function profileById(id) { return mockState.groups.flatMap(g => g.profiles).find(p => p.id === id); }

function mock(method, args) {
  const s = mockState;
  for (const handler of extraMocks) {
    const reply = handler(method, args, s);
    if (reply !== undefined) return reply;
  }
  switch (method) {
    case "state": return ok(s);
    case "runtime": case "tick":
      if (s.runtime.connected) {
        s.runtime.download_speed = Math.round(Math.random() * 3e6); s.runtime.upload_speed = Math.round(Math.random() * 4e5);
        s.runtime.download_total = (s.runtime.download_total || 184e6) + s.runtime.download_speed;
        s.runtime.upload_total = (s.runtime.upload_total || 21e6) + s.runtime.upload_speed;
        s.runtime.memory = 38e6;
      }
      return ok(method === "tick" ? s : s.runtime);
    case "traffic": return ok(s.runtime);
    case "set": s.settings[args.key] = args.value; return ok(s);
    case "set_many": Object.assign(s.settings, args.values || {}); return ok(s);
    case "select": s.settings.selected_id = args.id; return ok(s);
    case "connect": Object.assign(s.runtime, { connected: true, phase: "connected", connected_at: Math.floor(Date.now() / 1000), profile_name: profileById(s.settings.selected_id)?.remark || "" }); return ok(s);
    case "disconnect": Object.assign(s.runtime, { connected: false, phase: "idle", upload_speed: 0, download_speed: 0 }); return ok(s);
    case "ping": s.groups.forEach(g => g.profiles.forEach(p => { p.ping = Math.random() < 0.2 ? 0 : 40 + Math.round(Math.random() * 400); })); return ok(s);
    case "about": return ok({ app_version: "1.9.0", sing_box: "1.14.4", xray: "26.10.21" });
    case "import": case "update_group": case "delete": case "recover": case "unseal": return ok(s);
    case "scan_clean_ips": {
      const results = Array.from({ length: 8 }, (_, i) => ({ ip: `104.16.${20 + i * 7}.${11 + i * 13}`, ms: 38 + i * 17, colo: ["FRA", "AMS", "IST", "DXB"][i % 4] }));
      return ok({ results, tested: args.count || 100, ok: 41 });
    }
    case "clean_ip_apply": { const p = profileById(args.id); if (p) p.address = args.ip; return ok(s); }
    case "find_fragment": {
      const results = [["tlshello", "10-20", "10-20"], ["tlshello", "100-200", "10-20"], ["1-3", "1-5", "1-2"], ["tlshello", "5-10", "5-10"]]
        .map(([packets, length, interval], i) => ({ packets, length, interval, ok: i === 1 ? 2 : i % 2, tries: 2, ms: i === 1 ? 182 : (i % 2 ? 340 : 0) }));
      return ok({ baseline: { ok: 0, tries: 2, ms: 0 }, results, best: results[1], needed: true, sni: "example.com" });
    }
    case "fragment_apply": Object.assign(s.settings, { fragment_enabled: true, fragment_packets: args.packets, fragment_length: args.length, fragment_interval: args.interval }); return ok(s);
    case "speed_start": mockSpeed = Date.now(); return ok({});
    case "speed_progress": {
      const t = (Date.now() - (mockSpeed || Date.now())) / 1000;
      if (t < 1) return ok({ running: true, phase: "ping", icmp_ms: 42, tcp_ms: 51, jitter_ms: 4 });
      if (t < 4) return ok({ running: true, phase: "download", live_bps: Math.round(5e6 + Math.random() * 2e6), icmp_ms: 42, tcp_ms: 51, jitter_ms: 4 });
      if (t < 6) return ok({ running: true, phase: "upload", download_bps: 6100000, live_bps: Math.round(1.2e6 + Math.random() * 3e5), icmp_ms: 42, tcp_ms: 51, jitter_ms: 4 });
      return ok({ running: false, phase: "done", download_bps: 6100000, upload_bps: 1310000, icmp_ms: 42, tcp_ms: 51, jitter_ms: 4, exit_ip: "203.0.113.7", exit_country: "Germany", country_code: "DE", vpn_active: s.runtime.connected });
    }
    case "toggle_route": { const r = s.routes.find(r => r.id === args.id); if (r) r.enabled = args.enabled ?? !r.enabled; return ok(s); }
    case "reorder_routes": s.routes = args.ids.map(id => s.routes.find(r => r.id === id)); return ok(s);
    case "save_route": {
      const route = { ...args.route };
      if (!route.id) { route.id = "r" + Date.now(); s.routes.push(route); } else s.routes = s.routes.map(r => r.id === route.id ? route : r);
      return ok(s);
    }
    case "delete_route": s.routes = s.routes.filter(r => r.id !== args.id); return ok(s);
    case "select_route_set": s.settings.active_route_set_id = args.id; return ok(s);
    case "create_route_set": { const id = "rs" + Date.now(); s.route_sets.push({ id, name: args.name, rule_count: s.routes.length }); s.settings.active_route_set_id = id; return ok(s); }
    case "duplicate_route_set": { const src = s.route_sets.find(r => r.id === args.id); const id = "rs" + Date.now(); s.route_sets.push({ ...src, id, name: src.name + " 2" }); s.settings.active_route_set_id = id; return ok(s); }
    case "rename_route_set": s.route_sets.forEach(r => { if (r.id === args.id) r.name = args.name; }); return ok(s);
    case "delete_route_set": s.route_sets = s.route_sets.filter(r => r.id !== args.id); s.settings.active_route_set_id = s.route_sets[0].id; return ok(s);
    case "preset": case "import_routes": return ok(s);
    case "export_routes": return ok({ text: JSON.stringify(s.routes) });
    case "set_active_dns": {
      const key = args.role === "domestic" ? "domestic_dns_id" : args.role === "enabled" ? "enabledDnsServer" : "remote_dns_id";
      s.settings[key] = args.id; return ok(s);
    }
    case "save_dns_item": {
      const items = s.settings.dns_items;
      const i = items.findIndex(d => d.id === args.id);
      if (i >= 0) items[i] = { ...args }; else items.push({ ...args });
      return ok(s);
    }
    case "delete_dns_item": s.settings.dns_items = s.settings.dns_items.filter(d => d.id !== args.id); return ok(s);
    case "import_hosts": return ok(s);
    default: return { ok: false, error: "unknown method" };
  }
}

let mockAutostart = false;
function mockNative(command, args) {
  switch (command) {
    case "autostart_get": return mockAutostart;
    case "autostart_set": mockAutostart = Boolean(args.on); return mockAutostart;
    case "set_tray_labels": return null;
    case "pick_file": return null;
    case "save_file": return null;
    case "save_text_file": {
      const a = document.createElement("a");
      a.href = URL.createObjectURL(new Blob([args.text], { type: "text/plain" }));
      a.download = args.name;
      a.click();
      return args.name;
    }
    case "check_update":
      return { current: "1.9.0 (17)", latest: "1.10.0", newer: new URLSearchParams(location.search).has("update"), notes: "", page: "https://github.com/DinonowDev/v2open/releases/latest", asset_name: "V2Open-1.10.0-linux-x64.AppImage", asset_url: "https://github.com/DinonowDev/v2open/releases/download/v1.10.0/V2Open-1.10.0-linux-x64.AppImage", sha256: "" };
    case "download_update": throw new Error("update download failed");
    case "open_release_page": window.open(args.url, "_blank"); return null;
    case "read_import_file": throw new Error("unsupported file");
    default: throw new Error("unknown command");
  }
}
