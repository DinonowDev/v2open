// V2Open desktop UI: Home, Configs, Tools and Settings over the core RPCs (docs/rpc.md).
import { rpc, inTauri, native, platform, readClipboard, onCoreChanged, listen } from "./rpc.js";
import { t, setLanguage, language, LANGUAGES } from "./i18n.js";
import {
  app, $page, esc, rate, clock, pingMark, toast, setting, settings, profiles, selectedProfile, profileName,
  mergeState, registerHooks, mutate, setSetting, push, icons, sectionTitle, toggleRow, switchRow, selectRow,
  selectEl, softSelectRow, pageTitle, navRow, bindCommon, confirmSheet, askText, sheet, chooseSheet, field,
} from "./core.js";
import { renderTools, renderCleanIp, renderFragmentFinder, renderSpeed } from "./pages/tools.js";
import { renderRouting, renderRouteEditor } from "./pages/routing.js";
import { renderDns, renderDnsItems, renderDnsItem, resetDnsForm } from "./pages/dns.js";
import { renderLogs, renderDiagnostics, renderBackup } from "./pages/maintenance.js";
import { SORT_MODES, sortLabel, sortProfiles, usageCard, toastUndo, copyText, showQr, saveVia, lockShare, shareGroup, openEditor, renderEditor, resetEditor } from "./pages/configs-extra.js";
import { renderAdvanced, renderNetwork, renderSpeedSettings, renderGeo, renderXrayAdvanced, renderXrayBalancer, resetAdvancedDrafts, advancedIcons } from "./pages/advanced.js";
import { renderWarp, renderClashStatus, renderOnDemand, renderOnDemandRule, resetConnectionDrafts, connectionIcons } from "./pages/connection.js";

// --- theme -----------------------------------------------------------------------------------
const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");
function applyTheme() {
  const pref = setting("theme", "dark");
  const light = pref === "light" || (pref === "system" && !darkQuery.matches);
  document.documentElement.dataset.theme = light ? "light" : "dark";
  // Appearance (Mac: glassy cards, connect button size, app icon).
  document.documentElement.dataset.glassy = setting("glassy", false) ? "1" : "0";
  document.documentElement.dataset.size = setting("connect_button_size", "medium");
  const icon = setting("app_icon", "default");
  if (icon !== appliedIcon) {
    appliedIcon = icon;
    native("set_app_icon", { name: icon }).catch(() => {});
  }
}
let appliedIcon = "";
darkQuery.addEventListener("change", applyTheme);

// --- data ------------------------------------------------------------------------------------
async function refreshState() {
  const reply = await rpc("state");
  if (reply.ok) {
    app.state = reply.data;
    app.runtime = reply.data.runtime || {};
    await setLanguage(setting("language", "en"));
    applyTheme();
    syncTray();
  } else if (!app.state) {
    toast(reply.error, "error");
  }
  render();
}

async function refreshRuntime() {
  const reply = await rpc("runtime");
  if (reply.ok) applyRuntime(reply.data);
}

function applyRuntime(runtime) {
  const before = app.runtime || {};
  app.runtime = runtime || {};
  syncTray();
  if (before.connected !== app.runtime.connected || before.phase !== app.runtime.phase) {
    if (app.stack.at(-1)?.page === "more") render();
  }
  if (!app.stack.length && app.tab === "home") renderHomeLive();
  syncFab();
  if (!app.stack.length && app.tab === "configs") syncSelCard();
}

// --- tray (labels in the current language, status line) --------------------------------------
let trayKey = "";
function syncTray() {
  const rt = app.runtime || {};
  let status = t("menuDisconnected");
  if (rt.connected) status = rt.profile_name ? t("menuConnectedTo", { name: rt.profile_name }) : t("connected");
  else if (rt.phase === "reconnecting") status = t("menuReconnecting");
  else if (rt.phase === "connecting" || app.busy) status = t("connecting");
  // `notices`: notification templates for the shell (desktop/src-tauri/src/notify.rs).
  const notices = Object.fromEntries(["notifyDisconnectedTitle", "notifyDisconnectedBody", "notifyErrorTitle", "notifyErrorBody", "notifyExpireTitle",
    "notifyExpireBody", "notifyExpiredTitle", "notifyExpiredBody", "notifyQuotaTitle", "notifyQuotaBody", "remoteGroup"].map(k => [k, t(k)]));
  const labels = { show: t("openApp"), connect: t("connect"), disconnect: t("disconnect"), quit: t("quitApp"), status, connected: Boolean(rt.connected), notices };
  const key = JSON.stringify(labels) + language();
  if (key === trayKey) return;
  trayKey = key;
  native("set_tray_labels", { labels }).catch(() => {});
}

// --- update banner (Mac: AppUpdater) ---------------------------------------------------------
const upd = { downloading: false, percent: 0, snoozed: false, checking: false };
const skippedKey = "v2open.update.dismissed";

function updateBanner() {
  const u = app.update;
  if (!u || !u.newer || upd.snoozed || localStorage.getItem(skippedKey) === u.latest) return "";
  const busy = upd.downloading;
  return `<div class="update-banner">
    <div class="ub-text"><div class="ub-title">${esc(t("updateAvailable"))}</div>
      <div class="caption">${esc(busy ? t("downloadingUpdate", { percent: `${upd.percent}%` }) : t("updateReady", { version: u.latest }))}</div></div>
    <div class="ub-actions">
      ${u.asset_url ? `<button class="btn small primary" data-upd="install" ${busy ? "disabled" : ""}>${icons.download}<span>${esc(t("downloadAndInstall"))}</span></button>` : ""}
      <button class="btn small quiet" data-upd="page">${esc(t("viewRelease"))}</button>
      <button class="btn small quiet" data-upd="skip" ${busy ? "disabled" : ""}>${esc(t("skipThisVersion"))}</button>
      <button class="icon-btn" data-upd="later" aria-label="${esc(t("remindLater"))}" title="${esc(t("remindLater"))}">${icons.x}</button>
    </div>
  </div>`;
}

function bindUpdateBanner() {
  $page.querySelectorAll("[data-upd]").forEach(b => {
    b.onclick = async () => {
      const u = app.update;
      if (b.dataset.upd === "later") { upd.snoozed = true; return render({ force: true }); }
      if (b.dataset.upd === "page") return native("open_release_page", { url: u.page }).catch(() => {});
      if (b.dataset.upd === "skip") { localStorage.setItem(skippedKey, u.latest); return render({ force: true }); }
      upd.downloading = true;
      upd.percent = 0;
      render({ force: true });
      try {
        const r = await native("download_update", { url: u.asset_url, name: u.asset_name, sha256: u.sha256 || null });
        if (r?.action === "revealed") toast(r.path);
      } catch (err) {
        toast(err.message === "the download did not match the published checksum" ? t("updateChecksum") : `${t("updateFailed")}: ${err.message}`, "error");
      }
      upd.downloading = false;
      render({ force: true });
    };
  });
}

async function checkUpdate(interactive) {
  if (upd.checking) return;
  upd.checking = true;
  if (interactive) toast(t("checkingUpdates"));
  try {
    const u = await native("check_update");
    app.update = u;
    if (interactive) {
      if (!u.newer) toast(t("upToDate"));
      else {
        upd.snoozed = false;
        if (localStorage.getItem(skippedKey) === u.latest) localStorage.removeItem(skippedKey);
        if (!u.asset_url) toast(t("updateNoBuild"), "warning");
      }
    }
  } catch (err) {
    if (interactive) toast(`${t("updateFailed")}: ${err.message}`, "error");
  }
  upd.checking = false;
  render();
}
listen("update-progress", p => {
  upd.percent = p?.percent ?? 0;
  const cap = document.querySelector(".update-banner .caption");
  if (cap) cap.textContent = t("downloadingUpdate", { percent: `${upd.percent}%` });
});

// --- Home ------------------------------------------------------------------------------------
// --- Home (Mac Home/HomeView.swift) ------------------------------------------------------------
/** Mac `PowerConnectButton`: radial-gradient disc, three halo rings, label under it. */
export function powerButtonHtml(id, { label = true } = {}) {
  return `<button id="${id}" class="power-wrap" aria-label="${esc(t("connect"))}">
    <span class="power-disc"><span class="ring r1"></span><span class="ring r2"></span><span class="ring r3"></span>
      <span class="power">${icons.power}</span></span>
    ${label ? `<span class="power-label"></span>` : ""}
  </button>`;
}

/** Mac `ConnectSlider` (Settings → Classic slider). */
function sliderHtml() {
  return `<div class="connect-slider" id="slider"><span class="slider-text"></span><span class="slider-knob" id="sliderKnob">${icons.power}</span></div>`;
}

function statTile(id, icon, title, accent, detail) {
  return `<div class="hs-tile" style="--accent-c:${accent}">
    <span class="hs-bar"></span>
    <div class="hs-value"><span class="hs-num" id="${id}Num">—</span><span class="hs-unit" id="${id}Unit"></span></div>
    <div class="hs-detail" id="${id}Detail">${detail ? "" : ""}</div>
    <div class="hs-title">${icon}<span>${esc(title)}</span></div>
  </div>`;
}

function renderHome() {
  const profile = selectedProfile();
  const slider = Boolean(setting("legacy_slider", false));
  $page.innerHTML = `
    <div class="home-page">
      <header class="page-header">
        <h1 class="title">${esc(t("app"))}</h1>
        <div class="subtitle" dir="auto">${esc(profile ? profileName(profile) : t("none"))}</div>
        <div class="caption" id="ssidCap"></div>
      </header>
      ${updateBanner()}
      <div class="home-error" id="homeError"></div>
      <div class="home-notice" id="homeNotice" hidden></div>
      <div class="home-spacer"></div>
      <div class="home-power">
        <div class="conn-timer" id="timer" hidden>00:00:00</div>
        ${slider ? sliderHtml() : powerButtonHtml("power")}
      </div>
      <div class="home-spacer"></div>
      <div class="smart-row">
        <span class="smart-title">${esc(t("smartConnect"))}</span>
        <span class="info-tip" title="${esc(t("smartConnectHint"))}">${icons.info}</span>
        <span class="grow"></span>
        <input type="checkbox" class="switch" data-setting="smart_connect" ${setting("smart_connect", false) ? "checked" : ""}>
      </div>
      ${profile ? selectedCardHtml(profile) : ""}
      <div class="home-stats">
        ${statTile("hsMem", icons.chip, t("memory"), "var(--cyan)", false)}
        <span class="hs-div"></span>
        ${statTile("hsUp", icons.up, t("upload"), "var(--speed-up)", true)}
        <span class="hs-div"></span>
        ${statTile("hsDown", icons.down, t("download"), "var(--accent)", true)}
      </div>
    </div>`;
  bindCommon();
  const power = document.getElementById("power");
  if (power) power.onclick = toggleConnect;
  if (slider) bindSlider();
  const card = document.getElementById("selCard");
  if (card) card.onclick = () => switchTab("configs");
  bindUpdateBanner();
  renderHomeLive();
}

/** Mac `SelectedConfigCard`. */
function selectedCardHtml(p, power = false) {
  const port = Number(p.port) || 0;
  const mark = pingMark(p.ping);
  return `<button class="sel-card" id="selCard">
    <div class="sel-left">
      <div class="sel-name"><span dir="auto">${esc(profileName(p))}</span><span class="live-dot" id="selDot" hidden></span></div>
      ${p.protocol ? `<div class="sel-meta">${esc(String(p.protocol).toUpperCase())}</div>` : ""}
      ${p.address ? `<div class="sel-meta" dir="ltr">${esc(port ? `${p.address}:${port}` : p.address)}</div>` : ""}
    </div>
    <div class="sel-right" dir="ltr">
      <span style="color:${mark.color}">${icons.ping}<b>${esc(mark.text)}</b></span>
      <span class="down">${icons.down}<b id="selDown">—</b></span>
      <span class="up">${icons.up}<b id="selUp">—</b></span>
    </div>
    ${power ? `<span class="power dock-power" id="dockPower" role="button" aria-label="${esc(t("connect"))}">${icons.power}</span>` : ""}
  </button>`;
}

function bindSlider() {
  const track = document.getElementById("slider");
  const knob = document.getElementById("sliderKnob");
  let start = null, dx = 0;
  const travel = () => Math.max(track.clientWidth - 52, 1);
  const rtl = document.documentElement.dir === "rtl";
  knob.onpointerdown = e => { if (track.classList.contains("busy")) return; start = e.clientX; knob.setPointerCapture(e.pointerId); knob.style.transition = "none"; };
  knob.onpointermove = e => {
    if (start == null) return;
    dx = Math.min(Math.max(0, (e.clientX - start) * (rtl ? -1 : 1)), travel());
    knob.style.transform = `translateX(${rtl ? -dx : dx}px)`;
  };
  knob.onpointerup = () => {
    if (start == null) return;
    const fire = dx > travel() * 0.72;
    start = null; dx = 0;
    knob.style.transition = ""; knob.style.transform = "";
    if (fire) toggleConnect();
  };
}

/** Mac `HomeStatTile` splits "12.3 MB/s" into the number and a small unit. */
function splitMetric(value) {
  const i = value.lastIndexOf(" ");
  return i < 0 ? [value, ""] : [value.slice(0, i), value.slice(i + 1)];
}

/** Mac `formatBps`. */
function macBps(bps) {
  const v = Number(bps) || 0;
  if (v <= 0) return "—";
  if (v >= 1e6) return `${(v / 1e6).toFixed(1)} MB/s`;
  if (v >= 1e3) return `${(v / 1e3).toFixed(0)} KB/s`;
  return `${v} B/s`;
}

/** Mac `formatBytes` / `ByteCountFormatter` (binary). */
function macBytes(bytes) {
  const v = Number(bytes) || 0;
  if (v <= 0) return "0 B";
  const units = ["bytes", "KB", "MB", "GB", "TB"];
  let n = v, u = 0;
  while (n >= 1024 && u < units.length - 1) { n /= 1024; u++; }
  return u === 0 ? `${v} bytes` : `${n >= 100 ? n.toFixed(0) : n.toFixed(1).replace(/\.0$/, "")} ${units[u]}`;
}

/** The SOCKS / HTTP ports this connection moved because another program holds them (Mac `MovedPorts`). */
function movedPortsText(rt) {
  return (rt.moved_ports || [])
    .filter(m => m.key !== "clash_port")
    .map(m => t("portMoved", { from: m.from, to: m.to, app: m.program || t("portMovedOtherApp") }))
    .join("\n");
}

function renderHomeLive() {
  const rt = app.runtime || {};
  const on = Boolean(rt.connected);
  const phase = rt.phase || "idle";
  const connecting = app.busy || phase === "connecting";
  document.querySelectorAll(".power-wrap").forEach(btn => {
    btn.classList.toggle("on", on);
    btn.classList.toggle("busy", connecting);
    btn.setAttribute("aria-label", t(on ? "disconnect" : "connect"));
    const label = btn.querySelector(".power-label");
    if (label) label.textContent = connecting ? t("connecting") : t(on ? "disconnect" : "connect");
  });
  const slider = document.getElementById("slider");
  if (slider) {
    slider.classList.toggle("on", on);
    slider.classList.toggle("busy", connecting);
    slider.querySelector(".slider-text").textContent = connecting ? t("connecting") : t(on ? "slideOff" : "slideOn");
  }
  if (!document.querySelector(".home-page")) return;
  const err = document.getElementById("homeError");
  err.textContent = rt.error || "";
  err.hidden = !rt.error;
  const notice = document.getElementById("homeNotice");
  notice.textContent = movedPortsText(rt);
  notice.hidden = !notice.textContent;
  const cap = document.getElementById("ssidCap");
  cap.textContent = rt.ssid ? `${t("ssid")}: ${rt.ssid}` : "";
  cap.hidden = !rt.ssid;
  const timer = document.getElementById("timer");
  timer.hidden = !on;
  const since = Number(rt.connected_at) || 0;
  timer.textContent = clock(since ? Date.now() / 1000 - since : 0);
  const mem = Number(rt.memory) || 0;
  const tiles = [
    ["hsMem", mem > 0 ? macBytes(mem) : t("zero"), null],
    ["hsUp", macBps(on ? rt.upload_speed : 0), macBytes(rt.upload_total)],
    ["hsDown", macBps(on ? rt.download_speed : 0), macBytes(rt.download_total)],
  ];
  for (const [id, value, detail] of tiles) {
    const [num, unit] = splitMetric(value);
    document.getElementById(`${id}Num`).textContent = num;
    document.getElementById(`${id}Unit`).textContent = unit;
    if (detail != null) document.getElementById(`${id}Detail`).textContent = detail;
  }
  syncSelCard();
  syncFab();
}

/** Live dot, speeds and the dock's power state on the selected-config card. */
function syncSelCard() {
  const rt = app.runtime || {};
  const on = Boolean(rt.connected);
  const dot = document.getElementById("selDot");
  if (!dot) return;
  dot.hidden = !on;
  document.getElementById("selDown").textContent = macBps(on ? rt.download_speed : 0);
  document.getElementById("selUp").textContent = macBps(on ? rt.upload_speed : 0);
  const power = document.getElementById("dockPower");
  if (power) {
    power.classList.toggle("on", on);
    power.classList.toggle("busy", app.busy || rt.phase === "connecting");
    power.setAttribute("aria-label", t(on ? "disconnect" : "connect"));
  }
}

/**
 * Mac controls on every page, including the older pushed pages: a row with a label and a bare
 * `<select>` becomes `SettingsSelectRow` (label above a full-width SoftSelect with a chevron), and a
 * number field gets the `V2Field` "#" icon.
 */
function macifyPage() {
  for (const select of $page.querySelectorAll(".row > select")) {
    const row = select.parentElement;
    if (!row.querySelector(":scope > .label, :scope > .label-wrap")) continue;
    row.classList.add("select-row");
    const wrap = document.createElement("div");
    wrap.className = "soft-select";
    select.replaceWith(wrap);
    wrap.append(select);
    wrap.insertAdjacentHTML("beforeend", `<span class="ss-chev">${icons.chevronDown}</span>`);
  }
  for (const input of $page.querySelectorAll('.field > input[type="number"]')) {
    const wrap = document.createElement("span");
    wrap.className = "field-in has-icon";
    input.replaceWith(wrap);
    wrap.append(input);
    wrap.insertAdjacentHTML("afterbegin", `<span class="fi-icon">${icons.hash}</span>`);
  }
}

/** Mac `PageHeader` / `BackTitle`: `.minimumScaleFactor(0.6)` shrinks a title that does not fit instead of cutting it. */
function fitTitles() {
  for (const h of $page.querySelectorAll(".row-head h1.title, .sub-head h1.title")) {
    h.style.fontSize = "";
    let size = 28;
    while (h.scrollWidth > h.clientWidth + 1 && size > 17) {
      size -= 1;
      h.style.fontSize = `${size}px`;
    }
  }
}

/** Settings → Fixed connect button: a power button at the tab bar's end (Mac `RootFixedPowerButton`). */
function syncFab() {
  const fab = document.getElementById("fabPower");
  const show = Boolean(setting("fab_fixed", false)) && !(app.tab === "home" && !app.stack.length) && !setting("fab_home_only", false);
  fab.hidden = !show;
  document.getElementById("tabs").classList.toggle("with-fab", show);
  if (!show) return;
  const rt = app.runtime || {};
  fab.classList.toggle("on", Boolean(rt.connected));
  fab.classList.toggle("busy", app.busy || rt.phase === "connecting");
  fab.innerHTML = icons.power;
  fab.setAttribute("aria-label", t(rt.connected ? "disconnect" : "connect"));
}
document.getElementById("fabPower").onclick = () => toggleConnect();

/** Like the Mac's `connectTunnel`: Smart Connect, or the best config first when asked. */
async function connectSelected() {
  let id = setting("selected_id", "");
  const smart = Boolean(setting("smart_connect", false));
  if (!smart && setting("auto_connect_best", false)) {
    const best = await rpc("pick_best");
    if (best.ok && best.data?.id) id = best.data.id;
  }
  if (!id && smart) id = profiles()[0]?.id || "";
  if (!id) return { ok: false, error: t("none") };
  return rpc("connect", { id, smart });
}

async function toggleConnect() {
  if (app.busy) return;
  app.busy = true;
  renderHomeLive();
  syncTray();
  const connected = Boolean(app.runtime?.connected) || app.runtime?.phase === "reconnecting";
  const reply = connected ? await rpc("disconnect") : await connectSelected();
  app.busy = false;
  if (!reply.ok) toast(reply.error, "error");
  await refreshState();
}

// --- Configs (Mac: Configs/ConfigsView*.swift) -------------------------------------------------
const cfg = { query: "", searchOpen: false, collapsed: new Set() };

/** Mac `filteredGroups`: sorted profiles, then the search over name, address and protocol. */
function filteredGroups() {
  const q = cfg.query.trim().toLowerCase();
  const mode = setting("sort_by", "default");
  return (app.state?.groups || []).flatMap(group => {
    let list = sortProfiles(group.profiles || [], mode);
    if (q) {
      list = list.filter(p => `${p.remark || ""} ${p.address || ""} ${p.protocol || ""}`.toLowerCase().includes(q));
      if (!list.length && !String(group.name || t("local")).toLowerCase().includes(q)) return [];
    }
    return [{ ...group, profiles: list }];
  });
}

const isRemote = g => g.kind === "remote" || Boolean(String(g.url || "").trim());

function groupSubtitle(g) {
  if (!String(g.url || "").trim()) return t("custom");
  const parts = [t("remoteGroup")];
  const expire = Number(g.expire) || 0;
  if (expire > 0 && !(g.usage && g.usage.has_info)) {
    const left = expire - Date.now() / 1000;
    parts.push(left <= 0 ? t("expired") : `${Math.floor(left / 86400)} ${t("daysLeft")}`);
  }
  if (Number(g.updated_at)) parts.push(new Date(Number(g.updated_at) * 1000).toLocaleString());
  return parts.join(" · ");
}

const cfgIcons = {
  ping: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="1.6"/><path d="M8.6 8.6a4.8 4.8 0 0 0 0 6.8M15.4 8.6a4.8 4.8 0 0 1 0 6.8M5.8 5.8a8.8 8.8 0 0 0 0 12.4M18.2 5.8a8.8 8.8 0 0 1 0 12.4"/></svg>',
  sync: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M20 11a8 8 0 0 0-14.5-4.5L4 8"/><path d="M4 4v4h4M4 13a8 8 0 0 0 14.5 4.5L20 16"/><path d="M20 20v-4h-4"/></svg>',
  docs: '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="8" y="8" width="12" height="13" rx="2"/><path d="M16 8V5a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h2"/></svg>',
  pinFill: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 3h6l-1 7 4 4H6l4-4z" fill="currentColor"/><path d="M12 14v7"/></svg>',
  pin: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 4h6l-1 6 4 4H6l4-4z"/><path d="M12 14v7"/></svg>',
  pencil: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 20h4L19 9l-4-4L4 16z"/><path d="M13.5 6.5l4 4"/></svg>',
  share: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 15V3M7 8l5-5 5 5"/><path d="M5 12v7a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-7"/></svg>',
  search: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/></svg>',
  sort: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 4v16M3 16l4 4 4-4M17 20V4M13 8l4-4 4 4"/></svg>',
  link: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/></svg>',
  person: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/></svg>',
  help: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="4"/><path d="M5.6 5.6l3.6 3.6M14.8 14.8l3.6 3.6M18.4 5.6l-3.6 3.6M9.2 14.8l-3.6 3.6"/></svg>',
};

/** Mac `protocolBadge`. */
const protocolBadge = proto => ({ openvpn: "OVPN", ovpn: "OVPN", wireguard: "WG" }[String(proto).toLowerCase()] || String(proto).toUpperCase().slice(0, 4));

/** Mac `familyLabel`. */
const familyLabel = f => ({ v2ray: "V2Ray", openvpn: "OpenVPN", wireguard: "WireGuard", npv: "NPV", ssh: "SSH", dnstt: "DNSTT" }[String(f).toLowerCase()] || String(f).toUpperCase());

/** Mac `createdLabel`: "Created · 12/20/26, 3:40 PM". */
function createdLabel(p) {
  const raw = Number(p.created_at) || 0;
  if (!raw) return "";
  const d = new Date(raw * 1000);
  return `${t("createdAt")} · ${d.toLocaleDateString(undefined, { year: "2-digit", month: "numeric", day: "numeric" })}, ${d.toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" })}`;
}

/** Mac `profileRow`. */
function profileRowHtml(p, groupId, selected, last) {
  const mark = pingMark(p.ping);
  const port = Number(p.port) || 0;
  const on = p.id === selected;
  const created = createdLabel(p);
  const down = Number(p.download_bps) || 0, up = Number(p.upload_bps) || 0;
  const pinging = cfg.pingingIds?.has(p.id);
  return `<div class="cfg-row-wrap">
    <div class="profile cfg-row ${on ? "active" : ""}" data-id="${esc(p.id)}" data-group-id="${esc(groupId)}">
      <span class="cfg-bar"></span>
      <span class="cfg-proto">${esc(protocolBadge(p.protocol || "") || "?")}</span>
      <div class="info">
        <div class="pname" dir="auto">${esc(p.remark || "")}</div>
        <div class="meta" dir="ltr">${esc(`${p.address || ""}:${port}`)}</div>
        ${created ? `<div class="meta2">${esc(created)}</div>` : ""}
        ${Number.isFinite(p.reliability) ? `<div class="meta2">${esc(`${t("reliability")} ${p.reliability}%`)}</div>` : ""}
        ${down || up ? `<div class="meta2" dir="ltr">${esc(`↓ ${macBps(down)}  ↑ ${macBps(up)}`)}</div>` : ""}
      </div>
      ${pinging ? `<span class="spinner"></span>` : `<div class="ping" style="color:${mark.color}">${esc(mark.text)}</div>`}
      <div class="cfg-row-btns">
        <button class="row-btn ${pinging ? "on" : ""}" data-act="ping-one" title="${esc(t("pingLabel"))}" aria-label="${esc(t("pingLabel"))}" ${pinging ? "disabled" : ""}>${cfgIcons.ping}</button>
        <button class="row-btn" data-act="menu" title="${esc(t("more"))}" aria-label="${esc(t("more"))}">${icons.more}</button>
      </div>
    </div>
    ${last ? "" : `<div class="cfg-row-div"></div>`}
  </div>`;
}

/** Mac `groupCard` (ConfigsView+List.swift). */
function groupCardHtml(group, selected) {
  const list = group.profiles || [];
  const name = group.name || t("local");
  const open = !cfg.collapsed.has(group.id);
  const families = (group.families || (group.family ? [group.family] : [])).map(f => `<span class="cfg-family">${esc(familyLabel(f))}</span>`).join("");
  const btn = (act, icon, label) => `<button class="row-btn" data-act="${act}" title="${esc(label)}" aria-label="${esc(label)}">${icon}</button>`;
  return `<div class="cfg-group" data-group="${esc(group.id)}">
    <button class="cfg-head" data-act="toggle">
      <span class="cfg-chev ${open ? "open" : ""}">${icons.chevron}</span>
      <span class="cfg-title"><span class="cfg-name-line"><span class="cfg-name" dir="auto">${esc(name)}</span>
        ${group.pinned ? `<span class="cfg-pin">${cfgIcons.pinFill}</span>` : ""}<span class="cfg-count">${list.length}</span>${families}</span>
        <span class="cfg-sub">${esc(groupSubtitle(group))}</span></span>
    </button>
    ${usageCard(group)}
    <div class="cfg-actions">
      ${btn("ping-group", cfgIcons.ping, t("pingAll"))}
      ${btn("update-group", cfgIcons.sync, t("update"))}
      ${group.web_page ? btn("web", cfgIcons.person, t("openWebPage")) : ""}
      ${group.support_url ? btn("support", cfgIcons.help, t("openSupport")) : ""}
      ${btn("rename", cfgIcons.pencil, t("renameGroup"))}
      ${btn("pin", cfgIcons.pin, group.pinned ? t("unpinGroup") : t("pinGroup"))}
      ${btn("copy-links", cfgIcons.docs, t("copyAllLinks"))}
      ${btn("share", cfgIcons.share, t("shareGroup"))}
      ${btn("delete-group", icons.trash, isRemote(group) ? t("deleteSubscription") : t("deleteGroup"))}
    </div>
    ${open ? `<div class="cfg-rows">${list.length ? list.map((p, i) => profileRowHtml(p, group.id, selected, i === list.length - 1)).join("") : `<div class="cfg-empty-row">${esc(t("empty"))}</div>`}</div>` : ""}
  </div>`;
}

/** Mac `ConfigConnectDock`: the selected config with live speed and a power button. */
function connectDockHtml() {
  const p = selectedProfile();
  if (!p || setting("fab_home_only", false)) return "";
  return `<div class="cfg-dock">${selectedCardHtml(p, true)}</div>`;
}

function renderConfigs() {
  const groups = filteredGroups();
  const selected = setting("selected_id", "");
  const mode = setting("sort_by", "default");
  $page.innerHTML = `
    <div class="cfg-top">
      <div class="cfg-titlebar">
        <h1 class="title">${esc(t("configs"))}</h1>
        <button class="icon-btn round ${cfg.searchOpen ? "on" : ""}" id="cfgSearchBtn" aria-label="${esc(t("search"))}">${cfg.searchOpen ? icons.x : cfgIcons.search}</button>
      </div>
      ${cfg.searchOpen ? `<label class="mt-search cfg-search"><span>${cfgIcons.search}</span><input id="cfgQuery" type="search" value="${esc(cfg.query)}" placeholder="${esc(t("search"))}" spellcheck="false" autocomplete="off"></label>` : ""}
      <div class="cfg-bar-row">
        <button class="cfg-add" id="cfgAdd" title="${esc(t("add"))}" aria-label="${esc(t("add"))}">${icons.plus}</button>
        <button class="cfg-tool" id="cfgQr" title="${esc(t("qr"))}" aria-label="${esc(t("qr"))}">${icons.qr}</button>
        <span class="cfg-sep"></span>
        <button class="cfg-sort" id="cfgSort">${cfgIcons.sort}<span>${esc(`${t("sort")} · ${sortLabel(mode)}`)}</span></button>
        <span class="cfg-sep"></span>
        <button class="cfg-tool" id="cfgPing" title="${esc(t("pingAll"))}" aria-label="${esc(t("pingAll"))}" ${app.pinging ? "disabled" : ""}>${app.pinging ? `<span class="spinner"></span>` : icons.radar}</button>
        <button class="cfg-tool" id="cfgUpdate" title="${esc(t("updateAll"))}" aria-label="${esc(t("updateAll"))}">${icons.refresh}</button>
      </div>
    </div>
    <div class="cfg-list">
      ${groups.length ? groups.map(g => groupCardHtml(g, selected)).join("") : `<div class="empty">${icons.folder}<div>${esc(t("empty"))}</div><span class="caption">${esc(t("addHint"))}</span></div>`}
      <p class="caption drop-hint">${esc(t("dropFilesHint"))}</p>
    </div>
    ${connectDockHtml()}`;
  bindConfigs(groups);
  syncSelCard();
}

function bindConfigs(groups) {
  const byId = id => (app.state?.groups || []).find(g => g.id === id);
  document.getElementById("cfgSearchBtn").onclick = () => {
    cfg.searchOpen = !cfg.searchOpen;
    if (!cfg.searchOpen) cfg.query = "";
    render({ force: true });
    document.getElementById("cfgQuery")?.focus();
  };
  const q = document.getElementById("cfgQuery");
  if (q) q.oninput = () => {
    cfg.query = q.value;
    const pos = q.selectionStart;
    render({ force: true });
    const again = document.getElementById("cfgQuery");
    again.focus();
    again.setSelectionRange(pos, pos);
  };
  document.getElementById("cfgAdd").onclick = openAddSheet;
  document.getElementById("cfgQr").onclick = () => pickAndImport("image");
  document.getElementById("cfgSort").onclick = () => {
    const mode = setting("sort_by", "default");
    setSetting("sort_by", SORT_MODES[(SORT_MODES.indexOf(mode) + 1) % SORT_MODES.length]);
  };
  document.getElementById("cfgPing").onclick = () => runPing({});
  document.getElementById("cfgUpdate").onclick = () => updateGroup("");
  const dock = document.getElementById("dockPower");
  if (dock) dock.onclick = e => { e.stopPropagation(); toggleConnect(); };
  $page.querySelectorAll(".cfg-row").forEach(row => {
    row.onclick = e => { if (!e.target.closest("[data-act]")) selectProfile(row.dataset.id); };
    row.oncontextmenu = e => { e.preventDefault(); profileMenu(row.dataset.id, row.dataset.groupId); };
  });
  // Mac `.contextMenu` on a group: the actions without a button of their own.
  $page.querySelectorAll(".cfg-head").forEach(head => {
    head.oncontextmenu = async e => {
      e.preventDefault();
      const group = byId(head.closest("[data-group]").dataset.group);
      const options = [[group.pinned ? "unpin" : "pin", group.pinned ? t("unpinGroup") : t("pinGroup")], ["rename", t("renameGroup")], ["copy", t("copyAllLinks")],
        ["export", t("exportGroup")], ["update", t("update")], ["url", t("setGroupUrl")], ["delete", isRemote(group) ? t("deleteSubscription") : t("deleteGroup")]];
      const pick = await chooseSheet(group.name || t("local"), options);
      if (pick === "pin" || pick === "unpin") return mutate("pin_group", { id: group.id, pinned: pick === "pin" });
      if (pick === "rename") return head.parentElement.querySelector('[data-act="rename"]').click();
      if (pick === "copy") return head.parentElement.querySelector('[data-act="copy-links"]').click();
      if (pick === "export") return saveVia(`${group.name || "configs"}.txt`, "export_group", { id: group.id });
      if (pick === "update") return updateGroup(group.id);
      if (pick === "url") return editGroupUrl(group);
      if (pick === "delete") return deleteGroup(group);
    };
  });
  $page.querySelectorAll("[data-act]").forEach(btn => {
    btn.onclick = async e => {
      e.stopPropagation();
      const gid = btn.closest("[data-group]")?.dataset.group;
      const group = byId(gid);
      const pid = btn.closest("[data-id]")?.dataset.id;
      switch (btn.dataset.act) {
        case "toggle":
          if (cfg.collapsed.has(gid)) cfg.collapsed.delete(gid); else cfg.collapsed.add(gid);
          return render({ force: true });
        case "ping-group": return runPing({ group_id: gid });
        case "ping-one": return runPing({ id: pid });
        case "menu": return profileMenu(pid, gid);
        case "update-group": return updateGroup(gid);
        case "web": return native("open_release_page", { url: group.web_page }).catch(() => {});
        case "support": return native("open_release_page", { url: group.support_url }).catch(() => {});
        case "rename": {
          const name = await askText(t("renameGroup"), { subtitle: t("groupRenameHint"), value: group.name || "", placeholder: t("groupName") });
          if (name == null) return;
          if (!name.trim()) return toast(t("groupNameRequired"), "warning");
          return mutate("rename_group", { id: gid, name: name.trim() }, t("saved"));
        }
        case "pin": return mutate("pin_group", { id: gid, pinned: !group.pinned });
        case "copy-links": {
          const reply = await rpc("export_group", { id: gid });
          return reply.ok ? copyText(reply.data?.text || "") : toast(reply.error, "error");
        }
        case "share": return shareGroup(group);
        case "delete-group": return deleteGroup(group);
      }
    };
  });
}

async function editGroupUrl(group) {
  const url = await askText(t("setGroupUrl"), { subtitle: t("groupUrl"), value: group.url || "", placeholder: "https://" });
  if (url == null) return;
  return mutate("set_group_url", { id: group.id, url: url.trim() }, t("saved"));
}

/** Mac `clearGroup`: confirm, remove, then an Undo toast that puts the snapshot back. */
async function deleteGroup(group) {
  const remote = isRemote(group);
  if (!await confirmSheet(remote ? t("deleteSubscription") : t("deleteGroup"), t(remote ? "confirmDeleteSubscription" : "confirmDeleteGroup"), t("delete"), true)) return;
  const snapshot = JSON.parse(JSON.stringify(group));
  const reply = await rpc("clear_group", { id: group.id });
  if (!reply.ok) return toast(reply.error || t("failed"), "error");
  await refreshState();
  toastUndo(t(remote ? "subscriptionDeleted" : "groupDeleted", { name: group.name || t("local") }), async () => {
    const back = await rpc("restore_group", { group: snapshot });
    if (!back.ok) return toast(back.error, "error");
    toast(t("groupRestored"));
    await refreshState();
  });
}

/** Mac `profileMenu`. */
async function profileMenu(pid, gid) {
  const p = profiles().find(x => x.id === pid);
  if (!p) return;
  const options = [["ping", t("pingLabel")], ["copy", t("copyLink")], ["qr", t("showQr")], ["xray", t("copyJsonXray")], ["sing", t("copyJsonSing")]];
  if (p.protocol === "openvpn") options.push(["ovpn", t("exportOvpn")]);
  if (p.source_file) options.push(["source", `${t("exportOriginalFile")}: ${p.source_file}`]);
  options.push(["lock", t("lockShare")], ["edit", t("edit")], ["delete", t("delete")]);
  const pick = await chooseSheet(profileName(p), options);
  switch (pick) {
    case "ping": return runPing({ id: pid });
    case "copy": return copyText(p.link || "");
    case "qr": return showQr(profileName(p), p.link || "");
    case "xray": case "sing": {
      const reply = await rpc("profile_json", { id: pid });
      if (!reply.ok) return toast(reply.error, "error");
      return copyText(reply.data?.[pick === "xray" ? "xray" : "singbox"] || "");
    }
    case "ovpn": return saveVia(`${profileName(p) || "config"}.ovpn`, "export_ovpn", { id: pid });
    case "source": return saveVia(p.source_file, "save_profile_file", { id: pid });
    case "lock": return lockShare({ id: pid }, profileName(p));
    case "edit": return openEditor(p);
    case "delete":
      if (!await confirmSheet(t("delete"), profileName(p), t("delete"), true)) return;
      return mutate("delete", { id: pid });
  }
}

/** Mac add menu: clipboard, QR image, subscription URL, text, file, Clash YAML, .ovpn, manual, WARP. */
async function openAddSheet() {
  const r = await sheet({
    title: t("add"), subtitle: t("addHint"),
    body: `<div class="add-grid">
      <button class="add-tile" data-add="clip" style="--tint:var(--cyan)">${icons.copy}<span class="add-title">${esc(t("importClip"))}</span><span class="caption">${esc(t("clipHint"))}</span></button>
      <button class="add-tile" data-add="qr" style="--tint:var(--speed-up)">${icons.qr}<span class="add-title">${esc(t("qr"))}</span><span class="caption">${esc(t("qrHint"))}</span></button>
    </div>
    <div class="add-list">
      <button class="add-row" data-add="sub" style="--tint:var(--accent)">${cfgIcons.link}<span><span class="add-title">${esc(t("sub"))}</span><span class="caption">${esc(t("subHint"))}</span></span></button>
      <button class="add-row" data-add="text" style="--tint:var(--cyan)">${icons.file}<span><span class="add-title">${esc(t("add"))}</span><span class="caption">vless:// vmess:// https://</span></span></button>
      <button class="add-row" data-add="file" style="--tint:var(--ping-warn)">${icons.folder}<span><span class="add-title">${esc(t("file"))}</span><span class="caption">${esc(t("fileHint"))}</span></span></button>
      <button class="add-row" data-add="clash" style="--tint:var(--ping)">${icons.file}<span><span class="add-title">${esc(t("clashYaml"))}</span><span class="caption">${esc(t("clashYamlHint"))}</span></span></button>
      <button class="add-row" data-add="ovpn" style="--tint:rgb(242 115 51)">${icons.shield}<span><span class="add-title">${esc(t("ovpnFile"))}</span><span class="caption">${esc(t("ovpnFileHintDesktop"))}</span></span></button>
      <button class="add-row" data-add="manual" style="--tint:var(--cyan)">${cfgIcons.pencil}<span><span class="add-title">${esc(t("manual"))}</span><span class="caption">${esc(t("manualHint"))}</span></span></button>
      <button class="add-row" data-add="warp" style="--tint:rgb(245 140 51)">${icons.globe}<span><span class="add-title">${esc(t("warpTitle"))}</span><span class="caption">${esc(t("warpHint"))}</span></span></button>
    </div>`,
    actions: [{ id: "cancel", label: t("cancel"), quiet: true }],
    onReady: root => root.querySelectorAll("[data-add]").forEach(b => { b.onclick = () => root.close({ action: b.dataset.add }); }),
  });
  switch (r?.action) {
    case "clip": {
      const text = (await readClipboard() || "").trim();
      return text ? importText(text) : toast(t("clipboardEmpty"), "warning");
    }
    case "qr": return pickAndImport("image");
    case "file": case "clash": case "ovpn": return pickAndImport("config");
    case "manual": return openEditor(null);
    case "warp": return push("warp");
    case "text": {
      const s = await sheet({ title: t("add"), fields: [{ id: "text", label: "", multiline: true, placeholder: "vless://…  vmess://…  https://…" }], actions: [{ id: "cancel", label: t("cancel"), quiet: true }, { id: "ok", label: t("add"), primary: true }] });
      if (s?.action === "ok") importText(s.values.text);
      return;
    }
    case "sub": {
      const s = await sheet({ title: t("sub"), subtitle: t("subHint"), fields: [{ id: "name", label: t("subName"), latin: false, placeholder: t("sub") }, { id: "url", label: t("subUrl"), placeholder: "https://" }], actions: [{ id: "cancel", label: t("cancel"), quiet: true }, { id: "ok", label: t("add"), primary: true }] });
      if (s?.action !== "ok" || !s.values.url.trim()) return;
      toast(`${t("update")}…`);
      const reply = await rpc("subscribe", { name: s.values.name.trim(), url: s.values.url.trim() });
      if (!reply.ok) toast(importFailure(reply.error) || t("failed"), "error"); else showImported(reply);
      return refreshState();
    }
  }
}

/** Core error → user text (Mac: `Model.importFailure`). */
function importFailure(err) {
  switch (err) {
    case "wrong password": return t("wrongPassword");
    case "password required": return t("npvPasswordHint");
    case "recipient key required": return t("npvRecipient");
    case "could not read that config": case "unsupported file": case "no QR code found": return t("wrong");
    case "this group has no update url": return t("groupNoUpdateUrl");
    case "cancelled": return "";
    default: return err;
  }
}

function showImported(reply) {
  if (reply.data?.insecure_url) toast(t("insecureSubscription"), "warning");
  else toast(t("imported"));
}

/** `import` with the Mac's confirmations: whole-library replace, then a file password. */
async function importArgs(args) {
  let reply = await rpc("import", args);
  if (!reply.ok && reply.error === "library import needs confirmation") {
    if (!await confirmSheet(t("restore"), t("confirmRestore"), t("restore"), true)) return false;
    reply = await rpc("import", { ...args, replace: true });
  }
  if (!reply.ok && reply.error === "password required") {
    const password = await askText(t("filePassword"), { subtitle: t("npvPasswordHint"), secure: true, placeholder: "••••••••", okLabel: t("unlockFile") });
    if (!password) return false;
    return importArgs({ ...args, password });
  }
  if (!reply.ok) {
    const text = importFailure(reply.error);
    if (text) toast(text, "error");
    await refreshState();
    return false;
  }
  mergeState(reply);
  showImported(reply);
  await refreshState();
  return true;
}

async function importText(text, extra = {}) {
  text = (text || "").trim();
  if (!text) { toast(t("clipboardEmpty"), "warning"); return false; }
  return importArgs({ text, ...extra });
}

/** A V2Box / V2Open package: asks its password, then `unseal`. */
async function importSealed(data) {
  for (;;) {
    const password = await askText(t("filePassword"), { subtitle: t("filePasswordHint"), secure: true, placeholder: "••••••••", okLabel: t("unlockFile") });
    if (password == null) return;
    const reply = await rpc("unseal", { text: data, password });
    if (reply.ok) { toast(t("imported")); return refreshState(); }
    toast(importFailure(reply.error), "error");
    if (reply.error !== "wrong password") return;
  }
}

/** Imports one file (picked, or dropped on the window): configs, packages, NPV, `.ovpn`, QR images. */
async function importPath(path) {
  let f;
  try {
    f = await native("read_import_file", { path });
  } catch (err) {
    return toast(importFailure(err.message) || t("wrong"), "warning");
  }
  if (f.kind === "sealed") return importSealed(f.data);
  const extra = f.file_name ? { file_name: f.file_name } : {};
  if (f.kind === "npv") return importArgs({ ...(f.text ? { text: f.text } : { data: f.data }), password: "", ...extra });
  return importText(f.text, extra);
}

async function pickAndImport(kind) {
  if (!inTauri) return browserPick(kind);
  let path = null;
  try { path = await native("pick_file", { kind }); } catch (err) { return toast(err.message, "error"); }
  if (path) importPath(path);
}

// Browser preview: a file input stands in for the dialog (text files only).
function browserPick(kind) {
  const input = document.createElement("input");
  input.type = "file";
  if (kind === "image") input.accept = "image/*";
  input.onchange = () => { if (input.files[0]) importBrowserFile(input.files[0]); };
  input.click();
}

async function importBrowserFile(file) {
  if (file.type.startsWith("image/")) return toast(t("wrong"), "warning");
  importText(await file.text(), { file_name: file.name });
}

async function selectProfile(id) {
  const before = setting("selected_id", "");
  await mutate("select", { id });
  // Like the Mac and Android: switching configs while connected reconnects to the new one.
  if (app.runtime?.connected && id !== before && !app.runtime?.smart) {
    app.busy = true;
    const reply = await rpc("connect", { id });
    app.busy = false;
    if (!reply.ok) toast(reply.error, "error");
    await refreshState();
  }
}

async function runPing(args) {
  if (app.pinging) return;
  // Mac `runPing`: Ping all / a group shows the results fastest-first while they come in.
  if (!args.id && setting("sort_by", "default") !== "ping") await setSetting("sort_by", "ping");
  if (setting("throughput_test", false)) args = { ...args, throughput: true };
  app.pinging = true;
  cfg.pingingIds = new Set(args.id ? [args.id] : (args.group_id ? ((app.state?.groups || []).find(g => g.id === args.group_id)?.profiles || []) : profiles()).map(p => p.id));
  render({ force: true });
  const reply = await rpc("ping", args);
  app.pinging = false;
  cfg.pingingIds = null;
  if (reply.ok) toast(t("pingDone")); else toast(reply.error, "error");
  await refreshState();
}

/** One group, or every group with an update URL (`id` empty, like the Mac's Update all). */
async function updateGroup(id) {
  toast(t("update") + "…");
  const reply = await rpc("update_group", id ? { id } : {});
  if (!reply.ok) {
    toast(importFailure(reply.error), "error");
    const group = (app.state?.groups || []).find(g => g.id === id);
    if (group && reply.error === "this group has no update url") editGroupUrl(group);
  } else toast(t("subRefreshed"));
  await refreshState();
}

// Drag and drop: Tauri delivers dropped paths as window events (the webview's own drop events
// do not carry paths). In a browser the HTML5 events stand in.
const $drop = document.getElementById("drop");
function showDrop(on) {
  $drop.hidden = !on;
  if (on) $drop.querySelector(".drop-text").textContent = t("dropFilesHint");
}
listen("tauri://drag-enter", () => showDrop(true));
listen("tauri://drag-leave", () => showDrop(false));
listen("tauri://drag-drop", async payload => {
  showDrop(false);
  for (const path of payload?.paths || []) await importPath(path);
});
if (!inTauri) {
  window.addEventListener("dragover", e => { e.preventDefault(); showDrop(true); });
  window.addEventListener("dragleave", e => { if (!e.relatedTarget) showDrop(false); });
  window.addEventListener("drop", async e => {
    e.preventDefault();
    showDrop(false);
    for (const file of e.dataTransfer?.files || []) await importBrowserFile(file);
  });
}

// --- Settings --------------------------------------------------------------------------------
const startup = { autostart: null };

async function loadAutostart() {
  try { startup.autostart = Boolean(await native("autostart_get")); } catch { startup.autostart = false; }
  if (app.tab === "settings" && !app.stack.length) render();
}

function renderSettings() {
  const s = settings();
  const nav = (page, title, icon, value = "", tint = "") => navRow(page, title, icon, value).replace('class="row nav-row"', `class="row nav-row" ${tint ? `style="--tint:${tint}"` : ""}`);
  const action = (id, title, icon, tint = "", value = "") => `<button class="row nav-row" id="${id}" ${tint ? `style="--tint:${tint}"` : ""}><span class="row-icon">${icon}</span><div class="label">${esc(title)}</div>${value ? `<div class="value" dir="ltr">${esc(value)}</div>` : ""}</button>`;
  $page.innerHTML = `
    ${pageTitle(t("settings"))}
    ${updateBanner()}
    ${sectionTitle(t("general"))}
    <div class="card">
      ${softSelectRow("setLang", t("language"), s.language || "en", LANGUAGES, icons.globe)}
      ${selectRow("mode", t("mode"), [["tun", t("vpn")], ["proxy", t("proxy")]], "tun", icons.network)}
      ${selectRow("loglevel", t("log"), [["none", t("logNone")], ["error", t("logError")], ["warning", t("logWarning")], ["info", t("logInfo")], ["debug", t("logDebug")]], "none", icons.lines)}
      ${selectRow("theme", t("theme"), [["dark", t("themeDark")], ["light", t("themeLight")], ["system", t("themeSystem")]], "dark", icons.contrast)}
      ${toggleRow("glassy", t("glassy"), "", false)}
      ${selectRow("connect_button_size", t("connectButtonSize"), [["small", t("sizeSmall")], ["medium", t("sizeMedium")], ["large", t("sizeLarge")]], "medium", icons.circle)}
      ${selectRow("app_icon", t("appIcon"), [["default", t("iconDefault")], ["lime", t("iconLime")], ["violet", t("iconViolet")]], "default", icons.appicon)}
      ${toggleRow("legacy_slider", t("legacySlider"), "", false)}
      ${toggleRow("fab_fixed", t("fabFixed"), "", false)}
      ${toggleRow("fab_home_only", t("fabHomeOnly"), "", false)}
      ${action("resetLook", t("resetAppearance"), icons.refresh)}
    </div>
    <div class="card">
      ${switchRow("setAutostart", t("startAtLogin"), t("startAtLoginHint"), Boolean(startup.autostart), startup.autostart === null)}
      ${toggleRow("start_minimized", t("startMinimized"), t("startMinimizedHint"), false)}
      ${toggleRow("app_update_check", t("autoCheckUpdates"), t("autoCheckUpdatesHint"), true)}
      ${action("checkUpdates", t("checkForUpdates"), icons.download)}
    </div>
    ${sectionTitle(t("notificationsSection"))}
    <div class="card">
      ${toggleRow("notify_disconnect", t("notifyDisconnect"), t("notifyDisconnectHint"), true)}
      ${toggleRow("notify_errors", t("notifyErrors"), t("notifyErrorsHint"), true)}
      ${toggleRow("notify_subscription", t("notifySubscription"), t("notifySubscriptionHint"), true)}
    </div>
    <div class="card">
      ${toggleRow("allow_insecure", t("insecure"), "", false)}
      ${toggleRow("prefer_ipv6", t("ipv6"), "", false)}
      ${toggleRow("stop_on_sleep", t("sleep"), t("sleepSub"), true)}
      ${toggleRow("reconnect_after_wake", t("reconnectWake"), t("reconnectWakeHint"), false)}
      ${toggleRow("auto_reconnect", t("autoReconnect"), t("autoReconnectHint"), true)}
      ${toggleRow("kill_switch", t("kill"), t("killHint"), false)}
      ${action("copyHwid", t("deviceId"), icons.hash || icons.copy, "", String(s.hwid || "").slice(0, 10))}
      ${toggleRow("send_hwid", t("sendHwid"), t("sendHwidHint"), false)}
      ${toggleRow("mux_enabled", "Mux", "", false)}
      ${s.mux_enabled ? `<div class="row mux-row">${field("muxConcurrency", t("muxConcurrency"), String(s.mux_concurrency ?? 8), { placeholder: "8" })}<button class="btn wide" id="muxSave">${icons.check}<span>${esc(t("save"))}</span></button></div>` : ""}
    </div>
    ${sectionTitle(t("configs"))}
    <div class="card">
      ${toggleRow("sub_auto_update", t("subAutoUpdate"), t("subLastUpdate"), false)}
      ${softSelectRow("subInterval", t("subAutoInterval"), String(s.sub_auto_interval_hours ?? 24), [["6", "6"], ["12", "12"], ["24", "24"], ["48", "48"], ["72", "72"]], icons.clock)}
      ${toggleRow("throughput_test", t("throughputTest"), t("benchHint"), false)}
      ${toggleRow("auto_connect_best", t("autoConnectBest"), t("autoConnectBestHint"), false)}
      ${toggleRow("smart_connect", t("smartConnect"), t("smartConnectHint"), false)}
      ${toggleRow("smart_use_history", t("smartHistory"), t("smartHistoryHint"), true)}
      ${selectRow("smart_strategy", t("smartStrategy"), [["winner", t("smartWinner")], ["urltest", t("smartUrltest")]], "winner", icons.flag)}
    </div>
    ${sectionTitle(t("networkSection"))}
    <div class="card">
      ${nav("routing", t("routing"), icons.branch)}
      ${nav("dns", t("dns"), icons.server)}
      ${nav("warp", t("warpTitle"), connectionIcons.cloud, setting("warp_chain", false) ? t("warpChain") : "")}
      ${nav("network_settings", t("inbounds"), advancedIcons.antenna)}
      ${nav("speed_settings", t("speedTestSettings"), icons.gauge)}
      ${nav("on_demand", t("onDemandTitle"), connectionIcons.bolt)}
      ${nav("clash_status", t("clashApi"), connectionIcons.clash)}
      ${toggleRow("apply_system_proxy", t("proxy"), "", true)}
    </div>
    ${sectionTitle(t("advancedTitle"))}
    <div class="card">
      ${nav("advanced", t("advancedTitle"), advancedIcons.sliders)}
      ${nav("geo_assets", t("geoAssets"), advancedIcons.map)}
    </div>
    ${sectionTitle(t("dataSection"))}
    <div class="card">
      ${nav("backup_settings", t("backup"), icons.history || icons.download)}
      ${action("resetSettings", t("reset"), icons.refresh, "rgb(255 184 97)")}
      ${action("eraseAll", t("erase"), icons.trash, "rgb(255 92 115)")}
      ${nav("more", t("more"), icons.wrench)}
      ${nav("logs", t("logs"), icons.file)}
      ${nav("diagnostics", t("diagnostics"), icons.info)}
      ${nav("about", t("about"), icons.info)}
    </div>`;
  bindCommon();
  bindUpdateBanner();
  document.getElementById("setLang").onchange = e => setSetting("language", e.target.value);
  document.getElementById("setAutostart").onchange = async e => {
    try { startup.autostart = Boolean(await native("autostart_set", { on: e.target.checked })); } catch (err) { toast(err.message, "error"); }
    render({ force: true });
  };
  document.getElementById("checkUpdates").onclick = () => checkUpdate(true);
  document.getElementById("copyHwid").onclick = () => copyText(String(settings().hwid || ""));
  document.getElementById("subInterval").onchange = e => setSetting("sub_auto_interval_hours", Number(e.target.value) || 24);
  // Mac "Reset appearance".
  document.getElementById("resetLook").onclick = async () => {
    await rpc("set_many", { values: { theme: "dark", glassy: false, connect_button_size: "medium", app_icon: "default", legacy_slider: false, fab_fixed: false, fab_home_only: false } });
    await refreshState();
    toast(t("saved"));
  };
  const muxSave = document.getElementById("muxSave");
  if (muxSave) muxSave.onclick = async () => {
    const v = parseInt(document.getElementById("muxConcurrency").value, 10);
    if (!Number.isFinite(v) || v < 1) return toast(t("failed"), "warning");
    await setSetting("mux_concurrency", v);
    toast(t("saved"));
  };
  // Mac: `confirmDestructive` then `reset` (settings back to defaults) / `erase` (everything).
  document.getElementById("resetSettings").onclick = async () => {
    if (!await confirmSheet(t("reset"), t("confirmReset"), t("reset"), true)) return;
    await mutate("reset", {});
  };
  document.getElementById("eraseAll").onclick = async () => {
    if (!await confirmSheet(t("erase"), t("confirmErase"), t("erase"), true)) return;
    await mutate("erase", {});
  };
  if (startup.autostart === null) loadAutostart();
}

/** Mac `AboutView`, trimmed to what the desktop shell knows. */
function renderAbout() {
  const about = app.about || {};
  const os = app.platform || {};
  $page.innerHTML = `
    ${subHeader(t("about"))}
    <div class="card about-hero">
      <img class="about-icon" src="assets/icon.png" alt="">
      <div><div class="about-name">V2Open</div><div class="caption">${esc(about.app_version || os.shell_version || "")}</div></div>
    </div>
    <div class="card">
      <div class="row"><div class="label">${esc(t("appVersion"))}</div><div class="value">${esc(about.app_version || os.shell_version || "—")}</div></div>
      <div class="row"><div class="label">sing-box</div><div class="value">${esc(about.sing_box || "—")}</div></div>
      <div class="row"><div class="label">Xray</div><div class="value">${esc(about.xray || "—")}</div></div>
      <div class="row"><div class="label">OS</div><div class="value">${esc([os.os, os.arch].filter(Boolean).join(" ") || "—")}</div></div>
    </div>
    ${os.engine_found === false && os.os !== "browser" ? `<p class="caption">sing-box not found: ${esc(os.engine)}</p>` : ""}`;
  bindCommon();
  if (!app.about) loadAbout();
}

async function loadAbout() {
  app.platform = await platform();
  const reply = await rpc("about");
  app.about = reply.ok ? reply.data : {};
  if (app.stack.at(-1)?.page === "about") render();
}

// --- shell -----------------------------------------------------------------------------------
const pages = {
  speed: renderSpeed,
  clean_ip: renderCleanIp,
  fragment_finder: renderFragmentFinder,
  routing: renderRouting,
  route_editor: renderRouteEditor,
  dns: renderDns,
  dns_items: renderDnsItems,
  dns_item: renderDnsItem,
  logs: renderLogs,
  diagnostics: renderDiagnostics,
  backup_settings: renderBackup,
  warp: renderWarp,
  clash_status: renderClashStatus,
  on_demand: renderOnDemand,
  on_demand_rule: renderOnDemandRule,
  advanced: renderAdvanced,
  network_settings: renderNetwork,
  speed_settings: renderSpeedSettings,
  geo_assets: renderGeo,
  xray_advanced: renderXrayAdvanced,
  xray_balancer: renderXrayBalancer,
  editor: renderEditor,
  more: renderTools,
  about: renderAbout,
};

function render(opts = {}) {
  // Don't wipe what the user is typing when a background refresh arrives.
  const active = document.activeElement;
  if (!opts.force && active && $page.contains(active) && (active.tagName === "TEXTAREA" || (active.tagName === "INPUT" && active.type !== "checkbox"))) return;
  document.querySelectorAll(".tab").forEach(tab => tab.setAttribute("aria-selected", String(tab.dataset.tab === app.tab)));
  const top = $page.scrollTop;
  const pushed = app.stack.at(-1);
  if (pushed && pages[pushed.page]) pages[pushed.page](pushed.params || {});
  else if (app.tab === "home") renderHome();
  else if (app.tab === "configs") renderConfigs();
  else if (app.tab === "speedtest") renderSpeed();
  else renderSettings();
  $page.scrollTop = top;
  fitTitles();
  macifyPage();
  syncFab();
}

function switchTab(tab) {
  app.tab = tab;
  app.stack = [];
  resetDnsForm();
  resetConnectionDrafts();
  resetAdvancedDrafts();
  resetEditor();
  $page.scrollTop = 0;
  render({ force: true });
}

registerHooks({ refreshState, render });
document.querySelectorAll(".tab").forEach(tab => { tab.onclick = () => switchTab(tab.dataset.tab); });
onCoreChanged(() => refreshState());
// The shell's monitor thread ticks the core (auto-reconnect, due jobs) and sends each runtime.
listen("core-tick", runtime => applyRuntime(runtime));

// Timer redraw every second; in a browser (no monitor thread) poll the mock like the shell would.
let ticks = 0;
setInterval(async () => {
  ticks += 1;
  if (!inTauri) {
    if (app.runtime?.connected || app.busy) await refreshRuntime();
    if (ticks % 4 === 0) await rpc("tick");
  }
  if (!app.stack.length && app.tab === "home") renderHomeLive();
}, 1000);

await setLanguage("en");
render();
await refreshState();
if (setting("app_update_check", true)) setTimeout(() => checkUpdate(false), 4000);
