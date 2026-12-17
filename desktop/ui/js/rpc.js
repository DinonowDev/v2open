// The one bridge to the Rust core: `rpc(method, args)` → `{ok, data | error}` (docs/rpc.md).
// Outside Tauri (the page opened in a plain browser for layout work) a tiny in-memory mock answers.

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
  return mock(method, args);
}

/** Like rpc, but throws the core's error string. */
export async function call(method, args = {}) {
  const reply = await rpc(method, args);
  if (!reply || !reply.ok) throw new Error((reply && reply.error) || "internal error");
  return reply.data;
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

/** Called when the core changed outside the UI (tray menu, startup). */
export function onCoreChanged(handler) {
  if (inTauri && tauri.event) tauri.event.listen("core-changed", handler);
}

// --- Mock (browser preview only) ------------------------------------------------------------
const mockState = {
  settings: { language: "en", theme: "dark", mode: "proxy", selected_id: "p1" },
  groups: [
    { id: "g1", name: "Local", kind: "local", url: "", profiles: [
      { id: "p1", name: "Frankfurt VLESS Reality", protocol: "vless", address: "example.com", port: 443, ping: 84 },
      { id: "p2", name: "Amsterdam Trojan", protocol: "trojan", address: "example.com", port: 443, ping: 236 },
      { id: "p3", name: "Tokyo Hysteria2", protocol: "hysteria2", address: "example.com", port: 8443, ping: 0 },
    ] },
    { id: "g2", name: "My subscription", kind: "subscription", url: "https://example.com/sub", profiles: [
      { id: "p4", name: "Helsinki Shadowsocks", protocol: "shadowsocks", address: "example.com", port: 8388, ping: -1 },
    ] },
  ],
  runtime: { connected: false, phase: "idle", upload_speed: 0, download_speed: 0, connected_at: 0, profile_name: "", error: "" },
};

function mock(method, args) {
  const s = mockState;
  switch (method) {
    case "state": return { ok: true, data: s };
    case "runtime": case "tick":
      if (s.runtime.connected) { s.runtime.download_speed = Math.round(Math.random() * 3e6); s.runtime.upload_speed = Math.round(Math.random() * 4e5); }
      return { ok: true, data: method === "tick" ? s : s.runtime };
    case "traffic": return { ok: true, data: s.runtime };
    case "set": s.settings[args.key] = args.value; return { ok: true, data: s };
    case "select": s.settings.selected_id = args.id; return { ok: true, data: s };
    case "connect": Object.assign(s.runtime, { connected: true, phase: "connected", connected_at: Math.floor(Date.now() / 1000), profile_name: "Frankfurt VLESS Reality" }); return { ok: true, data: s };
    case "disconnect": Object.assign(s.runtime, { connected: false, phase: "idle", upload_speed: 0, download_speed: 0 }); return { ok: true, data: s };
    case "ping": s.groups.forEach(g => g.profiles.forEach(p => { p.ping = Math.random() < 0.2 ? 0 : 40 + Math.round(Math.random() * 400); })); return { ok: true, data: s };
    case "about": return { ok: true, data: { app_version: "1.9.0", sing_box: "1.14.4", xray: "26.10.21" } };
    case "import": case "update_group": case "delete": case "recover": return { ok: true, data: s };
    default: return { ok: false, error: "unknown method" };
  }
}
