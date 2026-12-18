// Tools tab (Mac: Tools/ToolsView.swift) and its pages: clean-IP scanner (CleanIPView.swift),
// fragment finder (FragmentFinderView.swift) and speed test (Home/SpeedTestView.swift).
import { rpc, writeClipboard } from "../rpc.js";
import { t } from "../i18n.js";
import {
  app, $page, esc, icons, toast, setting, selectedProfile, profileName, pingColor, mergeState,
  refreshState, render, subHeader, sectionTitle, field, bindCommon,
} from "../core.js";

// --- Tools root ------------------------------------------------------------------------------
export function renderTools() {
  const rt = app.runtime || {};
  const on = Boolean(rt.connected);
  const tiles = [
    ["speed", t("speed"), icons.gauge, "var(--accent)"],
    ["clean_ip", t("cleanIpTitle"), icons.radar, "var(--accent)"],
    ["fragment_finder", t("fragmentFinder"), icons.scissors, "var(--ping-warn)"],
    ["routing", t("routing"), icons.branch, "var(--cyan)"],
    ["dns", t("dns"), icons.server, "var(--speed-up)"],
  ];
  $page.innerHTML = `
    <h1 class="title">${esc(t("more"))}</h1>
    <div class="card hero">
      <div class="hero-icon ${on ? "on" : ""}">${on ? icons.shield : icons.wrench}</div>
      <div class="hero-text">
        <div class="hero-title">${esc(t("more"))}</div>
        <div class="caption">${esc(t("toolsHint"))}</div>
        <div class="hero-state ${on ? "on" : ""}">${esc(t(on ? "connected" : "disconnected"))}</div>
      </div>
    </div>
    ${sectionTitle(t("shortcuts"))}
    <div class="tool-grid">
      ${tiles.map(([page, title, icon, tint]) => `
        <button class="tool-tile" data-push="${page}" style="--tint:${tint}">
          <span class="tool-icon">${icon}</span><span class="tool-title">${esc(title)}</span>
        </button>`).join("")}
    </div>`;
  bindCommon();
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

function statCell(title, value, tint) {
  const has = value > 0 || (value === 0 && title === t("jitter"));
  return `<div class="stat"><div class="k"><span class="dot" style="background:${tint}"></span>${esc(title)}</div>
    <div class="v"><bdi dir="ltr">${has ? `${value}<small>ms</small>` : "—"}</bdi></div></div>`;
}

export function renderSpeed() {
  const bps = gaugeBps();
  const mbps = bps * 8 / 1e6;
  // Log-ish scale like the Mac gauge: 0…1000 Mbps over a 270° arc.
  const frac = Math.min(1, Math.log10(1 + mbps) / 3);
  const arc = 2 * Math.PI * 84 * 0.75;
  const shown = sp.megabit ? mbps : bps / 1e6;
  const tint = sp.running && sp.phase === "upload" ? "var(--speed-up)" : "var(--accent)";
  const idle = !sp.running && !sp.tested;
  $page.innerHTML = `
    ${subHeader(t("speed"), `
      <span class="chip">${esc(speedModeLabel())}</span>
      <div class="seg" role="group" aria-label="${esc(t("speedUnitToggle"))}">
        <button data-unit="mbit" class="${sp.megabit ? "on" : ""}">${esc(t("unitMbps"))}</button>
        <button data-unit="mbyte" class="${sp.megabit ? "" : "on"}">${esc(t("unitMBps"))}</button>
      </div>`)}
    <div class="stat-strip">
      ${statCell(t("pingLabel"), sp.icmp, "var(--cyan)")}
      ${statCell(t("jitter"), sp.running || sp.tested ? sp.jitter : -1, "var(--speed-up)")}
      ${statCell(t("latency"), sp.tcp, "var(--accent)")}
    </div>
    ${sp.tested ? `
      <div class="card pad loc">
        <div class="loc-state ${sp.vpn ? "good" : "warn"}">${sp.vpn ? icons.shield : icons.info}<span>${esc(sp.vpn ? t("connected") : t("vpnNotProtected"))}</span></div>
        <div class="loc-tiles">
          <div class="loc-tile"><div class="k">${esc(t("exitIp"))}</div><div class="v" dir="ltr">${esc(sp.exitIp || "—")}</div></div>
          <div class="loc-tile"><div class="k">${esc(t("exitCountry"))}</div><div class="v">${esc(sp.exitCountry ? (sp.code ? `${sp.exitCountry} (${sp.code})` : sp.exitCountry) : "—")}</div></div>
        </div>
      </div>` : (!sp.running ? `<div class="card pad hint-card"><span class="row-icon">${icons.info}</span><span class="caption">${esc(t("speedOfflineHint"))}</span></div>` : "")}
    <div class="gauge ${idle ? "idle" : ""}">
      <svg viewBox="0 0 200 200" aria-hidden="true">
        <circle cx="100" cy="100" r="84" class="track" stroke-dasharray="${arc} 999" transform="rotate(135 100 100)"/>
        ${frac > 0 ? `<circle cx="100" cy="100" r="84" class="fill" style="stroke:${tint}" stroke-dasharray="${arc * frac} 999" transform="rotate(135 100 100)"/>` : ""}
      </svg>
      ${idle
        ? `<button class="go" id="spGo">GO</button>`
        : `<div class="gauge-read"><div class="num">${shown.toFixed(shown >= 100 ? 0 : 1)}</div><div class="unit">${esc(sp.megabit ? "Mbps" : "MB/s")}</div></div>`}
      <div class="gauge-cap">${esc(sp.running ? runningLabel() : (sp.tested ? "" : t("runSpeed")))}</div>
    </div>
    ${sp.tested && !sp.running ? `<button class="btn wide" id="spAgain">${icons.refresh}<span>${esc(t("speedRetry"))}</span></button>` : ""}
    <div class="speeds">
      <div class="speed down"><div class="k"><span class="dot"></span>${esc(t("download"))}</div><div class="v">${esc(fmtRate(sp.running && sp.phase === "download" ? sp.live : sp.down))}</div></div>
      <div class="speed up"><div class="k"><span class="dot"></span>${esc(t("upload"))}</div><div class="v">${esc(fmtRate(sp.running && sp.phase === "upload" ? sp.live : sp.up))}</div></div>
    </div>`;
  bindCommon();
  $page.querySelectorAll("[data-unit]").forEach(b => {
    b.onclick = () => { sp.megabit = b.dataset.unit === "mbit"; localStorage.setItem("speedUseMegabit", String(sp.megabit)); render({ force: true }); };
  });
  const go = document.getElementById("spGo") || document.getElementById("spAgain");
  if (go) go.onclick = runSpeedTest;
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

const onSpeedPage = () => app.stack.at(-1)?.page === "speed";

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
    if (onSpeedPage()) render({ force: true });
  }
  if (onSpeedPage()) render({ force: true });
}
