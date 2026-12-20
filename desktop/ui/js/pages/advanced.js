// Advanced, Network, Speed-test, Geo assets and Xray advanced pages. Mac: Settings/AdvancedSettingsView,
// NetworkSettingsView, SpeedTestSettingsView, GeoAssetsView, XrayAdvancedView; Android: AdvancedScreen,
// NetworkScreen, SpeedSettingsScreen, GeoScreen, XrayAdvancedScreen.
//
// Left out on Windows / Linux (macOS Network Extension or iCloud only): include all networks / APNs /
// cellular services, Xray as TUN, the extension memory limit, "reset tunnel", iCloud sync and the
// persistent LaunchDaemon tunnel. The desktop has local SOCKS / HTTP listeners like the Mac, so the
// inbound and LAN-sharing settings are kept (Android hides them).
import { rpc, native, inTauri, registerMock } from "../rpc.js";
import { t } from "../i18n.js";
import {
  app, $page, esc, icons, toast, setting, settings, mergeState, refreshState, render, setSetting, push, pop,
  subHeader, sectionTitle, toggleRow, switchRow, selectRow, selectEl, navRow, field, bindCommon, sheet,
  confirmSheet, chooseSheet,
} from "../core.js";

const svg = d => `<svg viewBox="0 0 24 24" aria-hidden="true">${d}</svg>`;
export const advancedIcons = {
  sliders: svg('<path d="M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0"/><circle cx="16" cy="6" r="2"/><circle cx="10" cy="12" r="2"/><circle cx="18" cy="18" r="2"/>'),
  antenna: svg('<path d="M12 12v9"/><circle cx="12" cy="10" r="2"/><path d="M7.8 5.8a6 6 0 0 0 0 8.4M16.2 5.8a6 6 0 0 1 0 8.4"/>'),
  map: svg('<path d="M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2z"/><path d="M9 4v14M15 6v14"/>'),
  layers: svg('<path d="M12 3l9 5-9 5-9-5z"/><path d="M3 13l9 5 9-5"/>'),
  noise: svg('<path d="M3 12h2l2-5 3 10 3-14 3 12 2-3h3"/>'),
};

const num = (key, fallback) => String(setting(key, fallback) ?? fallback);
const onPage = page => app.stack.at(-1)?.page === page;
const value = id => document.getElementById(id)?.value ?? "";

/** Saves positive integers from fields; toasts `failed` when one is not a number (Android `saveInts`). */
async function saveInts(pairs) {
  const values = {};
  for (const [key, id, min = 1] of pairs) {
    const n = Number(String(value(id)).trim());
    if (!Number.isInteger(n) || n < min) { toast(t("failed"), "warning"); return false; }
    values[key] = n;
  }
  const reply = await rpc("set_many", { values });
  if (!reply.ok) { toast(reply.error, "error"); return false; }
  mergeState(reply);
  toast(t("saved"));
  await refreshState();
  return true;
}

async function saveStrings(pairs) {
  const values = Object.fromEntries(pairs.map(([key, id]) => [key, String(value(id)).trim()]));
  const reply = await rpc("set_many", { values });
  if (!reply.ok) return toast(reply.error, "error");
  toast(t("saved"));
  await refreshState();
}

function statusTile(icon, title, text, tint) {
  return `<div class="adv-tile" style="--tint:${tint}"><span class="adv-tile-icon">${icon}</span>
    <span class="adv-tile-title">${esc(title)}</span><span class="adv-tile-value">${esc(text)}</span></div>`;
}

// --- Advanced --------------------------------------------------------------------------------
export function renderAdvanced() {
  const s = settings();
  const demandOn = Boolean(s.on_demand);
  const rules = String(s.on_demand_text || "").split("\n").filter(l => l.trim()).length;
  const lan = Boolean(s.lan_sharing);
  const muxOn = Boolean(s.mux_enabled);
  const fakeOn = Boolean(s.fake_dns);
  const tint = demandOn || lan || muxOn || fakeOn ? "var(--cyan)" : "var(--muted)";
  $page.innerHTML = `
    ${subHeader(t("advancedTitle"))}
    <div class="card hero">
      <div class="hero-icon adv-hero" style="--tint:${tint}">${advancedIcons.sliders}</div>
      <div class="hero-text"><div class="hero-title">${esc(t("advancedTitle"))}</div><div class="caption">${esc(t("advancedHint"))}</div></div>
    </div>
    <div class="adv-tiles">
      ${statusTile(advancedIcons.antenna, t("lanSharing"), lan ? t("proxyActive") : t("diagNone"), lan ? "var(--green)" : "var(--muted)")}
      ${statusTile(icons.radar, t("demand"), demandOn ? String(rules) : t("diagNone"), demandOn ? "var(--cyan)" : "var(--muted)")}
      ${statusTile(icons.server, t("fake"), fakeOn ? t("enabled") : t("diagNone"), fakeOn ? "var(--speed-up)" : "var(--muted)")}
    </div>
    ${sectionTitle(t("proxyShareTitle"))}
    <div class="card">
      <p class="caption adv-desc">${esc(t("proxyShareDesc"))}</p>
      ${toggleRow("lan_sharing", t("lanSharing"), "", false)}
      ${navRow("network_settings", t("inbounds"), advancedIcons.antenna, `${num("socks_port", 10808)} · ${num("http_port", 10807)}`)}
    </div>
    ${sectionTitle(t("onDemandTitle"))}
    <div class="card">
      <p class="caption adv-desc">${esc(t("onDemandDesc"))}</p>
      ${toggleRow("on_demand", t("demand"), t("onDemandEmpty"), false)}
      ${navRow("on_demand", t("onDemandRules"), icons.radar, rules ? String(rules) : t("diagNone"))}
    </div>
    ${sectionTitle(t("tunnelTitle"))}
    <div class="card">
      ${toggleRow("enforce_routes", t("enforceRoutes"), t("enforceRoutesHint"), false)}
      ${toggleRow("include_local", t("includeLocal"), t("includeLocalHint"), false)}
    </div>
    ${sectionTitle(t("connectionSection"))}
    <div class="card">
      ${toggleRow("fake_dns", t("fake"), t("fakeHint"), false)}
      ${toggleRow("kill_switch", t("kill"), t("killHint"), false)}
    </div>
    ${sectionTitle(t("coreSection"))}
    <div class="card">
      ${toggleRow("mux_enabled", "Mux", t("muxHint"), false)}
      ${muxOn ? `<div class="pad adv-inline">${field("advMux", t("muxConcurrency"), num("mux_concurrency", 8), { type: "number", placeholder: "8" })}
        <button class="btn primary" id="advMuxSave">${icons.check}<span>${esc(t("save"))}</span></button></div>` : ""}
      ${selectRow("xhttp_optimization", t("xhttpOpt"), [["none", t("xhttpNone")], ["normal", t("xhttpNormal")], ["aggressive", t("xhttpAggressive")]], "none")}
      <p class="caption adv-desc tail">${esc(t("xhttpHint"))}</p>
      ${navRow("xray_advanced", t("xrayAdvanced"), advancedIcons.sliders)}
    </div>`;
  bindCommon();
  const mux = document.getElementById("advMuxSave");
  if (mux) mux.onclick = () => saveInts([["mux_concurrency", "advMux"]]);
}

// --- Network (inbounds, MTU optimizer, tunnel options) ----------------------------------------
const net = { ifaces: null, optimizing: false };

async function loadIfaces() {
  const reply = await rpc("diagnostics");
  const rows = reply.ok ? (reply.data?.iface_rows || []).map(r => r.name).filter(Boolean) : [];
  net.ifaces = rows.length ? rows : (reply.data?.ifaces || []);
  if (onPage("network_settings")) render();
}

export function renderNetwork() {
  const ifaces = net.ifaces || [];
  const lanIface = setting("lan_iface", "");
  const ifaceOptions = [["", t("sortDefault")], ...ifaces.map(n => [n, n])];
  if (lanIface && !ifaces.includes(lanIface)) ifaceOptions.push([lanIface, lanIface]);
  $page.innerHTML = `
    ${subHeader(t("networkSection"))}
    ${sectionTitle(t("inbounds"))}
    <div class="card">
      ${toggleRow("socks_enabled", t("socksEnabled"), "", true)}
      ${toggleRow("http_enabled", t("httpEnabled"), "", true)}
      ${toggleRow("lan_sharing", t("lanSharing"), "", false)}
      <div class="row"><div class="label">${esc(t("lanIface"))}</div>${selectEl("netLanIface", lanIface, ifaceOptions)}</div>
      <div class="pad">
        <div class="field-trio">
          ${field("netSocks", t("socksPort"), num("socks_port", 10808), { type: "number", placeholder: "10808" })}
          ${field("netHttp", t("httpPort"), num("http_port", 10807), { type: "number", placeholder: "10807" })}
          ${field("netClash", t("clashPort"), num("clash_port", 9097), { type: "number", placeholder: "9097" })}
        </div>
        <button class="btn primary wide" id="netPortsSave">${icons.check}<span>${esc(t("save"))}</span></button>
      </div>
    </div>
    ${sectionTitle(t("mtuOptimizer"))}
    <div class="card">
      <div class="pad adv-inline">${field("netMtu", "MTU", num("mtu", 1500), { type: "number", placeholder: "1500" })}
        <button class="btn primary" id="netMtuSave">${icons.check}<span>${esc(t("save"))}</span></button></div>
      ${toggleRow("mtu_optimize_on_connect", t("mtuOptimizeOnConnect"), "", false)}
      <div class="row"><div class="label">${esc(t("mtuLastResult"))}</div><div class="value" dir="ltr">${esc(num("mtu_last_result", 0))}</div></div>
      <div class="pad">
        <p class="caption adv-gap">${esc(t("tunMtuProbe"))}</p>
        <button class="btn primary wide" id="netMtuRun" ${net.optimizing ? "disabled" : ""}>${icons.gauge}<span>${esc(net.optimizing ? `${t("runMtuOptimize")}…` : t("runMtuOptimize"))}</span></button>
        ${net.optimizing ? `<div class="progress-bar"><span></span></div>` : ""}
      </div>
    </div>
    ${sectionTitle(t("mtuBounds"))}
    <div class="card">
      ${toggleRow("mtu_optimize", t("mtuOptimize"), "", false)}
      ${toggleRow("mtu_save_log", t("mtuSaveLog"), "", false)}
      <div class="pad">
        <div class="field-pair">
          ${field("netMinUp", t("minUploadMtu"), num("min_upload_mtu", 38), { type: "number" })}
          ${field("netMaxUp", t("maxUploadMtu"), num("max_upload_mtu", 150), { type: "number" })}
        </div>
        <div class="field-pair">
          ${field("netMinDown", t("minDownloadMtu"), num("min_download_mtu", 100), { type: "number" })}
          ${field("netMaxDown", t("maxDownloadMtu"), num("max_download_mtu", 500), { type: "number" })}
        </div>
        <div class="field-trio">
          ${field("netPar", t("mtuParallelism"), num("mtu_test_parallelism", 16), { type: "number" })}
          ${field("netRetries", t("mtuRetries"), num("mtu_test_retries", 2), { type: "number" })}
          ${field("netTimeout", t("mtuTimeout"), num("mtu_test_timeout", 2), { type: "number" })}
        </div>
        <button class="btn primary wide" id="netBoundsSave">${icons.check}<span>${esc(t("save"))}</span></button>
      </div>
    </div>
    ${sectionTitle(t("tunnelOptions"))}
    <div class="card">
      ${toggleRow("enforce_routes", t("enforceRoutes"), "", false)}
      ${toggleRow("include_local", t("includeLocal"), "", false)}
      ${selectRow("xhttp_optimization", t("xhttpOpt"), [["none", t("xhttpNone")], ["normal", t("xhttpNormal")], ["aggressive", t("xhttpAggressive")]], "none")}
      ${toggleRow("logging_enabled", t("loggingEnabled"), "", true)}
    </div>`;
  bindCommon();
  document.getElementById("netLanIface").onchange = e => setSetting("lan_iface", e.target.value);
  document.getElementById("netPortsSave").onclick = () => saveInts([["socks_port", "netSocks"], ["http_port", "netHttp"], ["clash_port", "netClash"]]);
  document.getElementById("netMtuSave").onclick = () => saveInts([["mtu", "netMtu", 576]]);
  document.getElementById("netBoundsSave").onclick = () => saveInts([
    ["min_upload_mtu", "netMinUp"], ["max_upload_mtu", "netMaxUp"], ["min_download_mtu", "netMinDown"], ["max_download_mtu", "netMaxDown"],
    ["mtu_test_parallelism", "netPar"], ["mtu_test_retries", "netRetries", 0], ["mtu_test_timeout", "netTimeout"],
  ]);
  document.getElementById("netMtuRun").onclick = runMtuOptimizer;
  if (!net.ifaces) { net.ifaces = []; loadIfaces(); }
}

/** `optimize_mtu` runs outside the core lock (several requests to `speed_endpoint`). */
async function runMtuOptimizer() {
  if (net.optimizing) return;
  net.optimizing = true;
  render({ force: true });
  const reply = await rpc("optimize_mtu");
  net.optimizing = false;
  if (!reply.ok) toast(reply.error || t("failed"), "error");
  else toast(`${t("mtuLastResult")}: ${reply.data?.result?.mtu ?? 0}`);
  await refreshState();
  if (onPage("network_settings")) render({ force: true });
}

// --- Speed-test settings ---------------------------------------------------------------------
const SPEED_DEFAULT_URL = "https://www.gstatic.com/generate_204";

export function renderSpeedSettings() {
  const mode = setting("speed_mode", "http");
  const conc = Number(setting("speed_concurrency", 2)) || 2;
  const modes = [["http", t("speedModeHttp"), t("speedModeHttpDesc")], ["tcp", t("speedModeTcp"), t("speedModeTcpDesc")], ["icmp", t("speedModeIcmp"), t("speedModeIcmpDesc")]];
  $page.innerHTML = `
    ${subHeader(t("speedTestSettings"))}
    <div class="adv-tiles">
      ${statusTile(icons.gauge, t("speedTestMethod"), modes.find(m => m[0] === mode)?.[1] || mode, "var(--accent)")}
      ${statusTile(icons.swap, t("speedConcurrency"), String(conc), "var(--speed-up)")}
      ${statusTile(icons.refresh, t("speedTimeout"), `${num("speed_timeout", 8)} s`, "var(--cyan)")}
    </div>
    ${sectionTitle(t("speedTestMethod"))}
    <div class="card">
      ${modes.map(([id, title, desc]) => `<button class="row nav-row adv-choice ${mode === id ? "on" : ""}" data-mode="${id}">
        <span class="radio"></span><span class="label-wrap"><span class="label">${esc(title)}</span><span class="hint">${esc(desc)}</span></span></button>`).join("")}
    </div>
    ${sectionTitle(t("speedConcurrency"))}
    <div class="card pad">
      <p class="caption adv-gap">${esc(t("speedConcurrencyHint"))}</p>
      <div class="adv-chips">${[1, 2, 4, 8].map(n => `<button class="chip-btn ${conc === n ? "on" : ""}" data-conc="${n}">${n}</button>`).join("")}</div>
      <div class="adv-inline">${field("spConc", t("speedCustom"), String(conc), { type: "number", placeholder: "2" })}
        <button class="btn primary" id="spConcSave">${icons.check}<span>${esc(t("save"))}</span></button></div>
    </div>
    ${sectionTitle(t("speedTimeout"))}
    <div class="card pad">
      <p class="caption adv-gap">${esc(t("speedTimeoutHint"))}</p>
      <div class="adv-inline">${field("spTimeout", t("speedTimeout"), num("speed_timeout", 8), { type: "number", placeholder: "8" })}
        <button class="btn primary" id="spTimeoutSave">${icons.check}<span>${esc(t("save"))}</span></button></div>
    </div>
    ${sectionTitle(t("speedEndpoint"))}
    <div class="card pad">
      ${field("spEndpoint", t("speedEndpoint"), setting("speed_endpoint", SPEED_DEFAULT_URL), { placeholder: SPEED_DEFAULT_URL, hint: t("speedEndpointHint") })}
      ${field("spProbe", t("probeUrl"), setting("probe_url", SPEED_DEFAULT_URL), { placeholder: SPEED_DEFAULT_URL })}
      <div class="btn-grid">
        <button class="btn" id="spReset">${icons.refresh}<span>${esc(t("speedResetDefault"))}</span></button>
        <button class="btn primary" id="spUrlSave">${icons.check}<span>${esc(t("save"))}</span></button>
      </div>
    </div>`;
  bindCommon();
  $page.querySelectorAll("[data-mode]").forEach(b => { b.onclick = () => setSetting("speed_mode", b.dataset.mode); });
  $page.querySelectorAll("[data-conc]").forEach(b => { b.onclick = () => setSetting("speed_concurrency", Number(b.dataset.conc)); });
  document.getElementById("spConcSave").onclick = () => saveInts([["speed_concurrency", "spConc"]]);
  document.getElementById("spTimeoutSave").onclick = () => saveInts([["speed_timeout", "spTimeout"]]);
  document.getElementById("spUrlSave").onclick = () => saveStrings([["speed_endpoint", "spEndpoint"], ["probe_url", "spProbe"]]);
  document.getElementById("spReset").onclick = async () => {
    await rpc("set_many", { values: { speed_endpoint: SPEED_DEFAULT_URL, probe_url: SPEED_DEFAULT_URL } });
    toast(t("saved"));
    await refreshState();
    render({ force: true });
  };
}

// --- Geo assets ------------------------------------------------------------------------------
const geo = { busy: new Set(), showRuleSets: false };
const isRuleSet = a => a.kind === "srs" || String(a.name || "").endsWith(".srs");

function formatSize(bytes) {
  const b = Number(bytes) || 0;
  if (b < 1024) return `${b} B`;
  if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} KB`;
  return `${(b / 1024 / 1024).toFixed(1)} MB`;
}

function geoRow(a) {
  const name = a.name || "";
  const busy = geo.busy.has(name) || geo.busy.has("all");
  const when = Number(a.updated_at) ? new Date(Number(a.updated_at) * 1000).toLocaleDateString() : "";
  const meta = a.exists === false ? t("missingAsset") : [formatSize(a.size), when].filter(Boolean).join(" · ");
  return `<div class="row geo-row" data-geo="${esc(name)}">
    <span class="row-icon ${a.exists === false ? "off" : ""}">${isRuleSet(a) ? advancedIcons.layers : advancedIcons.map}</span>
    <span class="info"><span class="pname" dir="ltr">${esc(name)}</span><span class="meta">${esc(meta)}</span></span>
    ${busy ? `<span class="spinner"></span>` : `<button class="chip-btn" data-geo-act="update">${esc(t("updateAsset"))}</button>`}
    ${a.builtin ? "" : `<button class="icon-btn" data-geo-act="delete" aria-label="${esc(t("delete"))}">${icons.trash}</button>`}
  </div>`;
}

export function renderGeo() {
  const assets = app.state?.geo_assets || [];
  const primary = assets.filter(a => !isRuleSet(a));
  const ruleSets = assets.filter(isRuleSet);
  const auto = Boolean(setting("geo_auto_update", setting("auto_update", false)));
  $page.innerHTML = `
    ${subHeader(t("geoAssets"), `
      <button class="icon-btn round" id="geoFile" title="${esc(t("importFromFile"))}" aria-label="${esc(t("importFromFile"))}">${icons.folder}</button>
      <button class="icon-btn round" id="geoMenu" title="${esc(t("more"))}" aria-label="${esc(t("more"))}">${icons.plus}</button>`)}
    ${geo.busy.has("all") ? `<div class="progress-bar"><span></span></div>` : ""}
    ${sectionTitle(t("geoAutoUpdate"))}
    <div class="card">
      ${switchRow("geoAuto", t("geoAutoUpdate"), "", auto)}
      <div class="pad adv-inline">${field("geoInterval", t("geoAutoInterval"), num("geo_auto_interval_hours", 24), { type: "number", placeholder: "24" })}
        <button class="btn primary" id="geoIntervalSave">${icons.check}<span>${esc(t("save"))}</span></button></div>
    </div>
    ${sectionTitle(t("geoFilesSource"))}
    <div class="card pad">
      ${field("geoSite", t("geositeSource"), setting("geo_files_source", ""), { placeholder: "v2fly/domain-list-community" })}
      ${field("geoIp", t("geoipSource"), setting("geoip_source", ""), { placeholder: "v2fly/geoip" })}
      <button class="btn primary wide" id="geoSourceSave">${icons.check}<span>${esc(t("save"))}</span></button>
    </div>
    ${sectionTitle(t("assetsSection"))}
    <div class="card">${primary.length ? primary.map(geoRow).join("") : `<div class="row empty-row"><span class="caption">${esc(t("empty"))}</span></div>`}</div>
    <div class="adv-section-head">${sectionTitle(t("ruleSetsSection"))}
      <button class="chip-btn ${geo.showRuleSets ? "on" : ""}" id="geoToggleRules">${esc(t(geo.showRuleSets ? "hide" : "show"))} · ${ruleSets.length}</button></div>
    ${geo.showRuleSets ? `<div class="card">${ruleSets.length ? ruleSets.map(geoRow).join("") : `<div class="row empty-row"><span class="caption">${esc(t("empty"))}</span></div>`}</div>` : ""}`;
  bindCommon();
  document.getElementById("geoAuto").onchange = async e => {
    await rpc("set_many", { values: { geo_auto_update: e.target.checked, auto_update: e.target.checked } });
    await refreshState();
  };
  document.getElementById("geoIntervalSave").onclick = () => saveInts([["geo_auto_interval_hours", "geoInterval"]]);
  document.getElementById("geoSourceSave").onclick = () => saveStrings([["geo_files_source", "geoSite"], ["geoip_source", "geoIp"]]);
  document.getElementById("geoToggleRules").onclick = () => { geo.showRuleSets = !geo.showRuleSets; render({ force: true }); };
  document.getElementById("geoFile").onclick = importGeoFile;
  document.getElementById("geoMenu").onclick = async () => {
    const pick = await chooseSheet(t("geoAssets"), [["file", t("importFromFile")], ["url", t("importFromUrl")], ["all", t("updateAll")]]);
    if (pick === "file") importGeoFile();
    if (pick === "url") addGeoUrl();
    if (pick === "all") updateGeo(null);
  };
  $page.querySelectorAll("[data-geo-act]").forEach(b => {
    const name = b.closest("[data-geo]").dataset.geo;
    b.onclick = async () => {
      if (b.dataset.geoAct === "update") return updateGeo(name);
      if (!await confirmSheet(t("delete"), name, t("delete"), true)) return;
      const reply = await rpc("delete_geo_asset", { name });
      if (!reply.ok) toast(reply.error, "error");
      await refreshState();
    };
  });
}

/** Rows download side by side like on the Mac; only the same row (or a running Update all) waits. */
async function updateGeo(name) {
  const key = name || "all";
  if (geo.busy.has(key) || geo.busy.has("all")) return;
  geo.busy.add(key);
  render({ force: true });
  const reply = name ? await rpc("update_geo_asset", { name }) : await rpc("update_all_geo_assets");
  geo.busy.delete(key);
  if (!reply.ok) toast(reply.error || t("failed"), "error"); else toast(t("saved"));
  await refreshState();
}

async function importGeoFile() {
  let path = null;
  if (inTauri) {
    try { path = await native("pick_file", { kind: "geo" }); } catch (err) { return toast(err.message, "error"); }
  } else {
    return toast(t("importFromFile"), "warning"); // no file paths in a plain browser
  }
  if (!path) return;
  const reply = await rpc("import_geo_asset_file", { path });
  if (!reply.ok) toast(reply.error, "error"); else toast(t("imported"));
  await refreshState();
}

async function addGeoUrl() {
  const r = await sheet({
    title: t("importFromUrl"),
    fields: [{ id: "name", label: t("assetName"), placeholder: "geosite-custom.dat" }, { id: "url", label: t("assetUrl"), placeholder: "https://example.com/geosite.dat" }],
    actions: [{ id: "cancel", label: t("cancel"), quiet: true }, { id: "ok", label: t("save"), primary: true }],
  });
  if (r?.action !== "ok") return;
  geo.busy.add(r.values.name.trim());
  render({ force: true });
  const reply = await rpc("add_geo_asset", { name: r.values.name.trim(), url: r.values.url.trim() });
  geo.busy.delete(r.values.name.trim());
  if (!reply.ok) toast(reply.error, "error"); else toast(t("imported"));
  await refreshState();
}

// --- Xray advanced ---------------------------------------------------------------------------
let noiseDraft = null; // [{type, packet, delay, apply_to}] while the page is open

function noiseRows() {
  if (!noiseDraft) noiseDraft = (setting("xray_noises", []) || []).map(r => ({ type: r.type || "rand", packet: r.packet || "", delay: r.delay || "", apply_to: r.apply_to || "ip" }));
  return noiseDraft;
}
const cleanNoises = () => noiseRows().map(r => ({ type: r.type, packet: String(r.packet).trim(), delay: String(r.delay).trim(), apply_to: r.apply_to })).filter(r => r.packet);

export function resetAdvancedDrafts() { noiseDraft = null; }

export function renderXrayAdvanced() {
  const s = settings();
  const noises = noiseRows();
  const balancers = s.xray_balancers || [];
  $page.innerHTML = `
    ${subHeader(t("xrayAdvanced"))}
    ${sectionTitle(t("xrayNoise"))}
    <div class="card">
      ${switchRow("xrNoiseOn", t("xrayNoise"), t("xrayNoiseInfo"), Boolean(s.xray_noise_enabled))}
      ${noises.map((r, i) => `<div class="pad noise-row" data-noise="${i}">
        <div class="field-pair">
          <label class="field"><span class="field-label">${esc(t("noiseType"))}</span>${selectEl(`nzType${i}`, r.type, [["rand", "rand"], ["str", "str"], ["hex", "hex"], ["base64", "base64"]], 'class="wide" data-k="type"')}</label>
          <label class="field"><span class="field-label">${esc(t("noiseApplyTo"))}</span>${selectEl(`nzApply${i}`, r.apply_to, [["ip", "IPv4 + IPv6"], ["ipv4", "IPv4"], ["ipv6", "IPv6"]], 'class="wide" data-k="apply_to"')}</label>
        </div>
        <div class="field-pair">
          ${field(`nzPacket${i}`, t("noisePacket"), r.packet, { placeholder: "10-20" })}
          ${field(`nzDelay${i}`, t("noiseDelay"), r.delay, { placeholder: "10-16" })}
        </div>
        <button class="btn small danger" data-noise-del="${i}">${icons.trash}<span>${esc(t("delete"))}</span></button>
      </div>`).join("")}
      <div class="pad btn-grid adv-flat">
        <button class="btn" id="xrNoiseAdd">${icons.plus}<span>${esc(t("addNoise"))}</span></button>
        <button class="btn primary" id="xrNoiseSave">${icons.check}<span>${esc(t("save"))}</span></button>
      </div>
    </div>
    ${sectionTitle(t("xrayPolicy"))}
    <div class="card">
      <div class="pad">
        <div class="field-trio">
          ${field("xrLevel", t("policyLevel"), num("xray_policy_level", 0), { type: "number", placeholder: "0" })}
          ${field("xrUp", t("policyUplinkOnly"), num("xray_policy_uplink_only", 0), { type: "number", placeholder: "0" })}
          ${field("xrDown", t("policyDownlinkOnly"), num("xray_policy_downlink_only", 0), { type: "number", placeholder: "0" })}
        </div>
      </div>
      ${toggleRow("xray_policy_stats_user_uplink", t("policyStatsUplink"), "", false)}
      ${toggleRow("xray_policy_stats_user_downlink", t("policyStatsDownlink"), "", false)}
    </div>
    ${sectionTitle(t("observatory"))}
    <div class="card">
      ${toggleRow("observatory_enabled", t("observatoryEnabled"), "", false)}
      ${toggleRow("burst_observatory", t("burstObservatory"), "", false)}
      <div class="pad">
        ${field("xrProbe", t("probeUrl"), setting("probe_url", SPEED_DEFAULT_URL), { placeholder: SPEED_DEFAULT_URL })}
        <div class="field-pair">
          ${field("xrProbeInt", t("probeInterval"), setting("probe_interval", ""), { placeholder: "1m" })}
          ${field("xrSmartInt", t("smartInterval"), setting("smart_interval", ""), { placeholder: "10m" })}
        </div>
        <button class="btn primary wide" id="xrSave">${icons.check}<span>${esc(t("save"))}</span></button>
      </div>
    </div>
    ${sectionTitle(t("xrayBalancer"))}
    <div class="card">
      ${balancers.length ? balancers.map((b, i) => `<button class="row nav-row" data-bal="${i}">
        <span class="row-icon ${b.enabled === false ? "off" : ""}">${icons.branch}</span>
        <span class="info"><span class="pname" dir="ltr">${esc(b.tag || "balancer")}</span>
          <span class="meta" dir="ltr">${esc([b.strategy, (b.selector || []).join(", ")].filter(Boolean).join(" · "))}${b.default ? ` · ${esc(t("balancerDefault"))}` : ""}</span></span>
        <span class="chev">${icons.chevron}</span></button>`).join("") : `<div class="row empty-row"><span class="caption">${esc(t("empty"))}</span></div>`}
      <div class="pad adv-flat"><button class="btn wide" id="xrBalAdd">${icons.plus}<span>${esc(t("addBalancer"))}</span></button></div>
    </div>`;
  bindCommon();
  const syncNoises = () => {
    noises.forEach((r, i) => {
      r.type = value(`nzType${i}`) || r.type;
      r.apply_to = value(`nzApply${i}`) || r.apply_to;
      r.packet = value(`nzPacket${i}`);
      r.delay = value(`nzDelay${i}`);
    });
  };
  $page.querySelectorAll(".noise-row input, .noise-row select").forEach(el => { el.oninput = syncNoises; el.onchange = syncNoises; });
  document.getElementById("xrNoiseOn").onchange = e => setSetting("xray_noise_enabled", e.target.checked);
  document.getElementById("xrNoiseAdd").onclick = () => { syncNoises(); noises.push({ type: "rand", packet: "10-20", delay: "10-16", apply_to: "ip" }); render({ force: true }); };
  $page.querySelectorAll("[data-noise-del]").forEach(b => { b.onclick = () => { syncNoises(); noises.splice(Number(b.dataset.noiseDel), 1); render({ force: true }); }; });
  document.getElementById("xrNoiseSave").onclick = async () => {
    syncNoises();
    const rows = cleanNoises();
    const reply = await rpc("set", { key: "xray_noises", value: rows });
    if (!reply.ok) return toast(reply.error, "error");
    noiseDraft = null;
    toast(t("saved"));
    await refreshState();
    render({ force: true });
  };
  document.getElementById("xrSave").onclick = async () => {
    syncNoises();
    const cur = settings();
    const reply = await rpc("save_xray_advanced", {
      xray_policy_level: Number(value("xrLevel")) || 0,
      xray_policy_uplink_only: Number(value("xrUp")) || 0,
      xray_policy_downlink_only: Number(value("xrDown")) || 0,
      xray_policy_stats_user_uplink: Boolean(cur.xray_policy_stats_user_uplink),
      xray_policy_stats_user_downlink: Boolean(cur.xray_policy_stats_user_downlink),
      observatory_enabled: Boolean(cur.observatory_enabled),
      burst_observatory: Boolean(cur.burst_observatory),
      probe_url: value("xrProbe").trim(),
      probe_interval: value("xrProbeInt").trim(),
      smart_interval: value("xrSmartInt").trim(),
      xray_noise_enabled: Boolean(cur.xray_noise_enabled),
      xray_noises: cleanNoises(),
    });
    if (!reply.ok) return toast(reply.error, "error");
    toast(t("saved"));
    await refreshState();
  };
  $page.querySelectorAll("[data-bal]").forEach(b => { b.onclick = () => push("xray_balancer", { index: Number(b.dataset.bal) }); });
  document.getElementById("xrBalAdd").onclick = () => push("xray_balancer", { index: -1 });
}

export function renderXrayBalancer(params) {
  const list = settings().xray_balancers || [];
  const row = list[params.index] || {};
  const isNew = !row.id;
  $page.innerHTML = `
    ${subHeader(t("editBalancer"))}
    <div class="card pad">
      ${field("blTag", t("balancerTag"), row.tag || "", { placeholder: "balancer" })}
      <label class="field"><span class="field-label">${esc(t("balancerStrategy"))}</span>${selectEl("blStrategy", row.strategy || "random", [["random", "random"], ["roundRobin", "roundRobin"], ["leastPing", "leastPing"]], 'class="wide"')}</label>
      ${field("blSelector", t("balancerSelector"), (row.selector || []).join(", ") || "proxy", { placeholder: "proxy" })}
      ${field("blDomains", t("balancerDomains"), (row.domains || []).join("\n"), { multiline: true, placeholder: "geosite:google" })}
      ${field("blIps", t("balancerIps"), (row.ips || []).join("\n"), { multiline: true, placeholder: "geoip:us" })}
      ${field("blNetworks", t("balancerNetworks"), row.networks || "tcp,udp", { placeholder: "tcp,udp" })}
    </div>
    <div class="card">
      ${switchRow("blEnabled", t("enabled"), "", row.enabled !== false)}
      ${switchRow("blDefault", t("balancerDefault"), "", Boolean(row.default))}
    </div>
    <button class="btn primary wide" id="blSave">${icons.check}<span>${esc(t("save"))}</span></button>
    ${isNew ? "" : `<button class="btn danger wide" id="blDelete">${icons.trash}<span>${esc(t("deleteRule"))}</span></button>`}`;
  bindCommon();
  const split = (text, re) => text.split(re).map(s => s.trim()).filter(Boolean);
  document.getElementById("blSave").onclick = async () => {
    const selector = split(value("blSelector"), /,/);
    const reply = await rpc("save_xray_balancer", {
      ...row,
      id: row.id || (crypto.randomUUID ? crypto.randomUUID() : `b${Date.now()}`),
      tag: value("blTag").trim(),
      strategy: value("blStrategy"),
      selector: selector.length ? selector : ["proxy"],
      domains: split(value("blDomains"), /\n/),
      ips: split(value("blIps"), /\n/),
      networks: value("blNetworks").trim(),
      enabled: document.getElementById("blEnabled").checked,
      default: document.getElementById("blDefault").checked,
    });
    if (!reply.ok) return toast(reply.error, "error");
    toast(t("saved"));
    await refreshState();
    pop();
  };
  const del = document.getElementById("blDelete");
  if (del) del.onclick = async () => {
    if (!await confirmSheet(t("deleteRule"), row.tag || "", t("delete"), true)) return;
    const reply = await rpc("delete_xray_balancer", { id: row.id });
    if (!reply.ok) return toast(reply.error, "error");
    await refreshState();
    pop();
  };
}

// --- Browser-preview mock answers --------------------------------------------------------------
registerMock((method, args, state) => {
  const ok = data => ({ ok: true, data });
  const s = state.settings;
  if (!state.geo_assets) {
    state.geo_assets = [
      { name: "geoip.dat", kind: "dat", builtin: true, primary: true, exists: true, size: 19_800_000, updated_at: 1765900000 },
      { name: "geosite.dat", kind: "dat", builtin: true, primary: true, exists: true, size: 6_200_000, updated_at: 1765900000 },
      { name: "geosite-ir.srs", kind: "srs", builtin: true, exists: false, size: 0 },
    ];
  }
  switch (method) {
    case "optimize_mtu": s.mtu = 1420; s.mtu_last_result = 1420; return ok({ result: { mtu: 1420, payload: 1300 }, state });
    case "add_geo_asset":
      if (!/^https?:\/\//.test(args.url || "")) return { ok: false, error: "asset url must be http or https" };
      state.geo_assets.push({ name: args.name, kind: args.name.endsWith(".srs") ? "srs" : "dat", builtin: false, exists: true, size: 4096, updated_at: Math.floor(Date.now() / 1000) });
      return ok(state);
    case "update_geo_asset": case "update_all_geo_assets": return ok(state);
    case "delete_geo_asset": state.geo_assets = state.geo_assets.filter(a => a.name !== args.name); return ok(state);
    case "import_geo_asset_file": return { ok: false, error: "file not found" };
    case "save_xray_advanced": Object.assign(s, args); return ok(state);
    case "save_xray_balancer": {
      const list = s.xray_balancers || (s.xray_balancers = []);
      const i = list.findIndex(b => b.id === args.id);
      if (i >= 0) list[i] = { ...args }; else list.push({ ...args });
      return ok(state);
    }
    case "delete_xray_balancer": s.xray_balancers = (s.xray_balancers || []).filter(b => b.id !== args.id); return ok(state);
    default: return undefined;
  }
});
