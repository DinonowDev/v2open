// Settings → Data pages: Logs (Mac: Settings/LogsView.swift, Android: LogsScreen.kt),
// Diagnostics (DiagnosticsView.swift / DiagnosticsScreen.kt) and Backup (BackupSettingsView.swift /
// BackupScreen.kt). Logic stays in the core (`logs`, `diagnostics`, `backup`, … in docs/rpc.md);
// these pages only draw and call.
import { rpc, native, writeClipboard, registerMock } from "../rpc.js";
import { t, language } from "../i18n.js";
import {
  app, $page, esc, icons, toast, setting, mergeState, refreshState, render, subHeader, sectionTitle,
  toggleRow, selectRow, field, bindCommon, sheet, confirmSheet, askText,
} from "../core.js";

const onPage = page => app.stack.at(-1)?.page === page;
const ltr = s => `<bdi dir="ltr">${esc(s)}</bdi>`;

/** Mac `formatBytes` (binary units). */
function formatBytes(n) {
  const b = Number(n) || 0;
  if (b <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let v = b, i = 0;
  while (v >= 1024 && i < units.length - 1) { v /= 1024; i += 1; }
  return `${i === 0 ? v : v.toFixed(1)} ${units[i]}`;
}

/** A row whose tap copies its value (Mac `copyValue`). */
async function copyValue(text) {
  const v = String(text ?? "").trim();
  if (!v || v === "—" || v === t("diagNone")) return;
  if (await writeClipboard(v)) toast(t("copied"));
}

const extraIcons = {
  pulse: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 12h4l2-5 4 10 2-5h6"/></svg>',
  warn: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 4l9 16H3z"/><path d="M12 10v4M12 17h.01"/></svg>',
  search: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/></svg>',
  lines: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 6h16M4 10h12M4 14h16M4 18h10"/></svg>',
  disk: '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M5 13l2.5-8h9L19 13M7 16.5h.01"/></svg>',
  sliders: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h10M18 7h2M4 17h4M12 17h8"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/></svg>',
  share: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 15V4M7 9l5-5 5 5"/><path d="M5 14v5h14v-5"/></svg>',
  inbox: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 13l2.5-8h11L20 13v6H4z"/><path d="M4 13h5l1 2h4l1-2h5"/></svg>',
  history: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 12a8 8 0 1 0 2.3-5.7"/><path d="M4 4v4h4M12 8v4l3 2"/></svg>',
  wifi: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2.5 9a14 14 0 0 1 19 0M5.5 12.5a9.5 9.5 0 0 1 13 0M8.5 16a5 5 0 0 1 7 0"/><path d="M12 19.5h.01"/></svg>',
  cable: '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="7" y="3" width="10" height="7" rx="1.5"/><path d="M10 3v3M14 3v3M12 10v11"/></svg>',
  antenna: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 11v10M8 21h8"/><circle cx="12" cy="9" r="2"/><path d="M7.8 4.8a6 6 0 0 0 0 8.4M16.2 4.8a6 6 0 0 1 0 8.4"/></svg>',
  stetho: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 3v6a5 5 0 0 0 10 0V3"/><path d="M11 14v2a4 4 0 0 0 8 0v-2"/><circle cx="19" cy="12" r="2"/></svg>',
  clock: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/></svg>',
  wifiOff: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8.5 16a5 5 0 0 1 7 0M5.5 12.5a9.5 9.5 0 0 1 5-2.6M2.5 9a14 14 0 0 1 6-3.2M12 19.5h.01M3 3l18 18"/></svg>',
};

// =================================================================================================
// Logs
// =================================================================================================
const LOG_TABS = [
  ["error", "logErrorTab", extraIcons.warn],
  ["access", "logAccessTab", icons.swap],
  ["dns", "logDnsTab", icons.globe],
  ["sidecar", "sidecarLogs", extraIcons.pulse],
];
const LOG_LEVELS = ["none", "error", "warning", "info", "debug"];
const levelKey = l => ({ none: "logNone", error: "logError", warning: "logWarning", info: "logInfo", debug: "logDebug" }[l] || "logNone");

const lg = { kind: "error", query: "", level: "all", live: true, data: null, dataKind: "", loading: false, timer: 0, cacheKey: "", shown: "", label: "—", html: "" };

// Mac `LogClassifier.heuristic` per line, then the most common label (the Mac's CoreML model is
// trained on the same samples; the heuristic is its fallback and is what we can run here).
function classifyLine(text) {
  const lower = text.toLowerCase();
  if (lower.includes("dns") || lower.includes("doh") || lower.includes("dot") || (lower.includes("query") && lower.includes("a "))) return "dns";
  if (lower.includes("inbound") || lower.includes("accepted") || (lower.includes("from ") && (lower.includes("tcp") || lower.includes("udp")))) return "access";
  if (lower.includes("error") || lower.includes("fatal") || lower.includes("failed") || lower.includes("panic")) return "error";
  if (lower.includes("warn") || lower.includes("deprecated")) return "warning";
  if (lower.includes("debug") || lower.includes("trace")) return "debug";
  return "info";
}

function classify(text) {
  const counts = {};
  for (const line of text.split("\n")) {
    if (!line.trim()) continue;
    const label = classifyLine(line);
    counts[label] = (counts[label] || 0) + 1;
  }
  let best = "info", n = -1;
  for (const [label, c] of Object.entries(counts)) if (c > n) { best = label; n = c; }
  return best;
}

// Mac `LogsView.highlight`: later patterns paint over earlier ones.
const HIGHLIGHTS = [
  [/\b\d{1,3}(?:\.\d{1,3}){3}(?::\d+)?\b/gi, "var(--accent)"],
  [/https?:\/\/\S+|vless:\/\/\S+|vmess:\/\/\S+|trojan:\/\/\S+|ss:\/\/\S+|ssr:\/\/\S+/gi, "var(--cyan)"],
  [/"[A-Za-z0-9_-]+"/gi, "var(--speed-up)"],
  [/\b(error|fatal|panic|failed)\b/gi, "var(--ping-bad)"],
  [/\b(warn|warning|deprecated)\b/gi, "rgb(255 159 10)"],
  [/\b(info|started|listening)\b/gi, "var(--accent)"],
  [/\b(dns|doh|dot|query|nameserver)\b/gi, "var(--cyan)"],
  [/\b(accepted|inbound|from)\b/gi, "var(--speed-up)"],
];

function highlightLine(line) {
  if (!line) return "";
  const colors = new Array(line.length).fill("");
  for (const [re, color] of HIGHLIGHTS) {
    re.lastIndex = 0;
    let m;
    while ((m = re.exec(line))) {
      if (!m[0].length) { re.lastIndex += 1; continue; }
      colors.fill(color, m.index, m.index + m[0].length);
    }
  }
  let out = "", start = 0;
  for (let i = 1; i <= line.length; i++) {
    if (i === line.length || colors[i] !== colors[start]) {
      const part = esc(line.slice(start, i));
      out += colors[start] ? `<span style="color:${colors[start]}">${part}</span>` : part;
      start = i;
    }
  }
  return out;
}

function filtered(text) {
  const q = lg.query.trim().toLowerCase();
  return text.split("\n").filter(raw => {
    if (!raw) return false;
    const lower = raw.toLowerCase();
    if (q && !lower.includes(q)) return false;
    if (lg.level !== "all" && !lower.includes(lg.level)) return false;
    return true;
  }).join("\n");
}

/** Filter, classify and highlight once per change of the text or the filters (like the Mac). */
function recompute() {
  const text = lg.data?.text || "";
  const key = `${lg.kind}\u0000${lg.query}\u0000${lg.level}\u0000${text}`;
  if (key === lg.cacheKey) return;
  lg.cacheKey = key;
  lg.shown = filtered(text);
  const blank = !lg.shown.trim();
  lg.label = blank ? "—" : classify(lg.shown);
  lg.html = blank ? "" : lg.shown.split("\n").map(highlightLine).join("\n");
}

const logEmpty = () => !lg.shown.trim();

function logTint() {
  if (!setting("logging_enabled", true)) return "var(--muted)";
  return { error: "var(--ping-bad)", access: "var(--speed-up)", dns: "var(--cyan)" }[lg.kind] || "var(--green)";
}

function logHeroHtml() {
  const d = lg.data || {};
  const tab = LOG_TABS.find(([id]) => id === lg.kind) || LOG_TABS[0];
  const exists = Boolean(d.exists);
  const size = Number(d.size) || 0;
  return `
    <div class="hero">
      <div class="mt-hero-icon" style="--tint:${logTint()}">${tab[2]}</div>
      <div class="hero-text">
        <div class="hero-title">${esc(t(tab[1]))}</div>
        <div class="caption">${esc(logEmpty() ? t("logEmptyHint") : `${t("logClassified")} · ${lg.label}`)}</div>
      </div>
      <span class="mt-pill ${exists ? "ok" : ""}">${esc(exists ? t("fileExists") : t("fileMissing"))}</span>
    </div>
    <div class="mt-tiles three">
      ${statTile(extraIcons.lines, t("logLines"), String(Number(d.lines) || 0), "var(--cyan)")}
      ${statTile(extraIcons.disk, t("logSize"), size === 0 ? "—" : formatBytes(size), "var(--speed-up)")}
      ${statTile(extraIcons.sliders, t("log"), t(levelKey(setting("loglevel", "none"))), "var(--accent)")}
    </div>`;
}

function statTile(icon, title, value, tint, attrs = "") {
  return `<div class="mt-tile" style="--tint:${tint}" ${attrs}>
    <div class="k"><span class="mt-tile-icon">${icon}</span><span>${esc(title)}</span></div>
    <div class="v" dir="ltr">${esc(value)}</div>
  </div>`;
}

function logBodyHtml() {
  if (logEmpty()) {
    return `<div class="mt-empty"><span class="mt-empty-icon">${icons.file}</span><span>${esc(t("logEmptyHint"))}</span></div>`;
  }
  return `<pre class="mt-log" dir="ltr">${lg.html}</pre>`;
}

function toolbarState() {
  const empty = logEmpty();
  for (const id of ["lgExport", "lgCopy"]) {
    const b = document.getElementById(id);
    if (b) b.disabled = empty;
  }
}

/** Live refresh: redraw only the parts that change so the search field keeps its focus. */
function updateLogParts() {
  if (!onPage("logs")) return;
  recompute();
  const hero = document.getElementById("lgHero");
  if (hero) hero.innerHTML = logHeroHtml();
  const body = document.getElementById("lgBody");
  if (body) {
    const old = body.querySelector(".mt-log");
    const top = old ? old.scrollTop : 0;
    const atEnd = old ? old.scrollTop + old.clientHeight >= old.scrollHeight - 4 : false;
    body.innerHTML = logBodyHtml();
    const pre = body.querySelector(".mt-log");
    if (pre) pre.scrollTop = atEnd ? pre.scrollHeight : top;
  }
  toolbarState();
}

async function loadLogs() {
  if (lg.loading) return;
  lg.loading = true;
  const kind = lg.kind;
  const reply = await rpc("logs", { kind });
  lg.loading = false;
  if (kind !== lg.kind) return loadLogs();
  if (reply.ok) {
    lg.data = reply.data || {};
    lg.dataKind = kind;
  }
  updateLogParts();
}

function ensureLogTimer() {
  if (lg.timer) return;
  lg.timer = setInterval(() => {
    if (!onPage("logs")) { clearInterval(lg.timer); lg.timer = 0; return; }
    if (lg.live) loadLogs();
  }, 2000);
}

export function renderLogs() {
  recompute();
  const levelOptions = [["all", t("sortDefault")], ["error", t("logError")], ["warning", t("logWarning")], ["info", t("logInfo")], ["debug", t("logDebug")]];
  $page.innerHTML = `
    ${subHeader(t("logs"))}
    <div class="card" id="lgHero">${logHeroHtml()}</div>
    <div class="card">
      ${toggleRow("logging_enabled", t("enableLogging"), t("loggingHint"), true)}
      ${selectRow("loglevel", t("log"), LOG_LEVELS.map(l => [l, t(levelKey(l))]), "none")}
    </div>
    <div class="mt-tabs" role="tablist">
      ${LOG_TABS.map(([id, key, icon]) => `<button role="tab" aria-selected="${lg.kind === id}" class="${lg.kind === id ? "on" : ""}" data-kind="${id}">${icon}<span>${esc(t(key))}</span></button>`).join("")}
    </div>
    <div class="mt-chips">
      <span class="caption">${esc(t("logFilter"))}</span>
      ${levelOptions.map(([id, label]) => `<button class="chip-btn ${lg.level === id ? "on" : ""}" data-level="${id}">${esc(label)}</button>`).join("")}
    </div>
    <div class="mt-toolbar">
      <button class="chip-btn mt-live ${lg.live ? "on" : ""}" id="lgLive" aria-pressed="${lg.live}">${esc(t("logAutoRefresh"))}</button>
      <span class="mt-spacer"></span>
      <button class="mt-tool" id="lgExport" title="${esc(t("exportLog"))}" aria-label="${esc(t("exportLog"))}">${extraIcons.share}</button>
      <button class="mt-tool" id="lgCopy" title="${esc(t("copyLogs"))}" aria-label="${esc(t("copyLogs"))}">${icons.copy}</button>
      <button class="mt-tool" id="lgPath" title="${esc(t("logOpenFile"))}" aria-label="${esc(t("logOpenFile"))}" ${lg.data?.path ? "" : "disabled"}>${icons.folder}</button>
      <button class="mt-tool" id="lgClear" title="${esc(t("clearLogs"))}" aria-label="${esc(t("clearLogs"))}">${icons.trash}</button>
    </div>
    <label class="mt-search"><span>${extraIcons.search}</span><input id="lgQuery" type="search" value="${esc(lg.query)}" placeholder="${esc(t("search"))}" spellcheck="false" autocomplete="off" dir="ltr"></label>
    <div class="card mt-log-card" id="lgBody">${logBodyHtml()}</div>`;
  bindCommon();
  toolbarState();
  $page.querySelectorAll("[data-kind]").forEach(b => {
    b.onclick = () => {
      if (lg.kind === b.dataset.kind) return;
      lg.kind = b.dataset.kind;
      lg.data = null;
      render({ force: true });
      loadLogs();
    };
  });
  $page.querySelectorAll("[data-level]").forEach(b => {
    b.onclick = () => {
      lg.level = b.dataset.level;
      $page.querySelectorAll("[data-level]").forEach(x => x.classList.toggle("on", x.dataset.level === lg.level));
      updateLogParts();
    };
  });
  document.getElementById("lgQuery").oninput = e => { lg.query = e.target.value; updateLogParts(); };
  document.getElementById("lgLive").onclick = e => {
    lg.live = !lg.live;
    e.currentTarget.classList.toggle("on", lg.live);
    e.currentTarget.setAttribute("aria-pressed", String(lg.live));
    if (lg.live) loadLogs();
  };
  document.getElementById("lgCopy").onclick = async () => { if (await writeClipboard(lg.shown)) toast(t("copied")); };
  document.getElementById("lgExport").onclick = async () => {
    try {
      const path = await native("save_text_file", { name: `${lg.kind}.log`, text: lg.shown });
      if (path) toast(t("saved"));
    } catch (err) { toast(err.message || t("failed"), "error"); }
  };
  // No file manager hand-off in the desktop shell yet: copy the log's path instead of revealing it.
  document.getElementById("lgPath").onclick = () => copyValue(lg.data?.path);
  document.getElementById("lgClear").onclick = async () => {
    if (!(await confirmSheet(t("clearLogs"), "", t("clearLogs"), true))) return;
    const reply = await rpc("clear_logs");
    if (!reply.ok) return toast(reply.error || t("failed"), "error");
    lg.data = { ...(lg.data || {}), text: "", lines: 0, size: 0, exists: false };
    updateLogParts();
    toast(t("saved"));
  };
  ensureLogTimer();
  if (!lg.data || lg.dataKind !== lg.kind) loadLogs();
}

// =================================================================================================
// Diagnostics
// =================================================================================================
const dg = { data: null, loading: false, timer: 0, sig: "" };

const dstr = key => (typeof dg.data?.[key] === "string" ? dg.data[key] : "");
const dlist = key => (Array.isArray(dg.data?.[key]) ? dg.data[key].filter(v => typeof v === "string" && v) : []);
const dmaps = key => (Array.isArray(dg.data?.[key]) ? dg.data[key].filter(v => v && typeof v === "object") : []);
const dash = v => (String(v ?? "").trim() ? String(v) : "—");

function dgConnected() { return dg.data?.connected ?? Boolean(app.runtime?.connected); }
function dgPhase() { return dstr("phase") || app.runtime?.phase || "idle"; }

function healthTitle() {
  if (dgConnected()) return t("connected");
  if (dgPhase() === "connecting") return t("connecting");
  return t("disconnected");
}

function healthSubtitle() {
  const parts = [dstr("profile"), dstr("engine"), dstr("profile_proto")].map(s => s.trim()).filter(Boolean);
  return parts.length ? parts.join(" · ") : t("diagNone");
}

function networkKindLabel() {
  switch (dstr("network")) {
    case "wifi": return t("demandNetworkWifi");
    case "ethernet": return t("demandNetworkEthernet");
    case "cellular": return t("demandNetworkCellular");
    case "": return "—";
    default: return t("networkOther");
  }
}

function networkIcon() {
  return { wifi: extraIcons.wifi, ethernet: extraIcons.cable, cellular: extraIcons.antenna }[dstr("network")] || icons.globe;
}

function vpnDnsValue() {
  const name = dstr("vpn_dns_name"), uri = dstr("vpn_dns");
  if (name && uri) return `${name} · ${uri}`;
  return uri || name;
}

function endpointValue() {
  const endpoint = dstr("endpoint"), proto = dstr("profile_proto");
  if (!endpoint) return dstr("profile");
  return proto ? `${proto} · ${endpoint}` : endpoint;
}

function proxySummary(item, urlKey = "summary") {
  const it = item && typeof item === "object" ? item : {};
  if (typeof it[urlKey] === "string" && it[urlKey]) return it[urlKey];
  if (typeof it.summary === "string" && it.summary) return it.summary;
  if (it.enabled === true && it.host) return it.port ? `${it.host}:${it.port}` : it.host;
  return "";
}

function proxyActive() {
  const info = dg.data?.proxy_info;
  if (info && typeof info.active === "boolean") return info.active;
  const text = dstr("proxy").toLowerCase();
  return text.includes("yes") || text.includes("enabled") || text.includes(": 1");
}

/** The OS fills these on macOS / Android only; on Windows / Linux the core may leave them empty. */
function hasProxyData() {
  const info = dg.data?.proxy_info;
  return Boolean(dstr("proxy").trim() || (info && typeof info === "object" && Object.keys(info).length));
}

function routeCount() {
  const rows = dlist("route_rows");
  if (rows.length) return rows.length;
  return dstr("routes").split("\n").filter(l => l.trim()).length;
}

function ifaceRows() {
  const rows = dmaps("iface_rows");
  if (rows.length) return rows;
  // Windows / Linux: no ifconfig rows, only the interface names the core found.
  return dlist("ifaces").map(name => ({ name, kind: "", ipv4: "", ipv6: "", status: "active" }));
}

function reportText() {
  const ifaces = dmaps("iface_rows").map(r => [r.name, r.ipv4, r.ipv6].filter(Boolean).join(" ")).join("\n") || dlist("ifaces").join("\n");
  const files = dmaps("files").map(f => `${f.name || ""}=${f.path || ""}`).join("\n");
  const tun = dg.data?.tun || {};
  return [
    `status=${healthTitle()}`,
    `profile=${dstr("profile")}`,
    `endpoint=${endpointValue()}`,
    `engine=${dstr("engine")}`,
    `core=${dstr("core")}`,
    `ssid=${dstr("ssid") || "—"}`,
    `network=${dstr("network")}`,
    `iface=${dstr("interface")}`,
    `gateway=${dstr("gateway")}`,
    `tun=${tun.name || ""} ${tun.ipv4 || ""}`,
    `hwid=${dstr("hwid")}`,
    `vpn_dns=${vpnDnsValue()}`,
    `device_dns=${dlist("dns_servers").join(", ")}`,
    `bootstrap=${dlist("bootstrap_servers").join(", ")}`,
    `proxy=\n${dstr("proxy")}`,
    `ifaces=\n${ifaces}`,
    `routes=\n${dstr("routes")}`,
    `files=\n${files}`,
    `live=\n${dstr("config")}`,
  ].join("\n");
}

async function copyReport() {
  if (await writeClipboard(reportText())) toast(t("copied"));
}

function detailText(kind) {
  if (kind === "proxy") {
    const info = dg.data?.proxy_info;
    const raw = dstr("proxy");
    if (info && typeof info === "object") {
      const none = t("diagNone");
      const pac = info.pac?.url || "";
      const formatted = [
        `HTTP  ${proxySummary(info.http) || none}`,
        `HTTPS ${proxySummary(info.https) || none}`,
        `SOCKS ${proxySummary(info.socks) || none}`,
        `PAC   ${pac || none}`,
      ].join("\n");
      return raw.trim() ? `${formatted}\n\n${raw}` : formatted;
    }
    return raw.trim() ? raw : t("noSystemProxy");
  }
  if (kind === "routes") {
    const rows = dlist("route_rows");
    if (rows.length) return rows.join("\n");
    return dstr("routes").trim() || "—";
  }
  return dstr("config");
}

async function showDetail(kind) {
  const title = { proxy: t("systemProxyDetails"), routes: t("deviceRoutingTable"), config: t("showLiveConfig") }[kind];
  const text = detailText(kind);
  const r = await sheet({
    title,
    body: `<pre class="mt-pre" dir="ltr">${esc(text || "—")}</pre>`,
    actions: [{ id: "cancel", label: t("cancel"), quiet: true }, { id: "copy", label: t("copyDiagnostics"), primary: true }],
  });
  if (r?.action === "copy" && (await writeClipboard(text))) toast(t("copied"));
}

function ifaceRowHtml(row, i) {
  const kind = row.kind || "";
  const tint = kind === "tun" ? "var(--cyan)" : kind === "wifi" ? "var(--green)" : "var(--speed-up)";
  const icon = kind === "wifi" ? extraIcons.wifi : kind === "tun" ? icons.shield : kind === "ethernet" ? extraIcons.cable : icons.globe;
  const active = (row.status || "active") === "active";
  return `<button class="mt-iface ${active ? "" : "off"}" data-iface="${i}">
    <span class="mt-badge" style="--tint:${tint}">${icon}</span>
    <span class="mt-iface-text">
      <span class="mt-iface-name">${ltr(row.name || "")}${kind === "tun" ? `<span class="mt-tun">TUN</span>` : ""}</span>
      ${row.ipv4 ? `<span class="mt-sub" dir="ltr">${esc(row.ipv4)}</span>` : ""}
      ${row.ipv6 ? `<span class="mt-sub ellipsis-line" dir="ltr">${esc(row.ipv6)}</span>` : ""}
    </span>
    <span class="mt-dot ${active ? "on" : ""}"></span>
  </button>`;
}

function pills(values, emptyText) {
  if (!values.length) return `<div class="caption">${esc(emptyText)}</div>`;
  return `<div class="mt-pills">${values.map(v => `<button class="mt-pill-btn" data-copy="${esc(v)}" dir="ltr">${esc(v)}</button>`).join("")}</div>`;
}

function kvBlock(title, value) {
  return `<button class="mt-kv" data-copy="${esc(value)}"><span class="mt-kv-k">${esc(title)}</span><span class="mt-kv-v" dir="ltr">${esc(dash(value))}</span></button>`;
}

function fileRowHtml(f) {
  const exists = Boolean(f.exists);
  const name = f.name || "";
  return `<button class="row nav-row mt-file" data-copy="${esc(f.path || "")}" title="${esc(f.path || "")}">
    <span class="row-icon ${exists ? "" : "off"}">${icons.file}</span>
    <span class="info"><span class="pname" dir="ltr">${esc(name)}</span><span class="meta">${esc(exists ? formatBytes(f.size) : t("fileMissing"))}</span></span>
    <span class="chev">${icons.copy}</span>
  </button>`;
}

export function renderDiagnostics() {
  const d = dg.data || {};
  const connected = dgConnected();
  const connecting = dgPhase() === "connecting";
  const tint = connected ? "var(--green)" : connecting ? "var(--ping-warn)" : "var(--muted)";
  const healthIcon = connected ? icons.check : connecting ? extraIcons.clock : extraIcons.wifiOff;
  const ifaces = ifaceRows();
  const ssid = dstr("ssid");
  const gateway = dstr("gateway");
  const files = dmaps("files");
  const showProxy = hasProxyData();
  const showRoutes = routeCount() > 0;
  const info = d.proxy_info && typeof d.proxy_info === "object" ? d.proxy_info : {};
  const pac = proxySummary(info.pac, "url");
  const proxyLine = (title, value) => `<button class="row mt-line" data-copy="${esc(value)}"><div class="label">${esc(title)}</div><div class="value ${value ? "strong" : ""}" dir="ltr">${esc(value || t("diagNone"))}</div></button>`;
  $page.innerHTML = `
    ${subHeader(t("diagnostics"))}
    <div class="card">
      <button class="hero mt-hero-btn" id="dgHealth" aria-label="${esc(`${healthTitle()}, ${healthSubtitle()}`)}">
        <span class="mt-hero-icon" style="--tint:${tint}">${healthIcon}</span>
        <span class="hero-text">
          <span class="hero-title" style="color:${tint}">${esc(healthTitle())}</span>
          <span class="caption">${esc(healthSubtitle())}</span>
          ${dstr("core") ? `<span class="caption mt-small" dir="ltr">${esc(dstr("core"))}</span>` : ""}
        </span>
        <span class="mt-copy-hint">${icons.copy}</span>
      </button>
    </div>
    <div class="mt-tiles three">
      ${statTile(networkIcon(), t("networkWifi"), networkKindLabel(), "var(--cyan)")}
      ${statTile(icons.radar, t("demandInterface"), dash(dstr("interface")), "var(--accent)")}
      ${statTile(icons.branch, t("defaultGateway"), dash(gateway), "var(--speed-up)")}
    </div>

    ${sectionTitle(t("loggingSettings"))}
    <div class="card">${toggleRow("logging_enabled", t("enableLogging"), t("loggingHint"), true)}</div>

    ${sectionTitle(t("networkWifi"))}
    <div class="card pad">
      <div class="mt-tiles one">${`<button class="mt-tile" style="--tint:var(--cyan)" data-copy="${esc(ssid)}"><div class="k"><span>SSID</span></div><div class="v" dir="ltr">${esc(dash(ssid))}</div></button>`}</div>
    </div>

    ${sectionTitle(t("activeInterfaces"))}
    <div class="card ${ifaces.length ? "pad mt-stack" : ""}">
      ${ifaces.length ? ifaces.map(ifaceRowHtml).join("") : `<div class="mt-empty"><span class="mt-empty-icon">${icons.globe}</span><span>${esc(t("noInterfaces"))}</span></div>`}
    </div>

    ${showProxy ? `
      ${sectionTitle(t("systemProxy"))}
      <div class="card">
        <div class="row"><div class="label mt-muted">${esc(t("systemProxy"))}</div><span class="mt-pill ${proxyActive() ? "ok" : ""}">${esc(proxyActive() ? t("proxyActive") : t("diagNone"))}</span></div>
        ${proxyLine(t("proxyHttp"), proxySummary(info.http))}
        ${proxyLine(t("proxyHttps"), proxySummary(info.https))}
        ${proxyLine(t("proxySocks"), proxySummary(info.socks))}
        ${pac ? proxyLine(t("proxyPac"), pac) : ""}
        <button class="row nav-row" data-detail="proxy"><span class="row-icon">${icons.file}</span><div class="label">${esc(t("showSystemProxyDetails"))}</div><span class="chev">${icons.chevron}</span></button>
      </div>` : ""}

    ${sectionTitle(t("systemDns"))}
    <div class="card pad mt-dns">
      <div class="mt-block"><div class="mt-kv-k">${esc(t("deviceDns"))}</div>${pills(dlist("dns_servers"), t("noDnsServers"))}</div>
      ${kvBlock(t("activeVpnDns"), vpnDnsValue())}
      ${kvBlock(t("serverEndpoint"), endpointValue())}
      <div class="mt-block"><div class="mt-kv-k">${esc(t("bootstrapServers"))}</div>${pills(dlist("bootstrap_servers"), t("noBootstrap"))}</div>
    </div>

    ${showRoutes ? `
      ${sectionTitle(t("routeTable"))}
      <div class="card">
        <div class="row"><span class="row-icon">${icons.branch}</span><span class="info"><span class="pname">${esc(`${routeCount()} ${t("routesSuffix")}`)}</span><span class="meta" dir="auto">${esc(gateway ? `${t("defaultGateway")} · ${gateway}` : t("deviceRoutingTable"))}</span></span></div>
        <button class="row nav-row" data-detail="routes"><span class="row-icon">${extraIcons.lines}</span><div class="label">${esc(t("showRoutingTable"))}</div><span class="chev">${icons.chevron}</span></button>
      </div>` : ""}

    ${sectionTitle(t("configFiles"))}
    <div class="card">
      ${files.map(fileRowHtml).join("")}
      <button class="row nav-row" data-detail="config"><span class="row-icon">${extraIcons.search}</span><div class="label">${esc(files.length ? t("showLiveConfig") : t("showConfigFiles"))}</div><span class="chev">${icons.chevron}</span></button>
    </div>

    <button class="btn primary wide" id="dgCopy">${icons.copy}<span>${esc(t("copyDiagnostics"))}</span></button>
    <p class="caption gap"></p>`;
  bindCommon();
  document.getElementById("dgHealth").onclick = copyReport;
  document.getElementById("dgCopy").onclick = copyReport;
  $page.querySelectorAll("[data-copy]").forEach(b => { b.onclick = () => copyValue(b.dataset.copy); });
  $page.querySelectorAll("[data-iface]").forEach(b => {
    b.onclick = () => { const r = ifaces[b.dataset.iface]; copyValue([r.name, r.ipv4, r.ipv6].filter(Boolean).join(" ")); };
  });
  $page.querySelectorAll("[data-detail]").forEach(b => { b.onclick = () => showDetail(b.dataset.detail); });
  ensureDiagTimer();
  if (!dg.data) loadDiagnostics();
}

/** `diagnostics` shells out (≈200 ms); never overlap two loads from the 2 s timer. */
async function loadDiagnostics() {
  if (dg.loading) return;
  dg.loading = true;
  const reply = await rpc("diagnostics");
  dg.loading = false;
  if (!reply.ok) { if (!dg.data) toast(reply.error || t("failed"), "error"); return; }
  const { updated_at, ...rest } = reply.data || {};
  const sig = JSON.stringify(rest);
  const changed = sig !== dg.sig;
  dg.sig = sig;
  dg.data = reply.data || {};
  // Don't redraw under an open sheet's caller or when nothing changed (keeps hover / scroll calm).
  if (changed && onPage("diagnostics")) render({ force: true });
}

function ensureDiagTimer() {
  if (dg.timer) return;
  dg.timer = setInterval(() => {
    if (!onPage("diagnostics")) { clearInterval(dg.timer); dg.timer = 0; dg.data = null; dg.sig = ""; return; }
    loadDiagnostics();
  }, 2000);
}

// =================================================================================================
// Backup
// =================================================================================================
const bk = { password: "", note: "", allowedIds: "", expiresAt: "", allowForeign: false, busy: false };

/** A backup's name is the unix time it was made unless renamed; show that as a date (Android). */
function backupTitle(name) {
  const n = Number(name);
  if (/^\d+$/.test(String(name)) && n > 1_000_000_000) {
    try {
      return new Intl.DateTimeFormat(language(), { dateStyle: "medium", timeStyle: "short" }).format(new Date(n * 1000));
    } catch { /* fall through */ }
  }
  return name;
}

const backups = () => (Array.isArray(app.state?.backups) ? app.state.backups : []);

export function renderBackup() {
  const list = backups();
  $page.innerHTML = `
    ${subHeader(t("backup"))}
    <div class="card">
      <div class="pad">
        ${field("bkPassword", t("filePassword"), bk.password, { placeholder: "••••••••", type: "password", hint: `${t("passwordOptional")} ${t("v2boxPasswordHint")}` })}
        ${field("bkNote", t("shareNote"), bk.note, { latin: false })}
        ${field("bkAllowed", t("allowedIds"), bk.allowedIds, { placeholder: "id1,id2" })}
        ${field("bkExpires", t("expiresAt"), bk.expiresAt, { placeholder: "unix", type: "number" })}
      </div>
      <label class="row toggle-row">
        <div class="label-wrap"><div class="label">${esc(t("allowForeignDevice"))}</div></div>
        <input type="checkbox" class="switch" id="bkForeign" ${bk.allowForeign ? "checked" : ""}>
      </label>
    </div>
    <div class="card">
      <button class="row nav-row" id="bkNow" ${bk.busy ? "disabled" : ""}><span class="row-icon">${extraIcons.history}</span><div class="label">${esc(t("backupNow"))}</div></button>
      <button class="row nav-row" id="bkExportPkg" ${bk.busy ? "disabled" : ""}><span class="row-icon">${extraIcons.share}</span><div class="label">${esc(t("exportPackage"))}</div></button>
      <button class="row nav-row" id="bkImportPkg" ${bk.busy ? "disabled" : ""}><span class="row-icon">${icons.download}</span><div class="label">${esc(t("importPackage"))}</div></button>
      <button class="row nav-row" id="bkImportFile" ${bk.busy ? "disabled" : ""}><span class="row-icon">${extraIcons.inbox}</span><div class="label">${esc(t("importBackup"))}</div></button>
    </div>
    ${bk.busy ? `<div class="progress-bar"><span></span></div>` : ""}
    <div class="card">
      ${list.length ? list.map((item, i) => {
        const id = item.id || "";
        const name = item.name || id;
        return `<div class="mt-backup">
          <div class="mt-backup-name">${esc(backupTitle(name))}</div>
          <div class="mt-sub" dir="ltr">${esc(id)}</div>
          <div class="mt-chips wrap">
            <button class="chip-btn" data-bk="restore" data-i="${i}">${esc(t("restore"))}</button>
            <button class="chip-btn" data-bk="rename" data-i="${i}">${esc(t("renameBackup"))}</button>
            <button class="chip-btn" data-bk="export" data-i="${i}">${esc(t("exportBackup"))}</button>
            <button class="chip-btn danger" data-bk="delete" data-i="${i}">${esc(t("deleteBackup"))}</button>
          </div>
        </div>`;
      }).join("") : `<div class="mt-empty small">${esc(t("empty"))}</div>`}
    </div>`;
  bindCommon();
  const keep = (id, key) => { document.getElementById(id).oninput = e => { bk[key] = e.target.value; }; };
  keep("bkPassword", "password"); keep("bkNote", "note"); keep("bkAllowed", "allowedIds"); keep("bkExpires", "expiresAt");
  document.getElementById("bkForeign").onchange = e => { bk.allowForeign = e.target.checked; };
  document.getElementById("bkNow").onclick = () => busy(async () => {
    const reply = await rpc("backup");
    if (!reply.ok) return toast(reply.error || t("failed"), "error");
    mergeState(reply);
    toast(t("saved"));
  });
  document.getElementById("bkExportPkg").onclick = exportPackage;
  document.getElementById("bkImportPkg").onclick = importPackage;
  document.getElementById("bkImportFile").onclick = importBackupFile;
  $page.querySelectorAll("[data-bk]").forEach(b => {
    const item = list[Number(b.dataset.i)];
    if (!item) return;
    b.onclick = () => backupAction(b.dataset.bk, item);
  });
}

async function busy(work) {
  if (bk.busy) return;
  bk.busy = true;
  render({ force: true });
  try { await work(); } finally {
    bk.busy = false;
    await refreshState();
    if (onPage("backup_settings")) render({ force: true });
  }
}

async function backupAction(action, item) {
  const id = item.id || "";
  const name = item.name || id;
  if (action === "restore") {
    if (!(await confirmSheet(t("restore"), t("confirmRestore"), t("restore")))) return;
    return busy(async () => {
      const reply = await rpc("restore", { id });
      if (!reply.ok) return toast(reply.error || t("failed"), "error");
      mergeState(reply);
      toast(t("imported"));
    });
  }
  if (action === "rename") {
    const value = await askText(t("renameBackup"), { label: t("name"), value: name });
    if (value == null || !value.trim()) return;
    return busy(async () => {
      const reply = await rpc("rename_backup", { id, name: value.trim() });
      if (!reply.ok) return toast(reply.error || t("failed"), "error");
      mergeState(reply);
      toast(t("saved"));
    });
  }
  if (action === "export") {
    let path;
    try { path = await native("save_file", { name: "V2Open-backup.json" }); } catch (err) { return toast(err.message || t("failed"), "error"); }
    if (!path) return;
    const reply = await rpc("export_backup", { id, path });
    return toast(reply.ok ? t("saved") : (reply.error || t("failed")), reply.ok ? "ok" : "error");
  }
  if (action === "delete") {
    if (!(await confirmSheet(t("deleteBackup"), t("confirmDeleteBackup"), t("deleteBackup"), true))) return;
    return busy(async () => {
      const reply = await rpc("delete_backup", { id });
      if (!reply.ok) return toast(reply.error || t("failed"), "error");
      mergeState(reply);
    });
  }
}

async function exportPackage() {
  let path;
  try { path = await native("save_file", { name: "V2Open.v2box" }); } catch (err) { return toast(err.message || t("failed"), "error"); }
  if (!path) return;
  const args = { path, password: bk.password, note: bk.note, allowed_ids: bk.allowedIds };
  const expires = bk.expiresAt.trim();
  if (/^\d+$/.test(expires)) args.expires_at = Number(expires);
  await busy(async () => {
    const reply = await rpc("export_package", args);
    toast(reply.ok ? t("saved") : (reply.error || t("failed")), reply.ok ? "ok" : "error");
  });
}

async function importPackage() {
  let path;
  try { path = await native("pick_file", { kind: "config" }); } catch (err) { return toast(err.message || t("failed"), "error"); }
  if (!path) return;
  let note = "";
  await busy(async () => {
    const reply = await rpc("import_package", { path, password: bk.password, allow_foreign: bk.allowForeign });
    if (!reply.ok) return toast(reply.error || t("failed"), "error");
    mergeState(reply);
    note = String(reply.data?.import_note || "").trim();
    toast(t("imported"));
  });
  // Mac `pendingNote` / CreatorNoteSheet: the sender's message travels inside the package.
  if (note) await sheet({ title: t("creatorMessage"), body: `<p class="lead mt-note">${esc(note)}</p>`, actions: [{ id: "ok", label: t("save"), primary: true }] });
}

async function importBackupFile() {
  let path;
  try { path = await native("pick_file", { kind: "backup" }); } catch (err) { return toast(err.message || t("failed"), "error"); }
  if (!path) return;
  await busy(async () => {
    const reply = await rpc("import_backup", { path });
    if (!reply.ok) return toast(reply.error || t("failed"), "error");
    mergeState(reply);
    toast(t("imported"));
  });
}

// =================================================================================================
// Browser preview mock (plain browser only; inside Tauri the core answers)
// =================================================================================================
const MOCK_LOG = {
  error: [
    "2026-12-19 10:02:11 [Warning] deprecated option mux.concurrency",
    "2026-12-19 10:02:12 [Error] dial tcp 203.0.113.7:443: connection refused",
    "2026-12-19 10:02:14 [Info] core started with 2 outbounds, listening 127.0.0.1:10808",
    "2026-12-19 10:02:15 [Error] tls handshake error: unexpected eof from \"proxy\"",
  ],
  access: [
    "2026-12-19 10:03:01 from 127.0.0.1:51234 accepted tcp:example.com:443 [socks -> proxy]",
    "2026-12-19 10:03:02 inbound/socks accepted connection from 192.168.1.20:52301",
    "2026-12-19 10:03:05 from 127.0.0.1:51240 accepted udp:1.1.1.1:53 [dns-in -> direct]",
  ],
  dns: [
    "2026-12-19 10:04:00 dns: query A example.com from 127.0.0.1",
    "2026-12-19 10:04:00 DOH request https://1.1.1.1/dns-query status=200",
    "2026-12-19 10:04:01 nameserver[1] 8.8.8.8 returned NOERROR",
  ],
  sidecar: [],
};
let mockLogsCleared = false;
let mockBackups = [{ id: "b1", name: "1765000000", payload: {} }, { id: "b2", name: "Before travel", payload: {} }];

registerMock((method, args, state) => {
  const withBackups = () => ({ ok: true, data: { ...state, backups: mockBackups.map(b => ({ id: b.id, name: b.name })) } });
  if (!("backups" in state)) state.backups = mockBackups.map(b => ({ id: b.id, name: b.name }));
  const sync = () => { state.backups = mockBackups.map(b => ({ id: b.id, name: b.name })); return withBackups(); };
  switch (method) {
    case "logs": case "sidecar_logs": {
      const kind = method === "sidecar_logs" ? "sidecar" : (args.kind || "error");
      const lines = mockLogsCleared ? [] : [...(MOCK_LOG[kind] || [])];
      if (lines.length && kind !== "sidecar" && Math.random() < 0.5) lines.push(`2026-12-19 10:05:${String(Math.floor(Math.random() * 60)).padStart(2, "0")} [Info] observatory ping ${30 + Math.floor(Math.random() * 90)}ms`);
      const text = lines.join("\n");
      return { ok: true, data: { text, path: `/home/user/.local/share/V2Open/${kind === "sidecar" ? "bridges" : `${kind}.log`}`, size: text.length, lines: lines.length, kind, exists: lines.length > 0 } };
    }
    case "clear_logs": mockLogsCleared = true; return { ok: true, data: { ok: true } };
    case "diagnostics": {
      const dir = "/home/user/.local/share/V2Open";
      const file = (name, size) => ({ name, path: `${dir}/${name}`, exists: size > 0, size });
      return { ok: true, data: {
        ssid: "", network: "ethernet", interface: "eth0", wifi_iface: "", gateway: "", route_iface: "",
        core: "sing-box 1.14.4", engine: "sing-box", phase: state.runtime.phase, connected: state.runtime.connected,
        tunnel: "", profile: "Frankfurt VLESS Reality", profile_proto: "vless", endpoint: "example.com:443",
        routes: "", route_rows: [], dns: "", dns_servers: [], ifconfig: "", addresses: [],
        config: JSON.stringify({ log: { level: "warn" }, inbounds: [{ type: "mixed", listen: "127.0.0.1", listen_port: 10808 }] }, null, 2),
        proxy: "", proxy_info: {}, bootstrap_servers: ["1.1.1.1", "223.5.5.5"], vpn_dns: state.settings.remote_dns || "",
        vpn_dns_name: "Cloudflare", vpn_dns_type: "https", hwid: "0000-MOCK", ifaces: ["eth0", "lo"], iface_rows: [],
        tun: { name: "", ipv4: "", ipv6: "", kind: "tun", status: "inactive" },
        files: [file("config.json", 4211), file("xray.json", 0), file("library.json", 18400), file("error.log", 512), file("access.log", 0), file("dns.log", 0), file("core.log", 2048), file("geoip.dat", 0), file("geosite.dat", 0)],
        logging_enabled: state.settings.logging_enabled ?? true, updated_at: Math.floor(Date.now() / 1000),
      } };
    }
    case "backup": mockBackups.unshift({ id: `b${Date.now()}`, name: String(Math.floor(Date.now() / 1000)), payload: {} }); return sync();
    case "restore": return withBackups();
    case "delete_backup": mockBackups = mockBackups.filter(b => b.id !== args.id); return sync();
    case "rename_backup": {
      if (!String(args.name || "").trim()) return { ok: false, error: "backup name is required" };
      mockBackups.forEach(b => { if (b.id === args.id) b.name = args.name.trim(); });
      return sync();
    }
    case "export_backup": return args.path ? { ok: true, data: { path: args.path } } : { ok: false, error: "path is required" };
    case "export_package": return args.path ? { ok: true, data: { path: args.path, format: "v2box", files: 4, password: Boolean(args.password) } } : { ok: false, error: "path is required" };
    case "import_backup": case "import_package": case "restore_file": return sync();
    case "state": state.backups = mockBackups.map(b => ({ id: b.id, name: b.name })); return undefined;
    default: return undefined;
  }
});
