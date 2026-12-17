// V2Open desktop UI: Home, Configs and Settings over the core RPCs (docs/rpc.md).
import { rpc, call, platform, readClipboard, onCoreChanged } from "./rpc.js";
import { t, setLanguage, LANGUAGES } from "./i18n.js";

const app = {
  tab: "home",
  state: null,       // last `state` snapshot
  runtime: {},       // last `runtime`
  busy: false,       // connect / disconnect in flight
  pinging: false,
  about: null,
  platform: null,
};

const $page = document.getElementById("page");
const $toast = document.getElementById("toast");

// --- helpers ---------------------------------------------------------------------------------
const esc = s => String(s ?? "").replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

function rate(bytes) {
  const b = Number(bytes) || 0;
  if (b < 1024) return `${b} B/s`;
  if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} KB/s`;
  return `${(b / 1024 / 1024).toFixed(2)} MB/s`;
}

function clock(seconds) {
  const s = Math.max(0, Math.floor(seconds));
  const pad = n => String(n).padStart(2, "0");
  return `${pad(Math.floor(s / 3600))}:${pad(Math.floor((s % 3600) / 60))}:${pad(s % 60)}`;
}

function pingMark(ms) {
  if (ms === 0) return { text: t("pingTimeout"), color: "var(--ping-dead)" };
  if (ms == null || ms < 0) return { text: "—", color: "var(--muted)" };
  if (ms > 400) return { text: `${ms}ms`, color: "var(--ping-bad)" };
  if (ms > 200) return { text: `${ms}ms`, color: "var(--ping-warn)" };
  return { text: `${ms}ms`, color: "var(--ping)" };
}

let toastTimer = 0;
function toast(text, isError = false) {
  $toast.textContent = text;
  $toast.classList.toggle("err", isError);
  $toast.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { $toast.hidden = true; }, isError ? 5000 : 2200);
}

function profiles() {
  return (app.state?.groups || []).flatMap(g => g.profiles || []);
}

function selectedProfile() {
  const id = app.state?.settings?.selected_id;
  return profiles().find(p => p.id === id) || null;
}

const icons = {
  power: '<svg viewBox="0 0 24 24"><path d="M12 3v8"/><path d="M6.3 6.8a8 8 0 1 0 11.4 0"/></svg>',
  ping: '<svg viewBox="0 0 24 24"><path d="M3 12h4l3-7 4 14 3-7h4"/></svg>',
  refresh: '<svg viewBox="0 0 24 24"><path d="M20 11a8 8 0 1 0-2.3 5.7"/><path d="M20 4v7h-7"/></svg>',
  trash: '<svg viewBox="0 0 24 24"><path d="M4 7h16"/><path d="M9 7V4h6v3"/><path d="M6 7l1 13h10l1-13"/></svg>',
};

// --- theme -----------------------------------------------------------------------------------
const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");
function applyTheme() {
  const pref = app.state?.settings?.theme || "dark";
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
    await setLanguage(app.state.settings?.language || "en");
    applyTheme();
  } else if (!app.state) {
    toast(reply.error, true);
  }
  render();
}

async function refreshRuntime() {
  const reply = await rpc("runtime");
  if (reply.ok) {
    app.runtime = reply.data;
    if (app.tab === "home") renderHomeLive();
  }
}

async function setSetting(key, value) {
  const reply = await rpc("set", { key, value });
  if (!reply.ok) toast(reply.error, true);
  await refreshState();
}

// --- Home ------------------------------------------------------------------------------------
function renderHome() {
  const profile = selectedProfile();
  $page.innerHTML = `
    <div class="home">
      <h1 class="title" data-t="home">${esc(t("home"))}</h1>
      <button id="power" class="power" aria-label="${esc(t("connect"))}">${icons.power}</button>
      <div id="status" class="status"></div>
      <div id="timer" class="timer">00:00:00</div>
      <div class="speeds">
        <div class="speed down"><div class="k"><span class="dot"></span>${esc(t("download"))}</div><div class="v" id="down">0 B/s</div></div>
        <div class="speed up"><div class="k"><span class="dot"></span>${esc(t("upload"))}</div><div class="v" id="up">0 B/s</div></div>
      </div>
      <button class="selected" id="pick">
        <div class="name">${esc(profile ? profile.name : t("empty"))}</div>
        <div class="proto">${esc(profile ? profile.protocol || "" : t("addHint"))}</div>
      </button>
    </div>`;
  document.getElementById("power").onclick = toggleConnect;
  document.getElementById("pick").onclick = () => switchTab("configs");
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

async function toggleConnect() {
  if (app.busy) return;
  app.busy = true;
  renderHomeLive();
  const connected = Boolean(app.runtime?.connected);
  const reply = connected
    ? await rpc("disconnect")
    : await rpc("connect", { id: app.state?.settings?.selected_id || "" });
  app.busy = false;
  if (!reply.ok) toast(reply.error, true);
  await refreshState();
}

// --- Configs ---------------------------------------------------------------------------------
function renderConfigs() {
  const groups = app.state?.groups || [];
  const selected = app.state?.settings?.selected_id;
  const total = profiles().length;
  let html = `
    <h1 class="title">${esc(t("configs"))}</h1>
    <textarea id="importText" class="import" placeholder="vless://…  vmess://…  https://…" spellcheck="false"></textarea>
    <div class="btn-row">
      <button class="btn primary" id="importAdd">${esc(t("add"))}</button>
      <button class="btn" id="importClip">${esc(t("importClip"))}</button>
      <button class="btn" id="pingAll" ${app.pinging || !total ? "disabled" : ""}>${esc(app.pinging ? t("pinging") : t("pingAll"))}</button>
    </div>`;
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
      html += `
        <div class="profile ${p.id === selected ? "active" : ""}" data-id="${esc(p.id)}">
          <div class="radio"></div>
          <div class="info">
            <div class="pname">${esc(p.name || p.address)}</div>
            <div class="meta">${esc([p.protocol, p.address && `${p.address}:${p.port ?? ""}`].filter(Boolean).join(" · "))}</div>
          </div>
          <div class="ping" style="color:${mark.color}">${esc(mark.text)}</div>
          <button class="icon-btn" data-act="delete" title="${esc(t("delete"))}">${icons.trash}</button>
        </div>`;
    }
    html += `</div>`;
  }
  $page.innerHTML = html;

  document.getElementById("importAdd").onclick = () => importText(document.getElementById("importText").value);
  document.getElementById("importClip").onclick = async () => {
    const text = (await readClipboard() || "").trim();
    if (!text) return toast(t("clipboardEmpty"), true);
    importText(text);
  };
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
          if (!confirm(t("confirmDeleteGroup"))) return;
          return mutate("delete", { id: groupId });
        case "delete": return mutate("delete", { id: profileId });
      }
    };
  });
}

async function mutate(method, args) {
  const reply = await rpc(method, args);
  if (!reply.ok) toast(reply.error, true);
  await refreshState();
  return reply;
}

async function importText(text, extra = {}) {
  text = (text || "").trim();
  if (!text) return toast(t("clipboardEmpty"), true);
  let reply = await rpc("import", { text, ...extra });
  if (!reply.ok && reply.error === "library import needs confirmation") {
    if (!confirm(reply.error)) return;
    reply = await rpc("import", { text, ...extra, replace: true });
  }
  if (!reply.ok && reply.error === "password required") {
    const password = prompt(reply.error);
    if (!password) return;
    return importText(text, { ...extra, password });
  }
  if (reply.ok) {
    toast(t("imported"));
    if (reply.data?.insecure_url) toast("http:// subscription (not encrypted)", true);
  } else {
    toast(reply.error, true);
  }
  await refreshState();
}

async function selectProfile(id) {
  const before = app.state?.settings?.selected_id;
  await mutate("select", { id });
  // Like the Mac and Android: switching configs while connected reconnects to the new one.
  if (app.runtime?.connected && id !== before && !app.runtime?.smart) {
    app.busy = true;
    const reply = await rpc("connect", { id });
    app.busy = false;
    if (!reply.ok) toast(reply.error, true);
    await refreshState();
  }
}

async function runPing(args) {
  if (app.pinging) return;
  app.pinging = true;
  render();
  const reply = await rpc("ping", args);
  app.pinging = false;
  if (reply.ok) toast(t("pingDone")); else toast(reply.error, true);
  await refreshState();
}

async function updateGroup(id) {
  toast(t("update") + "…");
  const reply = await rpc("update_group", { id });
  if (!reply.ok) toast(reply.error, true); else toast(t("update") + " ✓");
  await refreshState();
}

// --- Settings --------------------------------------------------------------------------------
function select(id, value, options) {
  return `<select id="${id}">${options.map(([v, label]) => `<option value="${esc(v)}" ${v === value ? "selected" : ""}>${esc(label)}</option>`).join("")}</select>`;
}

function renderSettings() {
  const s = app.state?.settings || {};
  const about = app.about || {};
  const os = app.platform || {};
  $page.innerHTML = `
    <h1 class="title">${esc(t("settings"))}</h1>
    <div class="section-title">${esc(t("general"))}</div>
    <div class="card">
      <div class="row"><div class="label">${esc(t("language"))}</div>${select("setLang", s.language || "en", LANGUAGES)}</div>
      <div class="row"><div class="label">${esc(t("theme"))}</div>${select("setTheme", s.theme || "dark", [["dark", t("themeDark")], ["light", t("themeLight")], ["system", t("themeSystem")]])}</div>
      <div class="row"><div class="label">${esc(t("mode"))}</div>${select("setMode", s.mode || "tun", [["tun", t("vpn")], ["proxy", t("proxy")]])}</div>
    </div>
    <div class="section-title">${esc(t("about"))}</div>
    <div class="card">
      <div class="row"><div class="label">${esc(t("appVersion"))}</div><div class="value">${esc(about.app_version || os.shell_version || "")}</div></div>
      <div class="row"><div class="label">sing-box</div><div class="value">${esc(about.sing_box || "—")}</div></div>
      <div class="row"><div class="label">Xray</div><div class="value">${esc(about.xray || "—")}</div></div>
      <div class="row"><div class="label">OS</div><div class="value">${esc([os.os, os.arch].filter(Boolean).join(" "))}</div></div>
    </div>
    ${os.engine_found === false && os.os !== "browser" ? `<p class="caption">sing-box not found: ${esc(os.engine)}</p>` : ""}`;
  document.getElementById("setLang").onchange = e => setSetting("language", e.target.value);
  document.getElementById("setTheme").onchange = e => setSetting("theme", e.target.value);
  document.getElementById("setMode").onchange = e => setSetting("mode", e.target.value);
  if (!app.about) loadAbout();
}

async function loadAbout() {
  app.platform = await platform();
  const reply = await rpc("about");
  app.about = reply.ok ? reply.data : {};
  if (app.tab === "settings") renderSettings();
}

// --- shell -----------------------------------------------------------------------------------
function render() {
  document.querySelectorAll(".tab").forEach(tab => tab.setAttribute("aria-selected", String(tab.dataset.tab === app.tab)));
  const top = $page.scrollTop;
  if (app.tab === "home") renderHome();
  else if (app.tab === "configs") renderConfigs();
  else renderSettings();
  $page.scrollTop = top;
}

function switchTab(tab) {
  app.tab = tab;
  $page.scrollTop = 0;
  render();
}

document.querySelectorAll(".tab").forEach(tab => { tab.onclick = () => switchTab(tab.dataset.tab); });
onCoreChanged(() => refreshState());

// Live speed / timer while connected; a `tick` now and then runs the core's due jobs (auto
// reconnect, subscription updates) like the Mac's timer.
let ticks = 0;
setInterval(async () => {
  ticks += 1;
  if (app.runtime?.connected || app.busy || app.runtime?.phase === "reconnecting") await refreshRuntime();
  else if (app.tab === "home") renderHomeLive();
  if (ticks % 10 === 0) {
    const reply = await rpc("tick");
    if (reply.ok && reply.data?.runtime) {
      const wasOn = app.runtime?.connected;
      app.runtime = reply.data.runtime;
      if (wasOn !== app.runtime.connected) await refreshState();
    }
  }
}, 1000);

await setLanguage("en");
render();
await refreshState();
