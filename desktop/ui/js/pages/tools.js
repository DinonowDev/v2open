// Tools tab (Mac: Tools/ToolsView.swift) and its pages: clean-IP scanner (CleanIPView.swift),
// fragment finder (FragmentFinderView.swift) and speed test (Home/SpeedTestView.swift).
import { rpc, native, writeClipboard } from "../rpc.js";
import { t } from "../i18n.js";
import {
  app, $page, esc, icons, toast, setting, selectedProfile, profileName, pingColor, mergeState,
  refreshState, render, subHeader, pageTitle, sectionTitle, field, bindCommon,
} from "../core.js";
import { connectionIcons } from "./connection.js";
import { advancedIcons } from "./advanced.js";

// --- Tools root ------------------------------------------------------------------------------
const toolIcons = {
  lock: '<svg viewBox="0 0 24 24"><rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/></svg>',
  unlock: '<svg viewBox="0 0 24 24"><rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 7.5-2"/></svg>',
  wifi: '<svg viewBox="0 0 24 24"><path d="M2 9a15 15 0 0 1 20 0M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0"/><circle cx="12" cy="19.5" r="1" fill="currentColor"/></svg>',
  cable: '<svg viewBox="0 0 24 24"><path d="M9 3v4M15 3v4M7 7h10v4a5 5 0 0 1-10 0zM12 16v5"/></svg>',
  stetho: '<svg viewBox="0 0 24 24"><path d="M5 3v6a5 5 0 0 0 10 0V3"/><path d="M10 14v2a5 5 0 0 0 10 0v-2"/><circle cx="20" cy="12" r="2"/></svg>',
};

let toolPassword = "";

/** Mac `ToolsView`: hero with file paths, a three-tile snapshot, shortcuts and the catalog card. */
export function renderTools() {
  const rt = app.runtime || {};
  const on = Boolean(rt.connected);
  const ssid = rt.ssid || "";
  const network = rt.network || "";
  const lanOn = Boolean(setting("lan_sharing", false));
  const loggingOn = setting("logging_enabled", true) !== false;
  const netLabel = { wifi: t("demandNetworkWifi"), ethernet: t("demandNetworkEthernet"), cellular: t("demandNetworkCellular") }[network]
    || (network ? t("networkOther") : (rt.tunnel || "—"));
  const netIcon = { wifi: toolIcons.wifi, ethernet: toolIcons.cable, cellular: advancedIcons.antenna }[network] || icons.network;
  const level = { error: "logError", warning: "logWarning", info: "logInfo", debug: "logDebug" }[setting("loglevel", "none")] || "logNone";
  const tiles = [
    ["advanced", t("advancedTitle"), advancedIcons.sliders, "var(--cyan)"],
    ["logs", t("logs"), icons.file, "var(--speed-up)"],
    ["diagnostics", t("diagnostics"), toolIcons.stetho, "var(--green)"],
    ["clash_status", t("clashApi"), connectionIcons.clash, "var(--accent)"],
    ["on_demand", t("onDemandTitle"), connectionIcons.bolt, "var(--cyan)"],
    ["backup_settings", t("backup"), icons.download, "var(--speed-up)"],
    ["network_settings", t("inbounds"), advancedIcons.antenna, "var(--green)"],
    ["clean_ip", t("cleanIpTitle"), icons.radar, "var(--accent)"],
    ["fragment_finder", t("fragmentFinder"), icons.scissors, "var(--ping-warn)"],
  ];
  const snap = (icon, title, value, tint) => `<div class="tool-snap" style="--tint:${tint}">
    <div class="ts-head">${icon}<span>${esc(title)}</span></div><div class="ts-value">${esc(value)}</div></div>`;
  const pathRow = (name, path) => path ? `<button class="tool-path" data-reveal="${esc(path)}">
    <span class="tp-name">${esc(name)}</span><span class="tp-path" dir="ltr">${esc(path)}</span>${icons.folder}</button>` : "";
  $page.innerHTML = `
    ${subHeader(t("more"))}
    <div class="card tools-hero">
      <div class="hero-row">
        <div class="hero-icon ${on ? "on" : ""}">${on ? icons.shield : icons.wrench}</div>
        <div class="hero-text">
          <div class="hero-title" dir="auto">${esc(ssid || t("more"))}</div>
          <div class="caption">${esc(t("toolsHint"))}</div>
          <div class="hero-state ${on ? "on" : ""}">${esc(t(on ? "connected" : "disconnected"))}</div>
        </div>
      </div>
      ${pathRow("config.json", rt.config_path || app.state?.config_path)}
      ${pathRow("core.log", rt.log_path || app.state?.log_path)}
    </div>
    <div class="tool-snaps">
      ${snap(netIcon, t("networkWifi"), netLabel, "var(--cyan)")}
      ${snap(advancedIcons.antenna, t("lanSharing"), lanOn ? t("proxyActive") : t("diagNone"), lanOn ? "var(--green)" : "var(--muted)")}
      ${snap(icons.file, t("logs"), loggingOn ? t(level) : t("diagNone"), loggingOn ? "var(--speed-up)" : "var(--muted)")}
    </div>
    ${sectionTitle(t("shortcuts"))}
    <div class="tool-grid">
      ${tiles.map(([page, title, icon, tint]) => `
        <button class="tool-tile" data-push="${page}" style="--tint:${tint}">
          <span class="tool-icon">${icon}</span><span class="tool-title">${esc(title)}</span>
        </button>`).join("")}
    </div>
    ${sectionTitle(t("catalogTools"))}
    <div class="card pad catalog-card">
      <div class="caption">${esc(t("filePassword"))}</div>
      <label class="field"><span class="field-in has-icon"><span class="fi-icon">${toolIcons.lock}</span>
        <input id="toolPass" type="password" placeholder="••••••••" value="${esc(toolPassword)}" autocomplete="off" spellcheck="false" dir="ltr"></span></label>
      <div class="btn-pair"><button class="btn wide" data-cat="seal">${toolIcons.lock}<span>${esc(t("seal"))}</span></button>
        <button class="btn wide" data-cat="unseal">${toolIcons.unlock}<span>${esc(t("unseal"))}</span></button></div>
      <div class="btn-pair"><button class="btn wide" data-cat="lock">${toolIcons.lock}<span>${esc(t("lock"))}</span></button>
        <button class="btn wide" data-cat="unlock">${toolIcons.unlock}<span>${esc(t("unlock"))}</span></button></div>
      <button class="btn primary wide" data-cat="xray">${icons.copy}<span>${esc(t("xray"))}</span></button>
    </div>`;
  bindCommon();
  document.getElementById("toolPass").oninput = e => { toolPassword = e.target.value; };
  $page.querySelectorAll("[data-reveal]").forEach(b => {
    b.onclick = () => native("reveal_path", { path: b.dataset.reveal }).catch(e => toast(String(e), "error"));
  });
  $page.querySelectorAll("[data-cat]").forEach(b => { b.onclick = () => catalogAction(b.dataset.cat); });
}

/** Mac `ToolsView.seal / unseal / lock` and the Xray copy. */
async function catalogAction(kind) {
  try {
    if (kind === "xray") {
      const data = await rpc("xray_json", {});
      await writeClipboard(data?.text || "");
      return toast(t("copied"), "success");
    }
    if (kind === "seal") {
      const path = await native("save_file", { name: "V2Open.v2open" });
      if (!path) return;
      await rpc("seal", { password: toolPassword, path });
      return toast(t("saved"), "success");
    }
    if (kind === "unseal") {
      const path = await native("pick_file", { kind: "config" });
      if (!path) return;
      mergeState(await rpc("unseal", { password: toolPassword, path }));
      toast(t("imported"), "success");
      return render({ force: true });
    }
    const id = app.state?.groups?.[0]?.id || "";
    mergeState(await rpc(kind === "lock" ? "lock_group" : "unlock_group", { id, password: toolPassword }));
    toast(t("saved"), "success");
    render({ force: true });
  } catch (e) {
    toast(String(e?.message || e) || t("failed"), "error");
  }
}

// --- Clean IP scanner ------------------------------------------------------------------------
const clean = { count: "100", port: "443", ranges: "", busy: false, results: [], summary: "" };

export function renderCleanIp() {
  const hasProfile = Boolean(selectedProfile());
  $page.innerHTML = `
    ${subHeader(t("cleanIpTitle"))}
    <p class="lead">${esc(t("cleanIpHint"))}</p>
    <div class="card pad">
      <div class="field-pair">
        ${field("ciCount", t("cleanIpCount"), clean.count, { placeholder: "100", type: "number" })}
        ${field("ciPort", t("cleanIpPort"), clean.port, { placeholder: "443", type: "number" })}
      </div>
      ${field("ciRanges", t("cleanIpRanges"), clean.ranges, { placeholder: "104.16.0.0/13", multiline: true, hint: t("cleanIpRangesHint"), rows: 2 })}
    </div>
    <button class="btn primary wide" id="ciScan" ${clean.busy ? "disabled" : ""}>${icons.radar}<span>${esc(clean.busy ? t("testing") : t("cleanIpScan"))}</span></button>
    ${clean.busy ? `<div class="progress-bar"><span></span></div>` : ""}
    ${clean.summary ? `<p class="caption gap">${esc(clean.summary)}</p>` : ""}
    ${clean.results.length ? `${sectionTitle(t("cleanIpResults"))}<div class="card">${clean.results.map((r, i) => `
      <div class="row result-row">
        <div class="info"><div class="pname" dir="ltr">${esc(r.ip)}</div>
          <div class="meta" dir="ltr" style="color:${pingColor(r.ms)}">${esc(r.colo ? `${r.ms} ms · ${r.colo}` : `${r.ms} ms`)}</div></div>
        <button class="btn small quiet" data-copy="${i}">${icons.copy}<span>${esc(t("copyIp"))}</span></button>
        <button class="btn small primary" data-use="${i}" ${hasProfile ? "" : "disabled"}>${icons.check}<span>${esc(t("cleanIpUse"))}</span></button>
      </div>`).join("")}</div>` : ""}`;
  bindCommon();
  const keep = (id, key) => { document.getElementById(id).oninput = e => { clean[key] = e.target.value; }; };
  keep("ciCount", "count"); keep("ciPort", "port"); keep("ciRanges", "ranges");
  document.getElementById("ciScan").onclick = scanCleanIps;
  $page.querySelectorAll("[data-copy]").forEach(b => {
    b.onclick = async () => { if (await writeClipboard(clean.results[b.dataset.copy].ip)) toast(t("copied")); };
  });
  $page.querySelectorAll("[data-use]").forEach(b => { b.onclick = () => applyCleanIp(clean.results[b.dataset.use].ip); });
}

async function scanCleanIps() {
  clean.busy = true;
  clean.summary = "";
  render({ force: true });
  const args = { count: parseInt(clean.count, 10) || 100, port: parseInt(clean.port, 10) || 443 };
  if (clean.ranges.trim()) args.ranges = clean.ranges.trim();
  const reply = await rpc("scan_clean_ips", args);
  clean.busy = false;
  if (!reply.ok) {
    toast(reply.error || t("failed"), "error");
  } else {
    clean.results = reply.data.results || [];
    clean.summary = t("cleanIpSummary", { ok: reply.data.ok ?? 0, tested: reply.data.tested ?? 0 });
  }
  render({ force: true });
}

async function applyCleanIp(ip) {
  const p = selectedProfile();
  if (!p) return;
  const reply = await rpc("clean_ip_apply", { id: p.id, ip });
  if (!reply.ok) return toast(reply.error || t("failed"), "error");
  mergeState(reply);
  toast(t("cleanIpApplied"));
  await refreshState();
}

// --- Fragment finder -------------------------------------------------------------------------
const frag = { busy: false, report: null };

function fragmentCurrent() {
  if (!setting("fragment_enabled", false)) return t("fragmentOff");
  return `${setting("fragment_length", "")} · ${setting("fragment_interval", "")} ms`;
}

function candidateRow(title, ok, tries, ms, highlight) {
  return `<div class="row cand-row ${highlight ? "best" : ""}">
    <span class="cand-mark ${ok > 0 ? "ok" : ""}">${ok > 0 ? icons.check : icons.x}</span>
    <div class="label" dir="ltr">${esc(title)}</div>
    <div class="value" dir="ltr">${esc(ms > 0 ? `${ok}/${tries} · ${ms} ms` : `${ok}/${tries}`)}</div>
  </div>`;
}

export function renderFragmentFinder() {
  const p = selectedProfile();
  const r = frag.report;
  let result = "";
  if (r) {
    const base = r.baseline || {};
    const best = r.best || null;
    const same = item => best && item.packets === best.packets && item.length === best.length && item.interval === best.interval;
    result = `
      <p class="verdict ${r.needed === false ? "good" : "warn"}">${esc(r.needed === false ? t("fragmentNotNeeded") : t("fragmentNeeded"))}</p>
      <div class="card">
        ${candidateRow(t("fragmentPlain"), base.ok || 0, base.tries || 0, base.ms || 0, false)}
        ${(r.results || []).map(item => candidateRow(`${item.packets} · ${item.length} · ${item.interval} ms`, item.ok || 0, item.tries || 0, item.ms || 0, same(item))).join("")}
      </div>
      ${best ? `<button class="btn primary wide" id="ffApply">${icons.check}<span>${esc(t("fragmentApply"))}</span></button>` : `<p class="caption">${esc(t("fragmentNone"))}</p>`}`;
  }
  $page.innerHTML = `
    ${subHeader(t("fragmentFinder"))}
    <p class="lead">${esc(t("fragmentFinderHint"))}</p>
    <div class="card">
      <div class="row"><span class="row-icon">${icons.server}</span><div class="label">${esc(t("selectedConfig"))}</div><div class="value ellipsis">${esc(p ? profileName(p) : t("none"))}</div></div>
      <div class="row"><span class="row-icon">${icons.scissors}</span><div class="label">${esc(t("fragmentCurrent"))}</div><div class="value" dir="ltr">${esc(fragmentCurrent())}</div></div>
    </div>
    <button class="btn primary wide" id="ffFind" ${frag.busy || !p ? "disabled" : ""}>${icons.scissors}<span>${esc(frag.busy ? t("testing") : t("fragmentFind"))}</span></button>
    ${frag.busy ? `<div class="progress-bar"><span></span></div>` : ""}
    ${result}`;
  bindCommon();
  document.getElementById("ffFind").onclick = findFragment;
  const apply = document.getElementById("ffApply");
  if (apply) apply.onclick = applyFragment;
}

async function findFragment() {
  const p = selectedProfile();
  if (!p) return;
  frag.busy = true;
  frag.report = null;
  render({ force: true });
  const reply = await rpc("find_fragment", { id: p.id });
  frag.busy = false;
  if (!reply.ok) toast(reply.error || t("failed"), "error");
  else frag.report = reply.data;
  render({ force: true });
}

async function applyFragment() {
  const best = frag.report?.best;
  if (!best) return;
  const reply = await rpc("fragment_apply", { packets: best.packets || "", length: best.length || "", interval: best.interval || "" });
  if (!reply.ok) return toast(reply.error || t("failed"), "error");
  mergeState(reply);
  toast(t("fragmentApplied"));
  await refreshState();
}

// --- Speed test ------------------------------------------------------------------------------
const sp = {
  running: false, tested: false, phase: "", live: 0, down: -1, up: -1, tcp: -1, icmp: -1, jitter: -1,
  exitIp: "", exitCountry: "", code: "", vpn: false,
  megabit: localStorage.getItem("speedUseMegabit") !== "false",
};

function fmtRate(bps) {
  if (!(bps > 0)) return "—";
  return sp.megabit ? `${(bps * 8 / 1e6).toFixed(2)} Mbps` : `${(bps / 1e6).toFixed(2)} MB/s`;
}

function gaugeBps() {
  if (sp.running) return sp.live > 0 ? sp.live : (sp.phase === "upload" ? Math.max(sp.up, 0) : Math.max(sp.down, 0));
  if (sp.tested) return sp.down > 0 ? sp.down : Math.max(sp.up, 0);
  return 0;
}

function speedModeLabel() {
  switch (setting("speed_mode", "http")) {
    case "tcp": return t("speedModeTcp");
    case "icmp": return t("speedModeIcmp");
    default: return t("speedModeHttp");
  }
}

function runningLabel() {
  switch (sp.phase) {
    case "download": return t("download");
    case "upload": return t("upload");
    case "ping": return t("pingLabel");
    default: return t("testing");
  }
}

const spIcons = {
  ecg: '<svg viewBox="0 0 24 24"><path d="M3 12h4l2-5 4 10 2-5h6"/></svg>',
  trend: '<svg viewBox="0 0 24 24"><path d="M4 18V5M4 18h16"/><path d="M7 14l4-4 3 3 5-6"/></svg>',
  timer: '<svg viewBox="0 0 24 24"><circle cx="12" cy="13" r="8"/><path d="M12 13V9M9 2h6"/></svg>',
  gear: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/></svg>',
  antenna: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="1.5"/><path d="M8.5 8.5a5 5 0 0 0 0 7M15.5 8.5a5 5 0 0 1 0 7M5.6 5.6a9 9 0 0 0 0 12.8M18.4 5.6a9 9 0 0 1 0 12.8"/></svg>',
  downCircle: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M12 8v8M8.5 12.5 12 16l3.5-3.5"/></svg>',
  down: '<svg viewBox="0 0 24 24"><path d="M12 5v14M6 13l6 6 6-6"/></svg>',
  up: '<svg viewBox="0 0 24 24"><path d="M12 19V5M6 11l6-6 6 6"/></svg>',
  info: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" fill="currentColor" stroke="none"/><path d="M12 11v5M12 8h.01" stroke="var(--card-elevated)"/></svg>',
  globe: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/></svg>',
  shield: '<svg viewBox="0 0 24 24"><path d="M12 3l8 3v6c0 4.5-3.4 8.3-8 9-4.6-.7-8-4.5-8-9V6z"/><path d="M8.5 12l2.5 2.5 4.5-5"/></svg>',
};

const msValue = (v, jitter = false) => (v > 0 || (jitter && v === 0)) ? [String(v), "ms"] : ["—", ""];

/** Mac `speedStatCell`. */
function statCell(id, icon, title, tint) {
  return `<div class="sp-stat" style="--tint:${tint}"><span class="sp-stat-icon">${icon}</span><span class="sp-stat-title">${esc(title)}</span>
    <span class="sp-stat-value" dir="ltr"><b id="${id}">—</b><small id="${id}U"></small></span></div>`;
}

/** Mac `speedFlowCell`. */
function flowCell(id, icon, title, tint) {
  return `<div class="sp-flow" id="${id}Cell" style="--tint:${tint}"><span class="sp-flow-icon">${icon}</span>
    <div><div class="sp-flow-title">${esc(title)}</div><div class="sp-flow-value" id="${id}" dir="ltr">—</div></div></div>`;
}

/** Mac `SpeedGoButton`. */
const goButton = () => `<button class="sp-go" id="spGo" aria-label="${esc(t("speedGo"))}"><span class="g-glow"></span><span class="g-hair"></span>
  <span class="g-ring"></span><span class="g-inner"></span><span class="g-disc"></span><span class="g-text">${esc(t("speedGo"))}</span></button>`;

export function renderSpeed() {
  const connected = Boolean(app.runtime?.connected);
  const pushed = app.stack.length > 0;
  const trailing = `
    <button class="sp-mode" data-push="speed_settings" title="${esc(t("speedTestSettings"))}">${spIcons.gear}<span>${esc(speedModeLabel())}</span></button>
    <div class="sp-units" role="group" aria-label="${esc(t("speedUnitToggle"))}">
      <button data-unit="mbit" class="${sp.megabit ? "on" : ""}" title="${esc(t("speedUnitMbpsHelp"))}">${spIcons.antenna}<span>${esc(t("unitMbps"))}</span></button>
      <button data-unit="mbyte" class="${sp.megabit ? "" : "on"}" title="${esc(t("speedUnitMBpsHelp"))}">${spIcons.downCircle}<span>${esc(t("unitMBps"))}</span></button>
    </div>`;
  const chartOn = sp.running || (sp.tested && gaugeBps() > 0);
  $page.innerHTML = `
    <div class="speed-page">
      ${(pushed ? subHeader : pageTitle)(t("speed"), trailing)}
      <div class="sp-strip">
        ${statCell("spPing", spIcons.ecg, t("pingLabel"), "var(--cyan)")}
        <span class="sp-div"></span>
        ${statCell("spJitter", spIcons.trend, t("jitter"), "var(--speed-up)")}
        <span class="sp-div"></span>
        ${statCell("spLat", spIcons.timer, t("latency"), "var(--accent)")}
      </div>
      ${sp.tested ? `
        <div class="sp-loc ${sp.vpn ? "good" : "warn"}">
          <div class="sp-loc-state">${sp.vpn ? spIcons.shield : spIcons.info}<span>${esc(sp.vpn ? t("connected") : t("vpnNotProtected"))}</span></div>
          <div class="sp-loc-tiles">
            <div class="sp-info"><div class="k">${spIcons.globe}${esc(t("exitIp"))}</div><div class="v" dir="ltr">${esc(sp.exitIp || "—")}</div></div>
            <div class="sp-info"><div class="k">${spIcons.globe}${esc(t("exitCountry"))}</div><div class="v">${esc(sp.exitCountry ? (sp.code ? `${sp.exitCountry} (${sp.code})` : sp.exitCountry) : "—")}</div></div>
          </div>
        </div>` : (!sp.running && !connected ? `<div class="sp-hint"><span class="sp-hint-icon">${spIcons.info}</span><span>${esc(t("speedOfflineHint"))}</span></div>` : "")}
      <div class="grow-space"></div>
      <div class="sp-gauge">
        <div class="sp-chart">
          <iframe id="spChart" src="assets/speedometer/index.html" title="" tabindex="-1" class="${chartOn ? "" : "off"}"></iframe>
          ${!sp.running && !sp.tested ? goButton() : ""}
          ${sp.tested && !sp.running ? `<button class="sp-chart-hit" id="spAgainHit" aria-label="${esc(t("speedRetry"))}"></button>` : ""}
        </div>
        <button class="sp-caption ${sp.tested && !sp.running ? "link" : ""}" id="spCaption" ${sp.tested && !sp.running ? "" : "tabindex=-1"}></button>
      </div>
      <div class="sp-flows">
        ${flowCell("spDown", spIcons.down, t("download"), "var(--accent)")}
        ${flowCell("spUp", spIcons.up, t("upload"), "var(--speed-up)")}
      </div>
    </div>`;
  bindCommon();
  $page.querySelectorAll("[data-unit]").forEach(b => {
    b.onclick = () => { sp.megabit = b.dataset.unit === "mbit"; localStorage.setItem("speedUseMegabit", String(sp.megabit)); render({ force: true }); };
  });
  for (const id of ["spGo", "spAgainHit", "spCaption"]) {
    const el = document.getElementById(id);
    if (el && (id === "spGo" || (sp.tested && !sp.running))) el.onclick = runSpeedTest;
  }
  const frame = document.getElementById("spChart");
  frame.onload = () => updateSpeedLive();
  updateSpeedLive();
}

/** Live values without rebuilding the page (the chart iframe keeps its state). */
function updateSpeedLive() {
  const set = (id, [v, u]) => {
    const el = document.getElementById(id); if (!el) return;
    el.textContent = v; document.getElementById(`${id}U`).textContent = u;
  };
  if (!document.getElementById("spPing")) return;
  set("spPing", msValue(sp.icmp));
  set("spJitter", sp.running || sp.tested ? msValue(sp.jitter, true) : ["—", ""]);
  set("spLat", msValue(sp.tcp));
  const downLive = sp.running && sp.phase === "download";
  const upLive = sp.running && sp.phase === "upload";
  document.getElementById("spDown").textContent = fmtRate(downLive ? sp.live : sp.down);
  document.getElementById("spUp").textContent = fmtRate(upLive ? sp.live : sp.up);
  document.getElementById("spDownCell").className = `sp-flow ${downLive ? "active" : ""} ${upLive ? "dim" : ""}`;
  document.getElementById("spUpCell").className = `sp-flow ${upLive ? "active" : ""} ${downLive ? "dim" : ""}`;
  const cap = document.getElementById("spCaption");
  cap.textContent = sp.running ? runningLabel() : (sp.tested ? t("speedRetry") : t("runSpeed"));
  cap.style.color = sp.running ? (upLive ? "var(--speed-up)" : "var(--accent)") : (sp.tested ? "var(--cyan)" : "");
  const chartOn = sp.running || (sp.tested && gaugeBps() > 0);
  const frame = document.getElementById("spChart");
  frame.classList.toggle("off", !chartOn);
  try {
    frame.contentWindow?.gaugeSet?.({
      mbps: gaugeBps() * 8 / 1e6, idle: !chartOn, running: sp.running,
      phase: upLive ? "upload" : (sp.running ? "download" : (sp.tested ? "finished" : "download")),
      light: document.documentElement.dataset.theme === "light", unit: sp.megabit ? "Mbps" : "MB/s",
    });
  } catch { /* the chart is still loading */ }
}

function applyProgress(d) {
  sp.phase = d.phase || sp.phase;
  sp.live = Number(d.live_bps) || 0;
  if (d.download_bps > 0 || sp.phase === "upload" || sp.phase === "done") { if (d.download_bps >= 0) sp.down = d.download_bps; }
  if (d.upload_bps > 0 || sp.phase === "done") { if (d.upload_bps >= 0) sp.up = d.upload_bps; }
  if (d.icmp_ms > 0) sp.icmp = d.icmp_ms;
  if (d.tcp_ms > 0) sp.tcp = d.tcp_ms; else if (d.icmp_ms > 0 && sp.tcp <= 0) sp.tcp = d.icmp_ms;
  if (d.jitter_ms >= 0) sp.jitter = d.jitter_ms;
}

function applyFinal(d) {
  sp.tested = true;
  sp.tcp = d.tcp_ms ?? -1; sp.icmp = d.icmp_ms ?? -1; sp.jitter = d.jitter_ms ?? -1;
  sp.down = d.download_bps ?? -1; sp.up = d.upload_bps ?? -1;
  sp.exitIp = d.exit_ip || ""; sp.exitCountry = d.exit_country || ""; sp.code = d.country_code || "";
  sp.vpn = Boolean(d.vpn_active);
  sp.live = 0; sp.phase = "";
}

const onSpeedPage = () => app.stack.at(-1)?.page === "speed" || (!app.stack.length && app.tab === "speedtest");

async function runSpeedTest() {
  if (sp.running) return;
  Object.assign(sp, { running: true, tested: false, live: 0, phase: "starting", down: -1, up: -1, tcp: -1, icmp: -1, jitter: -1, exitIp: "", exitCountry: "", code: "" });
  render({ force: true });
  const start = await rpc("speed_start");
  if (!start.ok) {
    sp.running = false;
    toast(t("speedFailed"), "error");
    return render({ force: true });
  }
  for (;;) {
    await new Promise(r => setTimeout(r, 150));
    const snap = await rpc("speed_progress");
    if (!snap.ok || !snap.data) continue;
    const d = snap.data;
    applyProgress(d);
    if (d.phase === "error") {
      sp.running = false;
      toast(t("speedFailed"), "error");
      break;
    }
    if (d.phase === "done" || !d.running) {
      applyFinal(d);
      sp.running = false;
      toast(sp.vpn ? t("speedDone") : t("vpnNotProtected"), sp.vpn ? "ok" : "warning");
      break;
    }
    if (onSpeedPage()) updateSpeedLive();
  }
  if (onSpeedPage()) render({ force: true });
}
