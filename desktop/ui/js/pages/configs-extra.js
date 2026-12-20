// Configs page helpers: sort (Mac Shared/ProfileSort.swift), subscription usage card
// (SubscriptionUsageView.swift), share / QR / lock sheets (ShareKit.swift), the undo toast, and the
// config editor (Editor/EditorView.swift; Android EditorScreen.kt).
import { rpc, native, inTauri, writeClipboard, registerMock } from "../rpc.js";
import { t } from "../i18n.js";
import {
  app, $page, esc, icons, toast, settings, refreshState, render, pop, subHeader, sectionTitle, field, selectEl,
  bindCommon, sheet, askText,
} from "../core.js";

// --- sort ------------------------------------------------------------------------------------
export const SORT_MODES = ["default", "name", "ping", "download", "upload", "time"];
export const sortLabel = mode => t({ name: "sortName", ping: "sortPing", download: "sortDownload", upload: "sortUpload", time: "sortTime" }[mode] || "sortDefault");

/** Stable sort like `ProfileSort.sorted`: ties keep the library order. */
export function sortProfiles(list, mode) {
  const n = v => Number(v) || 0;
  const keyed = list.map((p, i) => ({ p, i }));
  const cmp = {
    name: (a, b) => String(a.p.remark || "").localeCompare(String(b.p.remark || "")),
    ping: (a, b) => (n(a.p.ping) > 0 ? n(a.p.ping) : Infinity) - (n(b.p.ping) > 0 ? n(b.p.ping) : Infinity),
    download: (a, b) => n(b.p.download_bps) - n(a.p.download_bps),
    upload: (a, b) => n(b.p.upload_bps) - n(a.p.upload_bps),
    time: (a, b) => n(b.p.created_at) - n(a.p.created_at),
  }[mode];
  if (!cmp) return list;
  return keyed.sort((a, b) => cmp(a, b) || a.i - b.i).map(x => x.p);
}

export function formatBytes(bytes) {
  const b = Number(bytes) || 0;
  const units = ["B", "KB", "MB", "GB", "TB"];
  let v = b, u = 0;
  while (v >= 1024 && u < units.length - 1) { v /= 1024; u++; }
  return `${u === 0 ? v : v.toFixed(v >= 100 ? 0 : 1)} ${units[u]}`;
}

// --- subscription usage (core `group.usage`) ---------------------------------------------------
export function usageCard(group) {
  const u = group.usage;
  if (!u || !u.has_info) return "";
  const total = Number(u.total) || 0;
  const unlimited = u.unlimited ?? total === 0;
  const ratio = unlimited ? 1 : (total === 0 || u.exhausted ? 0 : Math.min(1, Math.max(0, (Number(u.remaining) || 0) / total)));
  const days = Math.max(0, Number(u.days_left) || 0);
  const noExpiry = u.no_expiry ?? true;
  const dataLevel = unlimited ? "ok" : (u.exhausted || ratio < 0.1 ? "bad" : ratio < 0.25 ? "warn" : "ok");
  const timeLevel = noExpiry ? "ok" : (u.expired || days < 3 ? "bad" : days < 7 ? "warn" : "ok");
  const dataHead = unlimited ? t("usageUnlimited") : u.exhausted ? t("usageExhausted") : `${formatBytes(u.remaining)} ${t("usageLeft")}`;
  const dataDetail = unlimited ? `${formatBytes(u.used)} ${t("usageUsed")}` : `${formatBytes(u.used)} / ${formatBytes(total)} ${t("usageUsed")}`;
  const timeHead = noExpiry ? t("usageNoExpiry") : u.expired ? t("expired") : days === 0 ? t("expiresToday") : `${days} ${t("daysLeft")}`;
  const timeDetail = !noExpiry && Number(u.expire) ? new Date(Number(u.expire) * 1000).toLocaleDateString() : "";
  const timeRatio = noExpiry ? 1 : Math.min(1, days / 30);
  const ring = (r, level) => `<span class="usage-ring ${level}" style="--p:${Math.round(r * 100)}"><span>${Math.round(r * 100)}%</span></span>`;
  return `<div class="usage-card">
    <div class="usage-half">${ring(ratio, dataLevel)}<div><div class="usage-head">${esc(dataHead)}</div><div class="usage-detail" dir="auto">${esc(dataDetail)}</div></div></div>
    <div class="usage-half">${ring(timeRatio, timeLevel)}<div><div class="usage-head">${esc(timeHead)}</div><div class="usage-detail">${esc(timeDetail)}</div></div></div>
  </div>`;
}

// --- undo toast (Mac `showToast(…, action:)`) ------------------------------------------------
const $toast = document.getElementById("toast");
let undoTimer = 0;
export function toastUndo(text, onUndo) {
  $toast.innerHTML = `<span>${esc(text)}</span><button class="toast-act">${esc(t("undo"))}</button>`;
  $toast.className = "toast has-act";
  $toast.hidden = false;
  clearTimeout(undoTimer);
  $toast.querySelector(".toast-act").onclick = () => { $toast.hidden = true; onUndo(); };
  undoTimer = setTimeout(() => { $toast.hidden = true; }, 6000);
}

// --- share / QR / lock -----------------------------------------------------------------------
export async function copyText(text, okKey = "copied") {
  if (!text) return toast(t("failed"), "warning");
  if (await writeClipboard(text)) toast(t(okKey)); else toast(t("failed"), "error");
}

export async function showQr(title, link) {
  if (!link) return toast(t("failed"), "warning");
  let svg = "";
  try { svg = inTauri ? await native("qr_svg", { text: link }) : ""; } catch (err) { return toast(err.message, "error"); }
  const r = await sheet({
    title,
    body: `<div class="qr-box">${svg || `<div class="qr-fallback">QR</div>`}</div><p class="caption qr-link" dir="ltr">${esc(link)}</p>`,
    actions: [{ id: "cancel", label: t("cancel"), quiet: true }, { id: "copy", label: t("copyLink"), primary: true }],
  });
  if (r?.action === "copy") copyText(link);
}

/** Save dialog, then `method` writes the file at the chosen path (export_ovpn, save_profile_file, …). */
export async function saveVia(name, method, args) {
  let path = null;
  try { path = await native("save_file", { name }); } catch (err) { return toast(err.message, "error"); }
  if (!path) return;
  const reply = await rpc(method, { ...args, path });
  if (!reply.ok) toast(reply.error, "error"); else toast(t("saved"));
}

/** Lock and Share: a password-sealed `.v2box` of one config or group (`share_locked`). */
export async function lockShare(args, name) {
  const password = await askText(t("lockShare"), { subtitle: t("filePasswordHint"), secure: true, placeholder: "••••••••", okLabel: t("lock") });
  if (!password) return;
  if (password.length < 4) return toast(t("failed"), "warning");
  await saveVia(`${(name || "V2Open").replace(/[\\/:*?"<>|]/g, "_")}.v2box`, "share_locked", { ...args, password });
}

/** Group share: subscription URL, all links, original files (Mac `groupShareMenu`). */
export async function shareGroup(group) {
  const reply = await rpc("group_share", { id: group.id });
  if (!reply.ok) return toast(reply.error, "error");
  const d = reply.data || {};
  const options = [];
  if (d.url) options.push(["url", t("copySubscriptionLink")]);
  if (d.count) options.push(["links", t("copyAllLinks")], ["export", t("exportGroup")]);
  (d.files || []).forEach(f => options.push([`file:${f.index}`, `${t("exportOriginalFile")}: ${f.name}`]));
  options.push(["lock", t("lockShare")]);
  const pick = await chooseSheetLocal(t("shareGroup"), options);
  if (pick === "url") return copyText(d.url);
  if (pick === "links") return copyText(d.links);
  if (pick === "export") return saveVia(`${group.name || "configs"}.txt`, "export_group", { id: group.id });
  if (pick === "lock") return lockShare({ group_id: group.id }, group.name);
  if (pick?.startsWith("file:")) {
    const f = (d.files || []).find(x => `file:${x.index}` === pick);
    return saveVia(f.name, "save_group_file", { id: group.id, index: f.index });
  }
}

async function chooseSheetLocal(title, options) {
  const r = await sheet({ title, stack: true, actions: [...options.map(([id, label]) => ({ id, label })), { id: "", label: t("cancel"), quiet: true }] });
  return r?.action || null;
}

// --- editor ----------------------------------------------------------------------------------
const PROTOCOLS = [["vless", "VLESS"], ["vmess", "VMess"], ["trojan", "Trojan"], ["shadowsocks", "SS"], ["shadowsocksr", "SSR"],
  ["hysteria2", "Hy2"], ["hysteria", "Hy1"], ["tuic", "TUIC"], ["anytls", "AnyTLS"], ["naive", "Naive"], ["warp", "WARP"],
  ["chain", "Chain"], ["wireguard", "WG"], ["ssh", "SSH"], ["socks", "SOCKS"], ["http", "HTTP"], ["dnstt", "DNSTT"],
  ["masterdns", "MDNS"], ["ping", "Ping"]];
const HOP_PROTOCOLS = ["vless", "vmess", "trojan", "shadowsocks", "tuic", "anytls", "naive", "hysteria2", "hysteria", "wireguard", "warp", "socks", "http", "ssh"];
const NETWORKS = ["tcp", "ws", "grpc", "h2", "httpupgrade", "xhttp", "quic"];
const CREDENTIAL = new Set(["vless", "vmess", "trojan", "shadowsocks", "shadowsocksr", "hysteria2", "hysteria", "tuic", "anytls", "naive", "ssh", "socks", "http", "ping", "dnstt", "masterdns", "wireguard", "warp", "chain", "openvpn"]);
const PASSWORD = new Set(["trojan", "shadowsocks", "hysteria2", "hysteria", "ssh", "socks", "http", "ping", "tuic", "anytls", "naive", "openvpn"]);
const AWG = ["jc", "jmin", "jmax", "s1", "s2", "s3", "s4", "h1", "h2", "h3", "h4"];
const truthy = v => v === true || (typeof v === "number" && v !== 0) || ["1", "true", "yes", "on"].includes(String(v ?? "").toLowerCase());

let draft = null;

/** Opens the editor on a profile (`data` + id), or on the Mac's manual defaults. */
export function openEditor(profile) {
  draft = profile
    ? { ...(profile.data || profile), id: profile.id }
    : { protocol: "vless", remark: "", address: "", port: 443, uuid: "", network: "tcp", tls: "reality", encryption: "none" };
  app.stack.push({ page: "editor", params: {} });
  $page.scrollTop = 0;
  render({ force: true });
}

export function resetEditor() { draft = null; }

const str = k => (draft[k] == null ? "" : String(draft[k]));
const ed = (k, title, opts = {}) => field(`ed_${k}`, title, str(k), { latin: opts.latin !== false, type: opts.secure ? "password" : "text", placeholder: opts.placeholder || "" });
const tog = (k, title, hint = "") => `<label class="row toggle-row"><div class="label-wrap"><div class="label">${esc(title)}</div>${hint ? `<div class="hint">${esc(hint)}</div>` : ""}</div>
  <input type="checkbox" class="switch" data-ed-bool="${k}" ${truthy(draft[k]) ? "checked" : ""}></label>`;
const sel = (k, title, options, fallback) => `<label class="field"><span class="field-label">${esc(title)}</span>
  ${selectEl(`ed_${k}`, str(k) || fallback, options.map(o => Array.isArray(o) ? o : [o, o]), 'class="wide" data-ed-select')}</label>`;
const section = (title, body) => `${sectionTitle(title)}<div class="card pad ed-card">${body}</div>`;

function serverFields(proto) {
  let html = ed("remark", t("name"), { latin: false });
  if (proto === "openvpn") return html;
  if (proto === "dnstt" || proto === "masterdns") return html + ed("domain", "Domain") + ed("dns_server", proto === "masterdns" ? "Resolver" : "DNS");
  return html + `<div class="field-pair">${ed("address", "Address")}${ed("port", "Port")}</div>`;
}

function credentialFields(proto) {
  let h = "";
  if (proto === "vless" || proto === "vmess") h += ed("uuid", "UUID") + ed("flow", "Flow");
  if (proto === "tuic") h += ed("uuid", "UUID");
  if (proto === "naive" || proto === "openvpn") h += ed("username", "User");
  if (PASSWORD.has(proto)) h += ed("password", "Password", { secure: true });
  if (proto === "tuic") h += sel("congestion_control", t("congestion"), ["bbr", "cubic", "new_reno"], "bbr") + sel("udp_relay_mode", t("udpRelay"), ["native", "quic"], "native") + ed("heartbeat", "Heartbeat (ms)") + tog("zero_rtt", t("zeroRtt"));
  if (proto === "naive") h += tog("naive_quic", t("naiveQuic")) + ed("insecure_concurrency", t("concurrency")) + ed("extra_headers", t("extraHeaders"));
  if (proto === "shadowsocks") h += ed("method", "Method");
  if (proto === "shadowsocksr") h += ed("method", "Method") + ed("password", "Password", { secure: true }) + ed("ssr_protocol", "Protocol") + ed("obfs", "Obfs");
  if (proto === "dnstt") h += ed("pubkey", "Public key");
  if (proto === "masterdns") h += ed("key", "Key") + ed("encryption_method", "Encryption 0-5") + ed("arq_window_size", "ARQ window") + ed("arq_initial_rto_seconds", "ARQ initial RTO") + ed("arq_max_rto_seconds", "ARQ max RTO") + ed("arq_max_data_retries", "ARQ data retries") + ed("arq_inactivity_timeout_seconds", "ARQ inactivity");
  if (proto === "hysteria" || proto === "hysteria2") h += `<div class="field-pair">${ed("up_mbps", "Up Mbps")}${ed("down_mbps", "Down Mbps")}</div>` + ed("obfs", "Obfs") + ed("obfs_password", "Obfs password", { secure: true });
  if (proto === "hysteria2") h += ed("hop_port", t("hopPorts"));
  if (proto === "chain") h += chainFields();
  if (proto === "wireguard") h += ed("private_key", "Private key", { secure: true }) + ed("peer_public_key", "Public key") + ed("preshared_key", "Pre-shared key", { secure: true }) + ed("local_address", "Local address") + ed("allowed_ips", "Allowed IPs") + `<div class="field-pair">${ed("reserved", "Reserved")}${ed("mtu", "MTU")}</div>` + ed("keepalive", "Keepalive (s)");
  if (proto === "warp") {
    const registered = Boolean(str("private_key"));
    h += `<p class="caption ed-note ${registered ? "on" : ""}">${esc(registered ? t("warpRegistered") + (str("account_type") ? ` · ${str("account_type")}` : "") : t("warpNotRegistered"))}</p>`
      + ed("license", t("warpLicense")) + tog("warp_wow", t("warpWow"), t("warpWowInfo")) + ed("mtu", "MTU");
    if (str("id")) h += `<div class="btn-grid"><button class="btn" data-warp-act="warp_license">${icons.check}<span>${esc(t("warpApplyLicense"))}</span></button>
      <button class="btn" data-warp-act="warp_register">${icons.refresh}<span>${esc(t("warpReregister"))}</span></button></div>`;
  }
  return h;
}

function hops() {
  const raw = draft.chain;
  if (Array.isArray(raw)) return raw;
  try { const v = JSON.parse(raw || "[]"); return Array.isArray(v) ? v : []; } catch { return []; }
}

function chainFields() {
  const list = hops();
  return `<p class="caption ed-note">${esc(t("warpChainHopHint"))}</p>${list.map((hop, i) => `<div class="hop-card" data-hop="${i}">
    <div class="hop-head"><span>${esc(t("hop"))} ${i + 1}</span><button class="icon-btn" data-hop-del="${i}" aria-label="${esc(t("deleteRule"))}">${icons.trash}</button></div>
    <label class="field"><span class="field-label">${esc(t("protocol"))}</span>${selectEl(`hop_${i}_protocol`, hop.protocol || "vless", HOP_PROTOCOLS.map(p => [p, p]), 'class="wide" data-hop-k="protocol"')}</label>
    <div class="field-pair">${field(`hop_${i}_address`, "Address", hop.address || "")}${field(`hop_${i}_port`, "Port", String(hop.port ?? ""))}</div>
    <div class="field-pair">${field(`hop_${i}_uuid`, "UUID", hop.uuid || "")}${field(`hop_${i}_password`, "Password", hop.password || "", { type: "password" })}</div>
    <div class="field-pair">
      <label class="field"><span class="field-label">${esc(t("network"))}</span>${selectEl(`hop_${i}_network`, hop.network || "tcp", NETWORKS.map(n => [n, n]), 'class="wide" data-hop-k="network"')}</label>
      <label class="field"><span class="field-label">TLS</span>${selectEl(`hop_${i}_tls`, hop.tls || "none", [["none", "none"], ["tls", "tls"], ["reality", "reality"]], 'class="wide" data-hop-k="tls"')}</label>
    </div>
    ${field(`hop_${i}_sni`, "SNI", hop.sni || "")}
  </div>`).join("")}<button class="btn wide" id="edHopAdd">${icons.plus}<span>${esc(t("addHop"))}</span></button>`;
}

function echFields() {
  return tog("ech", t("ech"), t("echInfo")) + (truthy(draft.ech) ? ed("ech_config", t("echConfig")) + ed("ech_query_server_name", t("echQueryName")) : "");
}

function transportFields() {
  let h = `<div class="field-pair">${sel("network", t("network"), NETWORKS, "tcp")}${sel("tls", "TLS", ["none", "tls", "reality"], "none")}</div>`;
  if (str("network") === "xhttp") h += sel("mode", "Mode", ["auto", "packet-up", "stream-up", "stream-one"], "auto") + ed("x_padding", "XHTTP padding") + ed("xhttp_extra", "XHTTP extra JSON");
  return h + ed("host", "Host") + ed("path", "Path");
}

function securityFields(proto) {
  let h = "";
  if (str("tls") === "tls" || proto === "hysteria" || proto === "hysteria2") h += echFields();
  h += `<div class="field-pair">${ed("alpn", "ALPN")}${ed("sni", "SNI")}</div>` + ed("fp", "Fingerprint") + ed("pbk", "Reality public key") + ed("sid", "Short ID");
  if (str("tls") === "reality") h += `<div class="field-pair">${ed("spx", "SpiderX")}${ed("pqv", "ML-DSA verify")}</div>`;
  return h;
}

function tlsOnlyFields(proto) {
  return `<div class="field-pair">${ed("sni", "SNI")}${ed("alpn", "ALPN")}</div>` + (proto !== "naive" ? ed("fp", "Fingerprint") : "")
    + (proto === "tuic" ? tog("disable_sni", "Disable SNI") : "") + tog("insecure", t("insecure")) + echFields();
}

function ssPluginFields() {
  const kind = str("shadowtls_version") ? "shadow-tls" : (str("plugin") || "none");
  let h = `<label class="field"><span class="field-label">${esc(t("ssPlugin"))}</span>${selectEl("edSsPlugin", kind, [["none", "—"], ["shadow-tls", "ShadowTLS"], ["obfs-local", "simple-obfs"], ["v2ray-plugin", "v2ray-plugin"]], 'class="wide"')}</label>`;
  if (kind === "shadow-tls") h += sel("shadowtls_version", "ShadowTLS", [["3", "v3"], ["2", "v2"], ["1", "v1"]], "3") + ed("shadowtls_password", "ShadowTLS password", { secure: true }) + ed("shadowtls_sni", "ShadowTLS SNI") + ed("fp", "Fingerprint");
  else if (kind !== "none") h += ed("plugin_opts", t("pluginOpts"));
  return h;
}

function amneziaFields(proto) {
  const pairs = [];
  for (let i = 0; i < AWG.length; i += 2) pairs.push(AWG.slice(i, i + 2));
  return `<p class="caption ed-note">${esc(t("amneziaInfo"))}</p>` + pairs.map(p => `<div class="field-pair">${p.map(k => ed(`awg_${k}`, k[0].toUpperCase() + k.slice(1))).join("")}</div>`).join("")
    + (proto === "wireguard" ? ["i1", "i2", "i3", "i4", "i5"].map(k => ed(`awg_${k}`, k.toUpperCase())).join("") : "");
}

/** Reads every editor control back into the draft. */
function collect() {
  $page.querySelectorAll("[id^=ed_]").forEach(el => { draft[el.id.slice(3)] = el.value; });
  $page.querySelectorAll("[data-ed-bool]").forEach(el => { draft[el.dataset.edBool] = el.checked; });
  const list = hops();
  if (draft.protocol === "chain") {
    $page.querySelectorAll("[data-hop]").forEach(card => {
      const i = Number(card.dataset.hop);
      card.querySelectorAll("[id^=hop_]").forEach(el => {
        const key = el.id.replace(`hop_${i}_`, "");
        list[i][key] = key === "port" ? (Number(el.value) || 0) : el.value;
      });
    });
    draft.chain = list;
  }
}

export function renderEditor() {
  if (!draft) return pop();
  const proto = str("protocol") || "vless";
  const isProxy = ["vless", "vmess", "trojan", "hysteria", "hysteria2"].includes(proto);
  const tlsOnly = ["tuic", "anytls", "naive"].includes(proto);
  $page.innerHTML = `
    ${subHeader(t("manual"))}
    ${proto !== "openvpn" ? `${sectionTitle(t("protocol"))}<div class="ed-protos">${PROTOCOLS.map(([id, label]) => `<button class="chip-btn ${proto === id ? "on" : ""}" data-proto="${id}">${esc(label)}</button>`).join("")}</div>` : ""}
    ${section(t("server"), serverFields(proto))}
    ${CREDENTIAL.has(proto) ? section(t("identity"), credentialFields(proto)) : ""}
    ${isProxy ? section(t("transport"), transportFields()) + section(t("security"), securityFields(proto)) : ""}
    ${tlsOnly ? section(t("security"), tlsOnlyFields(proto)) : ""}
    ${proto === "shadowsocks" ? section(t("ssPlugin"), ssPluginFields()) : ""}
    ${proto === "wireguard" || proto === "warp" ? section(t("amneziaWg"), amneziaFields(proto)) : ""}
    <div class="ed-save"><button class="btn primary wide" id="edSave">${icons.check}<span>${esc(t("save"))}</span></button></div>`;
  bindCommon();
  const rerender = () => { collect(); const top = $page.scrollTop; render({ force: true }); $page.scrollTop = top; };
  $page.querySelectorAll("[data-proto]").forEach(b => { b.onclick = () => { collect(); draft.protocol = b.dataset.proto; render({ force: true }); }; });
  $page.querySelectorAll("[data-ed-select]").forEach(el => { el.onchange = rerender; });
  $page.querySelectorAll('[data-ed-bool="ech"]').forEach(el => { el.onchange = rerender; });
  const ss = document.getElementById("edSsPlugin");
  if (ss) ss.onchange = () => {
    collect();
    if (ss.value === "shadow-tls") { draft.plugin = ""; draft.plugin_opts = ""; if (!str("shadowtls_version")) draft.shadowtls_version = "3"; }
    else if (ss.value === "none") { draft.plugin = ""; draft.plugin_opts = ""; draft.shadowtls_version = ""; }
    else { draft.plugin = ss.value; draft.shadowtls_version = ""; }
    rerender();
  };
  const addHop = document.getElementById("edHopAdd");
  if (addHop) addHop.onclick = () => { collect(); draft.chain = [...hops(), { protocol: "vless", address: "", port: 443, uuid: "", password: "", network: "tcp", tls: "none" }]; rerender(); };
  $page.querySelectorAll("[data-hop-del]").forEach(b => { b.onclick = () => { collect(); const list = hops(); list.splice(Number(b.dataset.hopDel), 1); draft.chain = list; rerender(); }; });
  $page.querySelectorAll("[data-warp-act]").forEach(b => {
    b.onclick = async () => {
      collect();
      const method = b.dataset.warpAct;
      const reply = await rpc(method, method === "warp_license" ? { id: draft.id, license: str("license").trim() } : { id: draft.id });
      if (!reply.ok) return toast(reply.error, "error");
      toast(t("saved"));
      await refreshState();
    };
  });
  document.getElementById("edSave").onclick = async () => {
    collect();
    const profile = { ...draft, port: Number(String(draft.port ?? "").trim()) || 0 };
    const reply = await rpc("save_profile", { profile });
    if (!reply.ok) return toast(reply.error || t("failed"), "error");
    draft = null;
    await refreshState();
    pop();
    toast(t("saved"));
  };
}

// --- browser-preview mock answers --------------------------------------------------------------
registerMock((method, args, state) => {
  const ok = data => ({ ok: true, data });
  const group = id => state.groups.find(g => g.id === id);
  switch (method) {
    case "pin_group": { const g = group(args.id); if (g) g.pinned = Boolean(args.pinned); state.groups.sort((a, b) => Number(Boolean(b.pinned)) - Number(Boolean(a.pinned))); return ok(state); }
    case "rename_group": { const g = group(args.id); if (g) { g.name = args.name; g.custom_name = true; } return ok(state); }
    case "set_group_url": { const g = group(args.id); if (g) g.url = args.url; return ok(state); }
    case "clear_group": state.groups = state.groups.filter(g => g.id !== args.id); return ok(state);
    case "restore_group": state.groups.push(args.group); return ok(state);
    case "subscribe": state.groups.push({ id: `g${Date.now()}`, name: args.name || "Subscription", kind: "remote", url: args.url, profiles: [] }); return ok(state);
    case "group_share": { const g = group(args.id); const links = g.profiles.map(p => p.link || `vless://00000000-0000-0000-0000-000000000000@${p.address}:${p.port}#${encodeURIComponent(p.remark)}`).join("\n"); return ok({ url: g.url || "", links, count: g.profiles.length, files: [] }); }
    case "export_group": case "share_locked": case "export_ovpn": case "save_profile_file": case "save_group_file": return args.path ? ok({ path: args.path }) : { ok: false, error: "path is required" };
    case "profile_json": return ok({ xray: JSON.stringify({ outbounds: [{ protocol: "vless" }] }, null, 2), singbox: JSON.stringify({ outbounds: [{ type: "vless" }] }, null, 2) });
    case "save_profile": {
      const p = args.profile;
      const all = state.groups.flatMap(g => g.profiles);
      const cur = all.find(x => x.id === p.id);
      if (cur) Object.assign(cur, { remark: p.remark, protocol: p.protocol, address: p.address, port: p.port, data: p });
      else state.groups[0].profiles.push({ id: `p${Date.now()}`, remark: p.remark, protocol: p.protocol, address: p.address, port: p.port, data: p });
      return ok(state);
    }
    case "update_group":
      if (args.id && !group(args.id)?.url) return { ok: false, error: "this group has no update url" };
      return ok(state);
    default: return undefined;
  }
});
