// Settings → WARP (Mac: Settings/WarpView.swift, Android: WarpScreen.kt), Clash API status
// (ClashStatusView.swift / ClashScreen.kt) and On Demand (OnDemandView.swift / OnDemandScreen.kt)
// with its rule editor (the Mac's DemandRuleSheet, a pushed page here).
import { rpc, registerMock } from "../rpc.js";
import { t } from "../i18n.js";
import {
  app, $page, esc, icons, toast, setting, profiles, rate, mergeState, refreshState, render, push, pop,
  setSetting, subHeader, sectionTitle, switchRow, selectEl, field, bindCommon, sheet, chooseSheet,
} from "../core.js";

// --- icons the shared set lacks (stroke, 24×24) ------------------------------------------------
const svg = d => `<svg viewBox="0 0 24 24" aria-hidden="true">${d}</svg>`;
export const connectionIcons = {
  cloud: svg('<path d="M7 18h10a4 4 0 0 0 .6-7.96A6 6 0 0 0 6.1 9.1 4.5 4.5 0 0 0 7 18z"/>'),
  link: svg('<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>'),
  bolt: svg('<path d="M13 3L5 13h6l-1 8 8-10h-6z"/>'),
  wifi: svg('<path d="M2.5 9a14 14 0 0 1 19 0M5.5 12.5a9.5 9.5 0 0 1 13 0M8.6 16a5 5 0 0 1 6.8 0"/><path d="M12 19.5h.01"/>'),
  timer: svg('<circle cx="12" cy="13" r="8"/><path d="M12 9v4l2.5 2M9.5 2.5h5"/>'),
  hourglass: svg('<path d="M6 3h12M6 21h12M7 3c0 5 10 5 10 9s-10 4-10 9M17 3c0 5-10 5-10 9s10 4 10 9"/>'),
  grip: svg('<path d="M5 8h14M5 12h14M5 16h14"/>'),
  search: svg('<circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/>'),
  xCircle: svg('<circle cx="12" cy="12" r="9"/><path d="M9 9l6 6M15 9l-6 6"/>'),
  clash: svg('<circle cx="5" cy="17" r="2"/><circle cx="12" cy="6" r="2"/><circle cx="19" cy="17" r="2"/><path d="M6.2 15.4l4.6-7.8M13.2 7.6l4.6 7.8M7 17h10" stroke-dasharray="2 2.5"/>'),
};
const ic = connectionIcons;

const isCurrent = page => app.stack.at(-1)?.page === page;

function formatBytes(value) {
  const b = Number(value) || 0;
  if (b < 1024) return `${b} B`;
  if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} KB`;
  if (b < 1024 ** 3) return `${(b / 1024 / 1024).toFixed(1)} MB`;
  return `${(b / 1024 ** 3).toFixed(2)} GB`;
}

// ================================================================================================
// WARP
// ================================================================================================
const warp = { name: "", license: "", wow: false, busy: false };

const warpProfiles = () => profiles().filter(p => p.protocol === "warp" || p.data?.protocol === "warp");

export function renderWarp() {
  const list = warpProfiles();
  const chainOn = Boolean(setting("warp_chain", false));
  const chainId = setting("warp_chain_id", "");
  const chainOptions = list.map(p => [p.id, p.remark || "WARP"]);
  if (list.length && !chainOptions.some(([id]) => id === chainId)) chainOptions.unshift([chainId, "—"]);
  $page.innerHTML = `
    ${subHeader(t("warpTitle"))}
    <p class="lead">${esc(t("warpHint"))}</p>
    ${sectionTitle(t("warpCreate"))}
    <div class="card">
      <div class="pad">
        ${field("wpName", t("name"), warp.name, { placeholder: warp.wow ? "WARP-on-WARP" : "WARP", latin: false })}
        ${field("wpLicense", t("warpLicense"), warp.license, { placeholder: "xxxxxxxx-xxxxxxxx-xxxxxxxx" })}
      </div>
      ${switchRow("wpWow", t("warpWow"), t("warpWowInfo"), warp.wow)}
    </div>
    <button class="btn primary wide" id="wpCreate" ${warp.busy ? "disabled" : ""}>${icons.plus}<span>${esc(warp.busy ? "…" : t("warpCreate"))}</span></button>
    ${warp.busy ? `<div class="progress-bar"><span></span></div>` : ""}
    ${sectionTitle(t("warpChain"))}
    <div class="card">
      ${switchRow("wpChain", t("warpChain"), t("warpChainInfo"), chainOn)}
      ${list.length ? `<div class="row"><span class="row-icon">${ic.link}</span><div class="label">${esc(t("warpChainTarget"))}</div>${selectEl("wpChainId", chainId, chainOptions)}</div>` : ""}
    </div>
    ${sectionTitle(t("warpTitle"))}
    <div class="card">
      ${list.length ? list.map(p => {
        const data = p.data || {};
        const registered = Boolean(data.private_key);
        const kind = data.account_type || "";
        const detail = (registered ? (kind ? `${t("warpRegistered")} · ${kind}` : t("warpRegistered")) : t("warpNotRegistered"))
          + (data.warp_wow ? ` · ${t("warpWow")}` : "");
        return `<button class="row nav-row" data-warp="${esc(p.id)}">
          <span class="row-icon warp-icon ${registered ? "" : "off"}">${ic.cloud}</span>
          <span class="info"><span class="pname">${esc(p.remark || "WARP")}</span><span class="meta">${esc(detail)}</span></span>
          ${chainOn && chainId === p.id ? `<span class="warp-chained">${ic.link}</span>` : ""}
          <span class="chev">${icons.chevron}</span></button>`;
      }).join("") : `<div class="row empty-row"><span class="caption">${esc(t("warpNone"))}</span></div>`}
    </div>`;
  bindCommon();
  document.getElementById("wpName").oninput = e => { warp.name = e.target.value; };
  document.getElementById("wpLicense").oninput = e => { warp.license = e.target.value; };
  document.getElementById("wpWow").onchange = e => {
    warp.wow = e.target.checked;
    document.getElementById("wpName").placeholder = warp.wow ? "WARP-on-WARP" : "WARP";
  };
  document.getElementById("wpCreate").onclick = createWarp;
  document.getElementById("wpChain").onchange = e => toggleChain(e.target);
  const sel = document.getElementById("wpChainId");
  if (sel) sel.onchange = () => setSetting("warp_chain_id", sel.value);
  $page.querySelectorAll("[data-warp]").forEach(b => { b.onclick = () => openWarp(b.dataset.warp); });
}

async function createWarp() {
  if (warp.busy) return;
  warp.busy = true;
  render({ force: true });
  const reply = await rpc("warp_create", { name: warp.name.trim(), license: warp.license.trim(), wow: warp.wow });
  warp.busy = false;
  if (!reply.ok) {
    toast(reply.error || t("failed"), "error");
  } else {
    mergeState(reply);
    warp.name = "";
    warp.license = "";
    toast(t("warpCreated"));
  }
  await refreshState();
  if (isCurrent("warp")) render({ force: true });
}

async function toggleChain(input) {
  const on = input.checked;
  const list = warpProfiles();
  if (on && !list.length) {
    input.checked = false;
    return toast(t("warpChainInvalid"), "warning");
  }
  if (on && !setting("warp_chain_id", "")) {
    const reply = await rpc("set", { key: "warp_chain_id", value: list[0].id });
    if (!reply.ok) toast(reply.error || t("failed"), "error");
  }
  await setSetting("warp_chain", on);
}

/**
 * The Mac opens the config editor here, whose WARP part offers "Apply license" and "New account".
 * The desktop has no config editor yet, so those two actions are in a sheet.
 */
async function openWarp(id) {
  const p = warpProfiles().find(x => x.id === id);
  if (!p) return;
  const data = p.data || {};
  const registered = Boolean(data.private_key);
  const kind = data.account_type || "";
  const r = await sheet({
    title: p.remark || "WARP",
    subtitle: registered ? (kind ? `${t("warpRegistered")} · ${kind}` : t("warpRegistered")) : t("warpNotRegistered"),
    fields: [{ id: "license", label: t("warpLicense"), value: data.license || "", placeholder: "xxxxxxxx-xxxxxxxx-xxxxxxxx", latin: true }],
    stack: true,
    actions: [
      { id: "license", label: t("warpApplyLicense"), primary: true },
      { id: "register", label: t("warpReregister") },
      { id: "", label: t("cancel"), quiet: true },
    ],
  });
  if (!r?.action) return;
  const args = r.action === "license" ? { id, license: (r.values.license || "").trim() } : { id };
  const reply = await rpc(r.action === "license" ? "warp_license" : "warp_register", args);
  if (!reply.ok) return toast(reply.error || t("failed"), "error");
  mergeState(reply);
  toast(t("saved"));
  await refreshState();
}

// ================================================================================================
// Clash API status
// ================================================================================================
const clash = {
  data: {}, delays: {}, busy: "", search: "", filter: "all", sort: "recent",
  history: [], lastTotals: null, speeds: {}, lastBytes: {}, timer: 0, loading: false,
};

/** Search, filter and sort, as the Mac's `filteredConnections` (Android `clashConnections`). */
export function clashConnections(all, search, filter, sort) {
  let rows = Array.isArray(all) ? all.slice() : [];
  const query = (search || "").trim().toLowerCase();
  if (query) {
    rows = rows.filter(row => [row.host, row.process, row.rule, row.rulePayload, row.network, (row.chains || []).join(" ")]
      .filter(Boolean).join(" ").toLowerCase().includes(query));
  }
  const direct = row => Array.isArray(row.chains) && row.chains.length > 0 && row.chains.every(c => String(c).toUpperCase().includes("DIRECT"));
  if (filter === "tcp") rows = rows.filter(r => String(r.network || "").toLowerCase() === "tcp");
  else if (filter === "udp") rows = rows.filter(r => String(r.network || "").toLowerCase() === "udp");
  else if (filter === "direct") rows = rows.filter(direct);
  else if (filter === "proxy") rows = rows.filter(r => !direct(r));
  const key = sort === "download" ? "download" : sort === "upload" ? "upload" : "start";
  const num = v => (key === "start" && typeof v === "string" ? Date.parse(v) || 0 : Number(v) || 0);
  return rows.sort((a, b) => num(b[key]) - num(a[key]));
}

function applyClash(next) {
  clash.data = next || {};
  const now = Date.now();
  const up = Number(clash.data.upload_total) || 0;
  const down = Number(clash.data.download_total) || 0;
  if (clash.lastTotals) {
    const dt = (now - clash.lastTotals.at) / 1000;
    if (dt > 0.5) {
      clash.history.push({ down: Math.max(0, down - clash.lastTotals.down) / dt / 1e6, up: Math.max(0, up - clash.lastTotals.up) / dt / 1e6 });
      if (clash.history.length > 40) clash.history.splice(0, clash.history.length - 40);
    }
  }
  clash.lastTotals = { up, down, at: now };
  for (const row of clash.data.connections || []) {
    if (!row.id) continue;
    const u = Number(row.upload) || 0;
    const d = Number(row.download) || 0;
    const prev = clash.lastBytes[row.id];
    if (prev) {
      const dt = (now - prev.at) / 1000;
      if (dt > 0.2) clash.speeds[row.id] = { up: Math.max(0, u - prev.up) / dt, down: Math.max(0, d - prev.down) / dt };
    }
    clash.lastBytes[row.id] = { up: u, down: d, at: now };
  }
}

async function loadClash(method = "clash_status", args = {}) {
  clash.loading = true;
  const reply = await rpc(method, args);
  clash.loading = false;
  if (reply.ok) applyClash(reply.data);
  else toast(reply.error || t("failed"), "error");
  if (isCurrent("clash_status")) updateClash();
}

/** Polls every 3 s while the page is on top and a tunnel is up; stops once the page is left. */
function ensureClashTimer() {
  if (clash.timer) return;
  clash.timer = setInterval(() => {
    if (!isCurrent("clash_status")) {
      clearInterval(clash.timer);
      clash.timer = 0;
      return;
    }
    if (app.runtime?.connected && !clash.loading && !document.hidden) loadClash();
  }, 3000);
}

export function renderClashStatus() {
  const chips = (name, options, value) => options.map(([key, label]) =>
    `<button class="chip ${key === value ? "on" : ""}" data-${name}="${esc(key)}">${esc(label)}</button>`).join("");
  $page.innerHTML = `
    ${subHeader(t("clashApi"))}
    <div class="card" id="clInfo"></div>
    <div id="clChart"></div>
    ${sectionTitle(t("clashProxies"))}
    <div class="card" id="clProxies"></div>
    ${sectionTitle(t("clashConnections"))}
    <div class="card">
      <div class="clash-search">
        <span class="clash-search-icon">${ic.search}</span>
        <input id="clSearch" type="search" value="${esc(clash.search)}" placeholder="${esc(t("search"))}" spellcheck="false" autocomplete="off">
      </div>
      <div class="chip-row">${chips("filter", [["all", t("clashFilterAll")], ["tcp", t("clashFilterTcp")], ["udp", t("clashFilterUdp")], ["direct", t("clashFilterDirect")], ["proxy", t("clashFilterProxy")]], clash.filter)}</div>
      <div class="segmented">${chips("sort", [["recent", t("clashSortRecent")], ["download", t("clashSortDownload")], ["upload", t("clashSortUpload")]], clash.sort)}</div>
      <div id="clConns"></div>
    </div>
    <div class="btn-pair">
      <button class="btn primary" id="clRefresh">${icons.refresh}<span>${esc(t("update"))}</span></button>
      <button class="btn danger" id="clCloseAll">${ic.xCircle}<span>${esc(t("closeAll"))}</span></button>
    </div>`;
  bindCommon();
  document.getElementById("clSearch").oninput = e => { clash.search = e.target.value; updateClashConnections(); };
  $page.querySelectorAll("[data-filter]").forEach(b => {
    b.onclick = () => { clash.filter = b.dataset.filter; $page.querySelectorAll("[data-filter]").forEach(x => x.classList.toggle("on", x === b)); updateClashConnections(); };
  });
  $page.querySelectorAll("[data-sort]").forEach(b => {
    b.onclick = () => { clash.sort = b.dataset.sort; $page.querySelectorAll("[data-sort]").forEach(x => x.classList.toggle("on", x === b)); updateClashConnections(); };
  });
  document.getElementById("clRefresh").onclick = () => loadClash();
  document.getElementById("clCloseAll").onclick = () => loadClash("clash_close", { id: "" });
  updateClash();
  ensureClashTimer();
  if (!clash.loading && (!clash.lastTotals || Date.now() - clash.lastTotals.at > 2500)) loadClash();
}

function updateClash() {
  const d = clash.data || {};
  const info = document.getElementById("clInfo");
  if (!info) return;
  const port = Number(d.port) || 0;
  const infoRow = (title, value) => `<div class="row info-row"><div class="label">${esc(title)}</div><div class="value" dir="ltr">${esc(value || "-")}</div></div>`;
  info.innerHTML = infoRow("Port", port > 0 ? String(port) : "-")
    + infoRow(t("connected"), t(d.connected ? "connected" : "disconnected"))
    + infoRow(t("upload"), formatBytes(d.upload_total))
    + infoRow(t("download"), formatBytes(d.download_total));

  document.getElementById("clChart").innerHTML = clash.history.length > 1 ? `
    ${sectionTitle(t("clashTrafficHistory"))}
    <div class="card pad clash-chart">${trafficChart(clash.history)}
      <div class="chart-legend"><span class="down">↓ ${esc(t("download"))}</span><span class="up">↑ ${esc(t("upload"))}</span><span class="unit">${esc(t("unitMBps"))}</span></div>
    </div>` : "";

  const proxies = d.proxies && typeof d.proxies === "object" ? d.proxies : {};
  const names = Object.keys(proxies).sort();
  const proxyBox = document.getElementById("clProxies");
  proxyBox.innerHTML = names.length ? names.map(name => proxyRow(name, proxies[name] || {})).join("") : `<div class="row empty-row"><span class="caption">${esc(t("empty"))}</span></div>`;
  proxyBox.querySelectorAll("[data-delay]").forEach(b => { b.onclick = () => clashDelay(b.dataset.delay); });
  proxyBox.querySelectorAll("[data-pick]").forEach(b => {
    b.onclick = () => { if (!b.classList.contains("on")) loadClash("clash_select", { group: b.dataset.group, name: b.dataset.pick }); };
  });
  updateClashConnections();
}

function proxyRow(name, item) {
  const now = item.now || "";
  const all = Array.isArray(item.all) ? item.all : [];
  const history = Array.isArray(item.history) ? item.history : [];
  const delay = clash.delays[name] ?? (Number(history.at(-1)?.delay) || 0);
  const busy = clash.busy === name;
  return `<div class="clash-item">
    <div class="clash-head">
      <div class="info"><div class="pname" dir="auto">${esc(name)}</div><div class="meta" dir="auto">${esc([item.type, now].filter(Boolean).join("  ·  "))}</div></div>
      ${delay > 0 ? `<span class="clash-delay" dir="ltr">${delay} ms</span>` : ""}
      <button class="icon-btn clash-act" data-delay="${esc(name)}" ${busy ? "disabled" : ""} aria-label="${esc(t("pingLabel"))}">${busy ? ic.hourglass : ic.timer}</button>
    </div>
    ${all.length ? `<div class="chip-row tight">${all.map(option => `<button class="chip small ${option === now ? "on" : ""}" data-group="${esc(name)}" data-pick="${esc(option)}" dir="auto">${esc(option)}</button>`).join("")}</div>` : ""}
  </div>`;
}

async function clashDelay(name) {
  clash.busy = name;
  updateClash();
  const reply = await rpc("clash_delay", { name });
  const ms = Number(reply.data?.delay) || 0;
  if (ms > 0) clash.delays[name] = ms;
  else if (!reply.ok) toast(reply.error || t("failed"), "error");
  clash.busy = "";
  if (isCurrent("clash_status")) updateClash();
}

function updateClashConnections() {
  const box = document.getElementById("clConns");
  if (!box) return;
  const rows = clashConnections(clash.data.connections, clash.search, clash.filter, clash.sort);
  box.innerHTML = rows.length ? rows.map(item => {
    const chains = (item.chains || []).join(" → ");
    const speed = clash.speeds[item.id];
    const rule = item.rule || "";
    const payload = item.rulePayload || "";
    return `<div class="clash-item">
      <div class="clash-head">
        <div class="info"><div class="pname" dir="ltr">${esc(item.host || "-")}</div><div class="meta" dir="ltr">${esc([item.network, item.process].filter(Boolean).join(" · "))}</div></div>
        <button class="icon-btn clash-act" data-close="${esc(item.id || "")}" aria-label="${esc(t("cancel"))}">${ic.xCircle}</button>
      </div>
      ${rule || payload ? `<div class="clash-line">${esc(t("clashRule"))}: <span dir="ltr">${esc(rule + (payload ? ` / ${payload}` : ""))}</span></div>` : ""}
      ${chains ? `<div class="clash-line">${esc(t("clashChains"))}: <span dir="ltr">${esc(chains)}</span></div>` : ""}
      <div class="clash-line" dir="ltr"><span>↑ ${esc(formatBytes(item.upload))}</span><span>↓ ${esc(formatBytes(item.download))}</span>
        ${speed && (speed.up > 0 || speed.down > 0) ? `<span class="speed">${esc(t("clashSpeed"))}: ↑${esc(rate(Math.round(speed.up)))} ↓${esc(rate(Math.round(speed.down)))}</span>` : ""}</div>
    </div>`;
  }).join("") : `<div class="row empty-row clash-empty"><span class="caption">${esc(t("clashNoMatch"))}</span></div>`;
  box.querySelectorAll("[data-close]").forEach(b => { b.onclick = () => loadClash("clash_close", { id: b.dataset.close }); });
}

/** Download (cyan) and upload (violet) MB/s, the Mac's line chart without axes. */
function trafficChart(samples) {
  const w = 600, h = 120;
  const top = Math.max(0.01, ...samples.map(s => Math.max(s.down, s.up)));
  const step = w / Math.max(1, samples.length - 1);
  const line = pick => samples.map((s, i) => `${(i * step).toFixed(1)},${(h - (pick(s) / top) * (h - 4) - 2).toFixed(1)}`).join(" ");
  return `<svg class="traffic-chart" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none" dir="ltr" aria-hidden="true">
    ${[0, 0.5, 1].map(f => `<line x1="0" x2="${w}" y1="${(h * f).toFixed(1)}" y2="${(h * f).toFixed(1)}" class="grid"/>`).join("")}
    <polyline points="${line(s => s.down)}" class="down"/>
    <polyline points="${line(s => s.up)}" class="up"/>
  </svg>`;
}

// ================================================================================================
// On Demand
// ================================================================================================
/** A line of `on_demand_text`: `network,ssid|ssid,action`, as the Mac's `DemandRule`. */
export function parseDemandRule(line) {
  const parts = String(line).split(",");
  if (parts.length < 3) return null;
  const head = parts.slice(0, 2).map(s => s.trim());
  const action = parts.slice(2).join(",").trim();
  const ssids = head[1].split("|").map(s => s.trim()).filter(s => s && s !== "*");
  return { network: head[0] || "any", ssids, action: action || "connect" };
}
export const demandLine = r => `${r.network},${r.ssids.length ? r.ssids.join("|") : "*"},${r.action}`;
const demandRules = () => String(setting("on_demand_text", "") || "").split("\n").map(parseDemandRule).filter(Boolean);
const saveDemandRules = rules => setSetting("on_demand_text", rules.map(demandLine).join("\n"));

const demandActionLabel = a => (a === "disconnect" ? t("disconnect") : a === "ignore" ? t("demandIgnore") : t("connect"));
const demandNetworkLabel = n => ({ wifi: t("demandNetworkWifi"), ethernet: t("demandNetworkEthernet"), cellular: t("demandNetworkCellular") }[n] || t("demandNetworkAny"));

/** The network the rules see now: the core's `runtime.network` and `runtime.ssid` (the core reads
 *  the Wi-Fi name on Windows / Linux too, and applies On Demand in `tick`). */
function currentNetworkText() {
  const rt = app.runtime || {};
  const ssid = rt.ssid || "";
  const kind = ssid ? "wifi" : rt.network || "";
  if (!kind) return "—";
  const name = kind === "other" ? t("demandNetworkAny") : demandNetworkLabel(kind);
  return ssid ? `${name} · ${ssid}` : name;
}

export function renderOnDemand() {
  ruleDraft = null;
  const rules = demandRules();
  $page.innerHTML = `
    ${subHeader(t("onDemandTitle"))}
    <p class="lead">${esc(t("onDemandDesc"))}</p>
    <div class="card">
      ${switchRow("odOn", t("demand"), "", Boolean(setting("on_demand", false)))}
      <div class="row"><span class="row-icon">${ic.wifi}</span><div class="label">${esc(t("ssid"))}</div><div class="value ellipsis" id="odNet" dir="auto">${esc(currentNetworkText())}</div></div>
    </div>
    ${sectionTitle(t("onDemandRules"))}
    <div class="card">
      <div id="odRules">${demandRowsHtml(rules)}</div>
      ${rules.length ? `<p class="caption od-reorder">${esc(t("onDemandReorder"))}</p>` : ""}
      <div class="pad od-add"><button class="btn wide" id="odAdd">${icons.plus}<span>${esc(t("addRule"))}</span></button></div>
    </div>
    ${sectionTitle(t("onDemandHow"))}
    <div class="card pad od-help">
      <p class="caption">${esc(t("onDemandExplainerDesktop"))}</p>
      <p class="caption">${esc(t("onDemandConnectHelp"))}</p>
      <p class="caption">${esc(t("onDemandDisconnectHelp"))}</p>
      <p class="caption">${esc(t("onDemandIgnoreHelp"))}</p>
    </div>`;
  bindCommon();
  document.getElementById("odOn").onchange = e => setSetting("on_demand", e.target.checked);
  document.getElementById("odAdd").onclick = () => push("on_demand_rule", { index: -1 });
  bindDemandRows(rules);
}

function demandRowsHtml(rules) {
  if (!rules.length) return `<div class="row empty-row"><span class="caption">${esc(t("onDemandEmpty"))}</span></div>`;
  return rules.map((r, i) => {
    const net = demandNetworkLabel(r.network);
    return `<div class="row od-rule" data-rule="${i}" tabindex="0" role="button">
      <span class="info"><span class="pname">${esc(demandActionLabel(r.action))}</span>
        <span class="meta" dir="auto">${esc(r.ssids.length ? `${net} · ${r.ssids.join(", ")}` : net)}</span></span>
      <span class="od-grip" data-grip="${i}" title="${esc(t("onDemandReorder"))}">${ic.grip}</span>
    </div>`;
  }).join("");
}

function bindDemandRows(rules) {
  const box = document.getElementById("odRules");
  box.querySelectorAll("[data-rule]").forEach(row => {
    const i = Number(row.dataset.rule);
    row.onclick = e => { if (!e.target.closest("[data-grip]")) push("on_demand_rule", { index: i }); };
    row.onkeydown = e => {
      if (e.key === "Enter") push("on_demand_rule", { index: i });
      // Keyboard reorder: Alt + ↑ / ↓.
      if (e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
        e.preventDefault();
        const j = i + (e.key === "ArrowUp" ? -1 : 1);
        if (j < 0 || j >= rules.length) return;
        const next = rules.slice();
        next.splice(j, 0, next.splice(i, 1)[0]);
        saveDemandRules(next);
      }
    };
    // The Mac's context menu: Edit / Delete.
    row.oncontextmenu = async e => {
      e.preventDefault();
      const pick = await chooseSheet(demandActionLabel(rules[i].action), [["edit", t("edit")], ["delete", t("delete")]]);
      if (pick === "edit") push("on_demand_rule", { index: i });
      if (pick === "delete") saveDemandRules(rules.filter((_, k) => k !== i));
    };
  });
  // Drag to reorder by the handle (pointer events: Tauri's file drop turns off HTML5 drag on Windows).
  box.querySelectorAll("[data-grip]").forEach(grip => {
    grip.onpointerdown = e => {
      e.preventDefault();
      let order = rules.slice();
      let from = Number(grip.dataset.grip);
      const start = from;
      box.classList.add("dragging");
      const mark = () => box.querySelectorAll("[data-rule]").forEach(r => r.classList.toggle("drag-src", Number(r.dataset.rule) === from));
      mark();
      const move = ev => {
        const over = document.elementFromPoint(ev.clientX, ev.clientY)?.closest?.("[data-rule]");
        if (!over || !box.contains(over)) return;
        const to = Number(over.dataset.rule);
        if (to === from) return;
        order.splice(to, 0, order.splice(from, 1)[0]);
        from = to;
        box.innerHTML = demandRowsHtml(order);
        mark();
      };
      const up = () => {
        window.removeEventListener("pointermove", move);
        window.removeEventListener("pointerup", up);
        window.removeEventListener("pointercancel", up);
        box.classList.remove("dragging");
        if (from !== start) saveDemandRules(order);
        else render({ force: true });
      };
      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", up);
      window.addEventListener("pointercancel", up);
    };
  });
}

// --- rule editor (the Mac's DemandRuleSheet) ----------------------------------------------------
let ruleDraft = null;

export function renderOnDemandRule(params) {
  const index = Number(params.index ?? -1);
  const isNew = index < 0;
  if (!ruleDraft || ruleDraft._for !== index) {
    const src = isNew ? null : demandRules()[index];
    ruleDraft = { ...(src || { network: "wifi", ssids: [], action: "connect" }), ssids: [...(src?.ssids || [])], pending: "", _for: index };
  }
  const d = ruleDraft;
  $page.innerHTML = `
    ${subHeader(t(isNew ? "addRule" : "editRule"))}
    <p class="lead">${esc(t("onDemandRuleSettings"))}</p>
    <div class="card">
      <div class="row"><span class="row-icon">${ic.bolt}</span><div class="label">${esc(t("demandAction"))}</div>
        ${selectEl("odAction", d.action, [["connect", t("connect")], ["disconnect", t("disconnect")], ["ignore", t("demandIgnore")]])}</div>
      <div class="row"><span class="row-icon">${ic.wifi}</span><div class="label">${esc(t("demandNetwork"))}</div>
        ${selectEl("odNetwork", d.network, [["any", t("demandNetworkAny")], ["wifi", t("demandNetworkWifi")], ["ethernet", t("demandNetworkEthernet")], ["cellular", t("demandNetworkCellular")]])}</div>
    </div>
    <div class="card pad">
      <span class="field-label">${esc(t("demandSsid"))}</span>
      ${d.ssids.length
        ? `<div class="ssid-chips">${d.ssids.map((s, i) => `<button class="ssid-chip" data-ssid="${i}" dir="auto"><span>${esc(s)}</span>${icons.x}</button>`).join("")}</div>`
        : `<p class="caption">${esc(t("demandEmptySsids"))}</p>`}
      <div class="ssid-add">
        <input id="odSsid" type="text" value="${esc(d.pending)}" placeholder="${esc(t("demandEnterSsid"))}" spellcheck="false" autocomplete="off" dir="auto">
        <button class="icon-btn round" id="odSsidAdd" aria-label="${esc(t("addRule"))}">${icons.plus}</button>
      </div>
    </div>
    <button class="btn primary wide" id="odSave">${icons.check}<span>${esc(t("save"))}</span></button>
    ${isNew ? "" : `<button class="btn danger wide" id="odDelete">${icons.trash}<span>${esc(t("delete"))}</span></button>`}`;
  bindCommon();
  document.getElementById("odAction").onchange = e => { d.action = e.target.value; };
  document.getElementById("odNetwork").onchange = e => { d.network = e.target.value; };
  const input = document.getElementById("odSsid");
  input.oninput = e => { d.pending = e.target.value; };
  const addSsid = () => {
    const name = d.pending.trim();
    if (name && !d.ssids.includes(name)) d.ssids.push(name);
    d.pending = "";
    render({ force: true });
    document.getElementById("odSsid")?.focus();
  };
  input.onkeydown = e => { if (e.key === "Enter") { e.preventDefault(); addSsid(); } };
  document.getElementById("odSsidAdd").onclick = addSsid;
  $page.querySelectorAll("[data-ssid]").forEach(b => {
    b.onclick = () => { d.ssids.splice(Number(b.dataset.ssid), 1); render({ force: true }); };
  });
  document.getElementById("odSave").onclick = async () => {
    // A name typed but not added with + still counts, as the user expects (Android does the same).
    const pending = d.pending.trim();
    const ssids = pending && !d.ssids.includes(pending) ? [...d.ssids, pending] : d.ssids;
    const rule = { network: d.network, ssids, action: d.action };
    const rules = demandRules();
    if (isNew) rules.push(rule); else rules[index] = rule;
    ruleDraft = null;
    await saveDemandRules(rules);
    pop();
  };
  const del = document.getElementById("odDelete");
  if (del) del.onclick = async () => {
    ruleDraft = null;
    await saveDemandRules(demandRules().filter((_, k) => k !== index));
    pop();
  };
}

/** Call when leaving pages by switching tabs (drops an unsaved rule draft). */
export function resetConnectionDrafts() { ruleDraft = null; }

// ================================================================================================
// Browser-preview mock answers
// ================================================================================================
let mockConns = null;
registerMock((method, args, state) => {
  const ok = data => ({ ok: true, data });
  const s = state.settings;
  switch (method) {
    case "warp_create": {
      if (args.license && !/^[A-Za-z0-9]{8}-[A-Za-z0-9]{8}-[A-Za-z0-9]{8}$/.test(args.license)) return { ok: false, error: "invalid WARP license key" };
      const local = state.groups.find(g => g.kind === "local") || state.groups[0];
      const id = "w" + Date.now();
      local.profiles.push({ id, remark: args.name || (args.wow ? "WARP-on-WARP" : "WARP"), protocol: "warp", address: "engage.cloudflareclient.com", port: 2408, ping: -1,
        data: { protocol: "warp", private_key: "mock", account_type: args.license ? "limited" : "free", warp_wow: Boolean(args.wow), license: args.license || "" } });
      return ok({ ...state, created_id: id });
    }
    case "warp_register": case "warp_license": {
      const p = state.groups.flatMap(g => g.profiles).find(x => x.id === args.id);
      if (!p) return { ok: false, error: "profile not found" };
      if (method === "warp_license") {
        if (!/^[A-Za-z0-9]{8}-[A-Za-z0-9]{8}-[A-Za-z0-9]{8}$/.test(args.license || "")) return { ok: false, error: "invalid WARP license key" };
        p.data = { ...p.data, license: args.license, account_type: "limited" };
      } else p.data = { ...p.data, private_key: "mock2" };
      return ok(state);
    }
    case "clash_status": case "clash_select": case "clash_close": case "clash_delay": {
      const connected = Boolean(state.runtime.connected);
      if (method === "clash_delay") return args.name ? ok({ delay: 60 + Math.round(Math.random() * 300) }) : { ok: false, error: "missing proxy name" };
      if (!mockConns) {
        mockConns = { up: 0, down: 0, now: "Frankfurt VLESS Reality", rows: [
          { id: "c1", host: "www.google.com:443", network: "tcp", process: "chrome.exe", rule: "final", rulePayload: "", chains: ["proxy"], upload: 0, download: 0, start: "2026-12-19T10:00:00Z" },
          { id: "c2", host: "api.digikala.com:443", network: "tcp", process: "firefox", rule: "geosite", rulePayload: "ir", chains: ["DIRECT"], upload: 0, download: 0, start: "2026-12-19T10:01:00Z" },
          { id: "c3", host: "1.1.1.1:53", network: "udp", process: "", rule: "dns", rulePayload: "", chains: ["proxy"], upload: 0, download: 0, start: "2026-12-19T10:02:00Z" },
        ] };
      }
      if (method === "clash_select") mockConns.now = args.name;
      if (method === "clash_close") mockConns.rows = args.id ? mockConns.rows.filter(r => r.id !== args.id) : [];
      if (!connected) return ok({ connected: false, port: s.clash_port || 9097, proxies: {}, connections: [] });
      mockConns.rows.forEach(r => { r.upload += Math.round(Math.random() * 4e4); r.download += Math.round(Math.random() * 6e5); });
      mockConns.up = mockConns.rows.reduce((a, r) => a + r.upload, 0);
      mockConns.down = mockConns.rows.reduce((a, r) => a + r.download, 0);
      const all = ["Frankfurt VLESS Reality", "Amsterdam Trojan", "Tokyo Hysteria2"];
      return ok({
        connected: true, port: s.clash_port || 9097,
        proxies: {
          proxy: { type: "Selector", now: mockConns.now, all, history: [] },
          "auto": { type: "URLTest", now: all[0], all, history: [{ delay: 84 }] },
          DIRECT: { type: "Direct", history: [] },
        },
        connections: mockConns.rows, upload_total: mockConns.up, download_total: mockConns.down,
      });
    }
    case "demand_action": return ok({ enabled: Boolean(s.on_demand), action: s.on_demand ? "connect" : null });
    default: return undefined;
  }
});
