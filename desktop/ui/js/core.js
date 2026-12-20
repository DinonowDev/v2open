// Shared UI state, formatting, navigation (tabs + pushed pages), sheets and row builders.
// Page modules import from here; app.js wires the renderers in with `registerPages`.
import { rpc } from "./rpc.js";
import { t } from "./i18n.js";

export const app = {
  tab: "home",
  stack: [],         // pushed pages on top of the tab: [{page, params}]
  state: null,       // last `state` snapshot
  runtime: {},       // last runtime (from `state`, `runtime` or the monitor's `core-tick`)
  busy: false,       // connect / disconnect in flight
  pinging: false,
  about: null,
  platform: null,
  update: null,      // `check_update` reply when a newer release exists
};

export const $page = document.getElementById("page");
const $toast = document.getElementById("toast");

// --- formatting ------------------------------------------------------------------------------
export const esc = s => String(s ?? "").replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

export function rate(bytes) {
  const b = Number(bytes) || 0;
  if (b < 1024) return `${b} B/s`;
  if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} KB/s`;
  return `${(b / 1024 / 1024).toFixed(2)} MB/s`;
}

export function clock(seconds) {
  const s = Math.max(0, Math.floor(seconds));
  const pad = n => String(n).padStart(2, "0");
  return `${pad(Math.floor(s / 3600))}:${pad(Math.floor((s % 3600) / 60))}:${pad(s % 60)}`;
}

/** Colour for a latency, like the Mac's `PingMark.color`. */
export function pingColor(ms) {
  if (ms == null || ms < 0) return "var(--muted)";
  if (ms === 0) return "var(--ping-dead)";
  if (ms > 400) return "var(--ping-bad)";
  if (ms > 200) return "var(--ping-warn)";
  return "var(--ping)";
}

export function pingMark(ms) {
  if (ms === 0) return { text: t("pingTimeout"), color: "var(--ping-dead)" };
  if (ms == null || ms < 0) return { text: "—", color: "var(--muted)" };
  return { text: `${ms}ms`, color: pingColor(ms) };
}

let toastTimer = 0;
export function toast(text, tone = "ok") {
  if (tone === true) tone = "error";
  $toast.textContent = text;
  $toast.className = `toast ${tone === "error" ? "err" : tone === "warning" ? "warn" : ""}`;
  $toast.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { $toast.hidden = true; }, tone === "error" ? 5000 : 2400);
}

// --- state accessors -------------------------------------------------------------------------
export const settings = () => app.state?.settings || {};
export function setting(key, fallback) {
  const v = settings()[key];
  return v === undefined || v === null ? fallback : v;
}
export const profiles = () => (app.state?.groups || []).flatMap(g => g.profiles || []);
export function selectedProfile() {
  const id = settings().selected_id;
  return profiles().find(p => p.id === id) || null;
}
export const profileName = p => (p && (p.remark || p.name || p.address)) || "";

/** Applies a reply whose `data` is a full state snapshot (most mutating RPCs). */
export function mergeState(reply) {
  if (reply?.ok && reply.data && typeof reply.data === "object" && reply.data.settings) {
    app.state = reply.data;
    if (reply.data.runtime) app.runtime = reply.data.runtime;
  }
}

let hooks = { refreshState: async () => {}, render: () => {} };
export function registerHooks(h) { hooks = { ...hooks, ...h }; }
export const refreshState = () => hooks.refreshState();
export const render = opts => hooks.render(opts);

export async function setSetting(key, value) {
  const reply = await rpc("set", { key, value });
  if (!reply.ok) toast(reply.error, "error");
  await refreshState();
}

/** Runs a mutating RPC, shows its error, merges its state and re-renders. */
export async function mutate(method, args = {}, okText = "") {
  const reply = await rpc(method, args);
  if (!reply.ok) toast(reply.error, "error");
  else if (okText) toast(okText);
  await refreshState();
  return reply;
}

// --- navigation ------------------------------------------------------------------------------
export function push(page, params = {}) {
  app.stack.push({ page, params });
  $page.scrollTop = 0;
  render({ force: true });
}

export function pop() {
  app.stack.pop();
  $page.scrollTop = 0;
  render({ force: true });
}

// --- icons (stroke, 24×24) -------------------------------------------------------------------
const path = d => `<svg viewBox="0 0 24 24" aria-hidden="true">${d}</svg>`;
export const icons = {
  power: path('<path d="M12 3v8"/><path d="M6.3 6.8a8 8 0 1 0 11.4 0"/>'),
  ping: path('<path d="M3 12h4l3-7 4 14 3-7h4"/>'),
  hash: path('<path d="M9 4L7 20M17 4l-2 16M4 9h16M3 15h16"/>'),
  history: path('<path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5M12 7v5l3 2"/>'),
  chevronDown: path('<path d="M6 9l6 6 6-6"/>'),
  flag: path('<path d="M5 21V4M5 4h11l-2 4 2 4H5"/>'),
  network: path('<circle cx="12" cy="12" r="9"/><path d="M3.6 9h16.8M3.6 15h16.8M12 3c2.5 2.5 3.5 5.5 3.5 9s-1 6.5-3.5 9c-2.5-2.5-3.5-5.5-3.5-9s1-6.5 3.5-9z"/>'),
  chip: path('<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 3v3M15 3v3M9 18v3M15 18v3M3 9h3M3 15h3M18 9h3M18 15h3"/>'),
  lines: path('<path d="M4 6h16M4 10h11M4 14h16M4 18h9"/>'),
  contrast: path('<circle cx="12" cy="12" r="9"/><path d="M12 3v18a9 9 0 0 0 0-18z" fill="currentColor"/>'),
  circle: path('<circle cx="12" cy="12" r="8"/>'),
  appicon: path('<rect x="4" y="4" width="16" height="16" rx="4"/>'),
  clock: path('<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>'),
  refresh: path('<path d="M20 11a8 8 0 1 0-2.3 5.7"/><path d="M20 4v7h-7"/>'),
  trash: path('<path d="M4 7h16"/><path d="M9 7V4h6v3"/><path d="M6 7l1 13h10l1-13"/>'),
  back: path('<path d="M15 5l-7 7 7 7"/>'),
  chevron: path('<path d="M9 5l7 7-7 7"/>'),
  plus: path('<path d="M12 5v14M5 12h14"/>'),
  check: path('<path d="M5 12.5l4.5 4.5L19 7"/>'),
  x: path('<path d="M6 6l12 12M18 6L6 18"/>'),
  copy: path('<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"/>'),
  folder: path('<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>'),
  qr: path('<path d="M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4z"/><path d="M14 14h2v2h-2zM18 14h2M14 18h2M18 18h2v2"/>'),
  radar: path('<circle cx="12" cy="12" r="2"/><path d="M7.8 7.8a6 6 0 0 0 0 8.4M16.2 7.8a6 6 0 0 1 0 8.4M5 5a10 10 0 0 0 0 14M19 5a10 10 0 0 1 0 14"/>'),
  scissors: path('<circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M8.1 8.1L20 20M8.1 15.9L20 4"/>'),
  gauge: path('<path d="M4 18a9 9 0 1 1 16 0"/><path d="M12 13l4-5"/>'),
  branch: path('<circle cx="6" cy="5" r="2"/><circle cx="6" cy="19" r="2"/><circle cx="18" cy="8" r="2"/><path d="M6 7v10M18 10c0 4-6 3-12 7"/>'),
  server: path('<rect x="3" y="4" width="18" height="7" rx="2"/><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M7 7.5h.01M7 16.5h.01"/>'),
  globe: path('<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>'),
  shield: path('<path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"/>'),
  wrench: path('<path d="M14.7 6.3a4 4 0 0 0-5.4 5.4L3 18l3 3 6.3-6.3a4 4 0 0 0 5.4-5.4l-2.5 2.5-2.5-.5-.5-2.5z"/>'),
  arrowRight: path('<path d="M5 12h14M13 6l6 6-6 6"/>'),
  swap: path('<path d="M4 8h14l-3-3M20 16H6l3 3"/>'),
  block: path('<circle cx="12" cy="12" r="9"/><path d="M5.6 5.6l12.8 12.8"/>'),
  up: path('<path d="M12 19V5M6 11l6-6 6 6"/>'),
  down: path('<path d="M12 5v14M6 13l6 6 6-6"/>'),
  more: path('<circle cx="5" cy="12" r="1.4"/><circle cx="12" cy="12" r="1.4"/><circle cx="19" cy="12" r="1.4"/>'),
  download: path('<path d="M12 4v11M7 10l5 5 5-5M5 20h14"/>'),
  file: path('<path d="M6 3h8l4 4v14H6z"/><path d="M14 3v4h4"/>'),
  info: path('<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>'),
};

// --- builders --------------------------------------------------------------------------------
/** Page header with a back button (pushed pages) and optional trailing HTML. */
export function subHeader(title, trailing = "") {
  return `<div class="sub-head">
    <button class="back-btn" data-back aria-label="${esc(t("back"))}">${icons.back}</button>
    <h1 class="title">${esc(title)}</h1>
    <div class="trail">${trailing}</div>
  </div>`;
}

/** A tab's header (Mac `PageHeader`): big title, optional trailing controls. */
export function pageTitle(title, trailing = "") {
  return `<div class="page-header row-head"><h1 class="title">${esc(title)}</h1>${trailing ? `<div class="trail">${trailing}</div>` : ""}</div>`;
}

export const sectionTitle = text => `<div class="section-title">${esc(text)}</div>`;

/** A switch row bound to a core setting (`data-setting`). */
export function toggleRow(key, title, hint = "", fallback = false, extra = "") {
  const on = Boolean(setting(key, fallback));
  return `<label class="row toggle-row">
    <div class="label-wrap"><div class="label">${esc(title)}</div>${hint ? `<div class="hint">${esc(hint)}</div>` : ""}</div>
    <input type="checkbox" class="switch" data-setting="${esc(key)}" ${on ? "checked" : ""} ${extra}>
  </label>`;
}

/** A switch row with its own id (not a core setting). */
export function switchRow(id, title, hint, on, disabled = false) {
  return `<label class="row toggle-row ${disabled ? "disabled" : ""}">
    <div class="label-wrap"><div class="label">${esc(title)}</div>${hint ? `<div class="hint">${esc(hint)}</div>` : ""}</div>
    <input type="checkbox" class="switch" id="${esc(id)}" ${on ? "checked" : ""} ${disabled ? "disabled" : ""}>
  </label>`;
}

export function selectEl(id, value, options, attrs = "") {
  return `<select id="${esc(id)}" ${attrs}>${options.map(([v, label]) => `<option value="${esc(v)}" ${String(v) === String(value) ? "selected" : ""}>${esc(label)}</option>`).join("")}</select>`;
}

/** A select row bound to a core setting (`data-setting-select`). */
export function selectRow(key, title, options, fallback, icon = "") {
  return softSelectRow(`sel-${key}`, title, setting(key, fallback), options, icon, `data-setting-select="${esc(key)}"`);
}

/** Mac `SettingsSelectRow`: small label above a full-width field-style dropdown with an icon. */
export function softSelectRow(id, title, value, options, icon = "", attrs = "") {
  return `<div class="row select-row"><div class="select-label">${esc(title)}</div>
    <div class="soft-select ${icon ? "has-icon" : ""}">${icon ? `<span class="ss-icon">${icon}</span>` : ""}${selectEl(id, value, options, attrs)}<span class="ss-chev">${icons.chevronDown}</span></div></div>`;
}

export function navRow(page, title, icon, value = "", params = null) {
  return `<button class="row nav-row" data-push="${esc(page)}" ${params ? `data-params='${esc(JSON.stringify(params))}'` : ""}>
    <span class="row-icon">${icon}</span>
    <div class="label">${esc(title)}</div>
    ${value ? `<div class="value">${esc(value)}</div>` : ""}
    <span class="chev">${icons.chevron}</span>
  </button>`;
}

export function field(id, label, value, { placeholder = "", latin = true, multiline = false, hint = "", type = "text", rows = 3 } = {}) {
  const dir = latin ? 'dir="ltr"' : "";
  const input = multiline
    ? `<textarea id="${esc(id)}" rows="${rows}" placeholder="${esc(placeholder)}" spellcheck="false" ${dir}>${esc(value)}</textarea>`
    : `<input id="${esc(id)}" type="${type}" value="${esc(value)}" placeholder="${esc(placeholder)}" spellcheck="false" autocomplete="off" ${dir}>`;
  return `<label class="field"><span class="field-label">${esc(label)}</span>${input}${hint ? `<span class="hint">${esc(hint)}</span>` : ""}</label>`;
}

/** Wires the generic controls of a freshly rendered page. */
export function bindCommon(root = $page) {
  root.querySelectorAll("[data-back]").forEach(b => { b.onclick = () => pop(); });
  root.querySelectorAll("[data-push]").forEach(b => {
    b.onclick = () => push(b.dataset.push, b.dataset.params ? JSON.parse(b.dataset.params) : {});
  });
  root.querySelectorAll("input[data-setting]").forEach(input => {
    input.onchange = () => setSetting(input.dataset.setting, input.checked);
  });
  root.querySelectorAll("select[data-setting-select]").forEach(sel => {
    sel.onchange = () => setSetting(sel.dataset.settingSelect, sel.value);
  });
}

// --- sheets (modal dialogs in the app's style; replace window.prompt / confirm) ------------------
const $sheet = document.getElementById("sheet");

/**
 * Shows a sheet. `fields`: [{id, label, value, placeholder, secure, multiline, latin}];
 * `actions`: [{id, label, primary, danger}]. Resolves to {action, values} or null when dismissed.
 * `onReady(root)` wires custom controls in `body`; they call `root.close({action})`.
 */
export function sheet({ title, subtitle = "", fields = [], actions = [], body = "", stack = false, onReady = null }) {
  return new Promise(resolve => {
    const fieldHtml = fields.map(f => f.secure
      ? `<label class="field"><span class="field-label">${esc(f.label || "")}</span><input id="sf-${esc(f.id)}" type="password" value="${esc(f.value || "")}" placeholder="${esc(f.placeholder || "")}" dir="ltr"></label>`
      : field(`sf-${f.id}`, f.label || "", f.value || "", f)).join("");
    $sheet.innerHTML = `<div class="sheet-backdrop" data-dismiss></div>
      <div class="sheet-card" role="dialog" aria-modal="true">
        <div class="sheet-head"><div><div class="sheet-title">${esc(title)}</div>${subtitle ? `<div class="sheet-sub">${esc(subtitle)}</div>` : ""}</div>
          <button class="icon-btn" data-dismiss aria-label="${esc(t("cancel"))}">${icons.x}</button></div>
        ${body}${fieldHtml}
        <div class="sheet-actions ${stack ? "stack" : ""}">${actions.map(a => `<button class="btn ${a.primary ? "primary" : ""} ${a.danger ? "danger" : ""} ${a.quiet ? "quiet" : ""}" data-action="${esc(a.id)}">${esc(a.label)}</button>`).join("")}</div>
      </div>`;
    $sheet.hidden = false;
    const close = result => {
      $sheet.hidden = true;
      $sheet.innerHTML = "";
      document.removeEventListener("keydown", onKey, true);
      resolve(result);
    };
    const values = () => Object.fromEntries(fields.map(f => [f.id, $sheet.querySelector(`#sf-${CSS.escape(f.id)}`)?.value ?? ""]));
    const onKey = e => {
      if (e.key === "Escape") { e.preventDefault(); close(null); }
      if (e.key === "Enter" && e.target.tagName === "INPUT") {
        const primary = actions.find(a => a.primary);
        if (primary) { e.preventDefault(); close({ action: primary.id, values: values() }); }
      }
    };
    document.addEventListener("keydown", onKey, true);
    $sheet.querySelectorAll("[data-dismiss]").forEach(el => { el.onclick = () => close(null); });
    $sheet.querySelectorAll("[data-action]").forEach(el => { el.onclick = () => close({ action: el.dataset.action, values: values() }); });
    // `onReady(root)`: wire custom controls in `body`; `root.close({action})` resolves the sheet.
    if (onReady) { $sheet.close = close; onReady($sheet); }
    const first = $sheet.querySelector("input, textarea");
    if (first) first.focus(); else $sheet.querySelector("[data-action]")?.focus();
  });
}

export async function confirmSheet(title, text, okLabel, danger = false) {
  const r = await sheet({ title, subtitle: text, actions: [{ id: "cancel", label: t("cancel"), quiet: true }, { id: "ok", label: okLabel, primary: !danger, danger }] });
  return r?.action === "ok";
}

export async function askText(title, { subtitle = "", label = "", value = "", placeholder = "", secure = false, okLabel } = {}) {
  const r = await sheet({ title, subtitle, fields: [{ id: "v", label, value, placeholder, secure, latin: secure }], actions: [{ id: "cancel", label: t("cancel"), quiet: true }, { id: "ok", label: okLabel || t("save"), primary: true }] });
  return r?.action === "ok" ? r.values.v : null;
}

export async function chooseSheet(title, options) {
  const r = await sheet({ title, stack: true, actions: [...options.map(([id, label]) => ({ id, label })), { id: "", label: t("cancel"), quiet: true }] });
  return r?.action || null;
}
