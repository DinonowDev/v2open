// V2Open desktop UI: Home, Configs, Tools and Settings over the core RPCs (docs/rpc.md).
import { rpc, inTauri, native, platform, readClipboard, onCoreChanged, listen } from "./rpc.js";
import { t, setLanguage, language, LANGUAGES } from "./i18n.js";
import {
  app, $page, esc, rate, clock, pingMark, toast, setting, settings, profiles, selectedProfile, profileName,
  mergeState, registerHooks, mutate, setSetting, push, icons, sectionTitle, toggleRow, switchRow, selectRow,
  selectEl, navRow, bindCommon, confirmSheet, askText,
} from "./core.js";
import { renderTools, renderCleanIp, renderFragmentFinder, renderSpeed } from "./pages/tools.js";
import { renderRouting, renderRouteEditor } from "./pages/routing.js";
import { renderDns, renderDnsItems, renderDnsItem, resetDnsForm } from "./pages/dns.js";

// --- theme -----------------------------------------------------------------------------------
const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");
function applyTheme() {
  const pref = setting("theme", "dark");
  const light = pref === "light" || (pref === "system" && !darkQuery.matches);
  document.documentElement.dataset.theme = light ? "light" : "dark";
}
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
    if (!app.stack.length && app.tab === "tools") render();
  }
  if (!app.stack.length && app.tab === "home") renderHomeLive();
}

// --- tray (labels in the current language, status line) --------------------------------------
let trayKey = "";
function syncTray() {
  const rt = app.runtime || {};
  let status = t("menuDisconnected");
  if (rt.connected) status = rt.profile_name ? t("menuConnectedTo", { name: rt.profile_name }) : t("connected");
  else if (rt.phase === "reconnecting") status = t("menuReconnecting");
  else if (rt.phase === "connecting" || app.busy) status = t("connecting");
  const labels = { show: t("openApp"), connect: t("connect"), disconnect: t("disconnect"), quit: t("quitApp"), status, connected: Boolean(rt.connected) };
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
function renderHome() {
  const profile = selectedProfile();
  $page.innerHTML = `
    ${updateBanner()}
    <div class="home">
      <h1 class="title">${esc(t("home"))}</h1>
      <button id="power" class="power" aria-label="${esc(t("connect"))}">${icons.power}</button>
      <div id="status" class="status"></div>
      <div id="timer" class="timer">00:00:00</div>
      <div class="speeds">
        <div class="speed down"><div class="k"><span class="dot"></span>${esc(t("download"))}</div><div class="v" id="down">0 B/s</div></div>
        <div class="speed up"><div class="k"><span class="dot"></span>${esc(t("upload"))}</div><div class="v" id="up">0 B/s</div></div>
      </div>
      <button class="selected" id="pick">
        <div class="name">${esc(profile ? profileName(profile) : (setting("smart_connect", false) ? t("smartConnect") : t("empty")))}</div>
        <div class="proto">${esc(profile ? profile.protocol || "" : t("addHint"))}</div>
      </button>
    </div>`;
  document.getElementById("power").onclick = toggleConnect;
  document.getElementById("pick").onclick = () => switchTab("configs");
  bindUpdateBanner();
  renderHomeLive();
}

function renderHomeLive() {
  const power = document.getElementById("power");
  if (!power) return;
  const rt = app.runtime || {};
  const on = Boolean(rt.connected);
  const phase = rt.phase || "idle";
  power.classList.toggle("on", on);
  power.classList.toggle("busy", app.busy || phase === "connecting" || phase === "reconnecting");
  power.setAttribute("aria-label", t(on ? "disconnect" : "connect"));
  const status = document.getElementById("status");
  status.className = "status";
  if ((phase === "error" || phase === "reconnecting") && rt.error) {
    status.textContent = rt.error;
    status.classList.add("err");
  } else if (app.busy || phase === "connecting") {
    status.textContent = t("connecting");
  } else if (on) {
    status.textContent = rt.profile_name ? `${t("connected")} · ${rt.profile_name}` : t("connected");
    status.classList.add("on");
  } else {
    status.textContent = t("disconnected");
  }
  const since = Number(rt.connected_at) || 0;
  document.getElementById("timer").textContent = on && since ? clock(Date.now() / 1000 - since) : "00:00:00";
  document.getElementById("down").textContent = rate(on ? rt.download_speed : 0);
  document.getElementById("up").textContent = rate(on ? rt.upload_speed : 0);
}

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

// --- Configs ---------------------------------------------------------------------------------
let importDraft = "";

function renderConfigs() {
  const groups = app.state?.groups || [];
  const selected = setting("selected_id", "");
  const total = profiles().length;
  let html = `
    <h1 class="title">${esc(t("configs"))}</h1>
    <textarea id="importText" class="import" placeholder="vless://…  vmess://…  https://…" spellcheck="false" dir="ltr">${esc(importDraft)}</textarea>
    <div class="btn-row">
      <button class="btn primary" id="importAdd">${esc(t("add"))}</button>
      <button class="btn" id="importClip">${esc(t("importClip"))}</button>
      <button class="btn" id="importFile" title="${esc(t("fileHint"))}">${icons.folder}<span>${esc(t("file"))}</span></button>
      <button class="btn" id="importQr" title="${esc(t("chooseImage"))}">${icons.qr}<span>${esc(t("qr"))}</span></button>
      <button class="btn" id="pingAll" ${app.pinging || !total ? "disabled" : ""}>${esc(app.pinging ? t("pinging") : t("pingAll"))}</button>
    </div>
    <p class="caption drop-hint">${esc(t("dropFilesHint"))}</p>`;
  if (!total) html += `<div class="empty">${esc(t("empty"))}<br><span class="caption">${esc(t("addHint"))}</span></div>`;
  for (const group of groups) {
    const list = group.profiles || [];
    if (!list.length && group.kind === "local") continue;
    html += `
      <div class="group-head" data-group="${esc(group.id)}">
        <div class="name">${esc(group.name || t("local"))}</div>
        <div class="count">${list.length}</div>
        <button class="icon-btn" data-act="ping-group" title="${esc(t("pingLabel"))}">${icons.ping}</button>
        ${group.url ? `<button class="icon-btn" data-act="update-group" title="${esc(t("update"))}">${icons.refresh}</button>` : ""}
        <button class="icon-btn" data-act="delete-group" title="${esc(t("deleteGroup"))}">${icons.trash}</button>
      </div>
      <div class="card">`;
    for (const p of list) {
      const mark = pingMark(p.ping);
      const meta = [p.protocol, p.address && `${p.address}:${p.port ?? ""}`].filter(Boolean).join(" · ");
      const rel = Number.isFinite(p.reliability) ? `<span class="rel" style="color:${p.reliability >= 70 ? "var(--ping)" : p.reliability >= 40 ? "var(--ping-warn)" : "var(--ping-bad)"}">${esc(t("reliability"))} <bdi dir="ltr">${p.reliability}%</bdi></span>` : "";
      html += `
        <div class="profile ${p.id === selected ? "active" : ""}" data-id="${esc(p.id)}">
          <div class="radio"></div>
          <div class="info">
            <div class="pname">${esc(profileName(p))}</div>
            <div class="meta" dir="ltr">${esc(meta)}</div>${rel ? `<div class="rel-line">${rel}</div>` : ""}
          </div>
          <div class="ping" style="color:${mark.color}">${esc(mark.text)}</div>
          <button class="icon-btn" data-act="delete" title="${esc(t("delete"))}">${icons.trash}</button>
        </div>`;
    }
    html += `</div>`;
  }
  $page.innerHTML = html;

  const area = document.getElementById("importText");
  area.oninput = () => { importDraft = area.value; };
  document.getElementById("importAdd").onclick = async () => { if (await importText(area.value)) importDraft = ""; render({ force: true }); };
  document.getElementById("importClip").onclick = async () => {
    const text = (await readClipboard() || "").trim();
    if (!text) return toast(t("clipboardEmpty"), "warning");
    importText(text);
  };
  document.getElementById("importFile").onclick = () => pickAndImport("config");
  document.getElementById("importQr").onclick = () => pickAndImport("image");
  document.getElementById("pingAll").onclick = () => runPing({});
  $page.querySelectorAll(".profile").forEach(row => {
    row.onclick = e => { if (!e.target.closest("[data-act]")) selectProfile(row.dataset.id); };
  });
  $page.querySelectorAll("[data-act]").forEach(btn => {
    btn.onclick = async e => {
      e.stopPropagation();
      const groupId = btn.closest("[data-group]")?.dataset.group;
      const profileId = btn.closest("[data-id]")?.dataset.id;
      switch (btn.dataset.act) {
        case "ping-group": return runPing({ group_id: groupId });
        case "update-group": return updateGroup(groupId);
        case "delete-group":
          if (!await confirmSheet(t("deleteGroup"), t("confirmDeleteGroup"), t("delete"), true)) return;
          return mutate("delete", { id: groupId });
        case "delete": return mutate("delete", { id: profileId });
      }
    };
  });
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
  app.pinging = true;
  render({ force: true });
  const reply = await rpc("ping", args);
  app.pinging = false;
  if (reply.ok) toast(t("pingDone")); else toast(reply.error, "error");
  await refreshState();
}

async function updateGroup(id) {
  toast(t("update") + "…");
  const reply = await rpc("update_group", { id });
  if (!reply.ok) toast(importFailure(reply.error), "error"); else toast(t("subRefreshed"));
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
  const about = app.about || {};
  const os = app.platform || {};
  $page.innerHTML = `
    ${updateBanner()}
    <h1 class="title">${esc(t("settings"))}</h1>
    ${sectionTitle(t("general"))}
    <div class="card">
      <div class="row"><div class="label">${esc(t("language"))}</div>${selectEl("setLang", s.language || "en", LANGUAGES)}</div>
      ${selectRow("theme", t("theme"), [["dark", t("themeDark")], ["light", t("themeLight")], ["system", t("themeSystem")]], "dark")}
      ${selectRow("mode", t("mode"), [["tun", t("vpn")], ["proxy", t("proxy")]], "tun")}
      ${switchRow("setAutostart", t("startAtLogin"), t("startAtLoginHint"), Boolean(startup.autostart), startup.autostart === null)}
      ${toggleRow("start_minimized", t("startMinimized"), t("startMinimizedHint"), false)}
    </div>
    ${sectionTitle(t("connectionSection"))}
    <div class="card">
      ${toggleRow("auto_reconnect", t("autoReconnect"), t("autoReconnectHint"), true)}
      ${toggleRow("kill_switch", t("kill"), t("killHint"), false)}
      ${toggleRow("apply_system_proxy", t("systemProxy"), "", true)}
    </div>
    ${sectionTitle(t("configs"))}
    <div class="card">
      ${toggleRow("auto_connect_best", t("autoConnectBest"), t("autoConnectBestHint"), false)}
      ${toggleRow("smart_connect", t("smartConnect"), t("smartConnectHint"), false)}
      ${toggleRow("smart_use_history", t("smartHistory"), t("smartHistoryHint"), true)}
      ${selectRow("smart_strategy", t("smartStrategy"), [["winner", t("smartWinner")], ["urltest", t("smartUrltest")]], "winner")}
    </div>
    ${sectionTitle(t("networkSection"))}
    <div class="card">
      ${navRow("routing", t("routing"), icons.branch)}
      ${navRow("dns", t("dns"), icons.server)}
    </div>
    ${sectionTitle(t("updates"))}
    <div class="card">
      ${toggleRow("app_update_check", t("autoCheckUpdates"), t("autoCheckUpdatesHint"), true)}
      <button class="row nav-row" id="checkUpdates"><span class="row-icon">${icons.download}</span><div class="label">${esc(t("checkForUpdates"))}</div></button>
    </div>
    ${sectionTitle(t("about"))}
    <div class="card">
      <div class="row"><div class="label">${esc(t("appVersion"))}</div><div class="value">${esc(about.app_version || os.shell_version || "")}</div></div>
      <div class="row"><div class="label">sing-box</div><div class="value">${esc(about.sing_box || "—")}</div></div>
      <div class="row"><div class="label">Xray</div><div class="value">${esc(about.xray || "—")}</div></div>
      <div class="row"><div class="label">OS</div><div class="value">${esc([os.os, os.arch].filter(Boolean).join(" "))}</div></div>
    </div>
    ${os.engine_found === false && os.os !== "browser" ? `<p class="caption">sing-box not found: ${esc(os.engine)}</p>` : ""}`;
  bindCommon();
  bindUpdateBanner();
  document.getElementById("setLang").onchange = e => setSetting("language", e.target.value);
  document.getElementById("setAutostart").onchange = async e => {
    try { startup.autostart = Boolean(await native("autostart_set", { on: e.target.checked })); } catch (err) { toast(err.message, "error"); }
    render({ force: true });
  };
  document.getElementById("checkUpdates").onclick = () => checkUpdate(true);
  if (!app.about) loadAbout();
  if (startup.autostart === null) loadAutostart();
}

async function loadAbout() {
  app.platform = await platform();
  const reply = await rpc("about");
  app.about = reply.ok ? reply.data : {};
  if (app.tab === "settings" && !app.stack.length) render();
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
  else if (app.tab === "tools") renderTools();
  else renderSettings();
  $page.scrollTop = top;
}

function switchTab(tab) {
  app.tab = tab;
  app.stack = [];
  resetDnsForm();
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
