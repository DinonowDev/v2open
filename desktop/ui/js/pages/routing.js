// Settings → Routing (Mac: Settings/RoutingView.swift) and a simple route editor
// (Mac: RouteEditorView.swift; the desktop edits the matchers as plain lists instead of chips).
import { rpc, readClipboard, writeClipboard } from "../rpc.js";
import { t } from "../i18n.js";
import {
  app, $page, esc, icons, toast, setting, mutate, refreshState, render, push, pop, subHeader,
  sectionTitle, toggleRow, selectEl, field, bindCommon, sheet, askText, chooseSheet,
} from "../core.js";

const ui = { editing: false, frag: null, fragDirty: false };

const routes = () => (app.state?.routes || []).filter(r => r && r.id);
const routeSets = () => app.state?.route_sets || [];

function behaviorLabel(b) {
  return b === "direct" ? t("behaviorDirect") : b === "block" ? t("behaviorBlock") : t("behaviorProxy");
}

function behaviorLook(b) {
  if (b === "direct") return { tint: "var(--green)", icon: icons.arrowRight };
  if (b === "block") return { tint: "var(--ping-bad)", icon: icons.block };
  return { tint: "var(--cyan)", icon: icons.swap };
}

function matchSummary(r) {
  const parts = [...(r.domains || []), ...(r.ips || [])];
  if (r.port) parts.push(`port:${r.port}`);
  if (r.network) parts.push(r.network);
  if (r.protocol) parts.push(r.protocol);
  return parts.slice(0, 3).join(", ") + (parts.length > 3 ? ` +${parts.length - 3}` : "");
}

function presetTitle(name) {
  return { white: t("presetWhite"), black: t("presetBlack"), iran: t("presetIran"), russia: t("presetRussia") }[name] || t("presetGlobal");
}

export function renderRouting() {
  if (!ui.frag || !ui.fragDirty) ui.frag = { packets: setting("fragment_packets", "tlshello"), length: setting("fragment_length", "100-200"), interval: setting("fragment_interval", "10-20") };
  const activeId = setting("active_route_set_id", "");
  const sets = routeSets();
  const list = routes();
  const fragOn = Boolean(setting("fragment_enabled", false));
  $page.innerHTML = `
    ${subHeader(t("routing"), `<button class="icon-btn round" id="rtMenu" aria-label="${esc(t("more"))}">${icons.more}</button>`)}
    <div class="card pad">
      <div class="field-label">${esc(t("routeSet"))}</div>
      ${selectEl("rtSet", activeId, sets.map(s => [s.id, s.rule_count > 0 ? `${s.name} (${s.rule_count})` : s.name]), 'class="wide"')}
      <div class="btn-grid">
        <button class="btn" id="rtNew">${icons.plus}<span>${esc(t("newRouteSet"))}</span></button>
        <button class="btn" id="rtDup">${icons.copy}<span>${esc(t("duplicateRouteSet"))}</span></button>
        <button class="btn quiet" id="rtRename"><span>${esc(t("renameRouteSet"))}</span></button>
        ${sets.length > 1 ? `<button class="btn quiet danger" id="rtDelSet">${icons.trash}<span>${esc(t("deleteRouteSet"))}</span></button>` : ""}
      </div>
    </div>
    ${sectionTitle(t("routes"))}
    <div class="card">
      ${toggleRow("routing_enabled", t("enable"), "", true)}
      <div class="row"><div class="label-wrap"><div class="label">${esc(t("strategy"))}</div><div class="hint">${esc(t("strategyInfo"))}</div></div>
        ${selectEl("rtStrategy", setting("domain_strategy", "AsIs"), [["AsIs", "AsIs"], ["IPIfNonMatch", "IPIfNonMatch"], ["IPOnDemand", "IPOnDemand"]], 'data-setting-select="domain_strategy"')}</div>
      ${toggleRow("route_only", t("routeOnly"), t("routeOnlyInfo"), true)}
      ${toggleRow("sniffing", t("sniffing"), t("sniffingInfo"), true)}
      ${toggleRow("block_udp_443", t("blockUdp443"), t("blockUdp443Info"), true)}
      ${toggleRow("bypass_lan", t("bypassLan"), t("bypassLanInfo"), true)}
    </div>
    <div class="card">
      ${toggleRow("fragment_enabled", t("fragment"), t("fragmentInfo"), false)}
      ${fragOn ? `<div class="pad">
        ${field("fgPackets", t("fragmentPackets"), ui.frag.packets, { placeholder: "tlshello" })}
        ${field("fgLength", t("fragmentLength"), ui.frag.length, { placeholder: "100-200" })}
        ${field("fgInterval", t("fragmentInterval"), ui.frag.interval, { placeholder: "10-20" })}
        <button class="btn primary wide" id="fgSave">${icons.check}<span>${esc(t("save"))}</span></button>
      </div>` : ""}
    </div>
    ${list.length > 1 ? `<div class="reorder-bar"><span class="caption">${esc(t("moveRoutes"))}</span>
      <button class="chip-btn ${ui.editing ? "on" : ""}" id="rtReorder">${esc(t(ui.editing ? "reorderDone" : "reorderRoutes"))}</button></div>` : ""}
    <div class="card">
      <button class="row nav-row" id="rtAdd"><span class="row-icon">${icons.plus}</span><div class="label">${esc(t("addRule"))}</div></button>
      ${list.map((r, i) => {
        const look = behaviorLook(r.behavior);
        const match = matchSummary(r);
        return `<div class="row route-row" data-route="${esc(r.id)}">
          <button class="route-main" data-open="${esc(r.id)}">
            <span class="badge-icon" style="--tint:${look.tint}">${look.icon}</span>
            <span class="info"><span class="pname">${esc(r.remark || t("addRule"))}</span>
              <span class="meta"><span>${esc(behaviorLabel(r.behavior))}</span>${match ? ` · <bdi>${esc(match)}</bdi>` : ""}</span></span>
          </button>
          <input type="checkbox" class="switch" data-toggle-route="${esc(r.id)}" ${r.enabled !== false ? "checked" : ""} aria-label="${esc(t("enable"))}">
          ${ui.editing ? `<span class="move">
              <button class="icon-btn" data-move="-1" ${i === 0 ? "disabled" : ""} aria-label="up">${icons.up}</button>
              <button class="icon-btn" data-move="1" ${i === list.length - 1 ? "disabled" : ""} aria-label="down">${icons.down}</button></span>`
            : `<span class="chev">${icons.chevron}</span>`}
        </div>`;
      }).join("")}
    </div>`;
  bindCommon();
  document.getElementById("rtSet").onchange = e => { if (e.target.value !== activeId) mutate("select_route_set", { id: e.target.value }); };
  document.getElementById("rtNew").onclick = async () => {
    const name = (await askText(t("newRouteSet"), { label: t("routeSetName"), placeholder: t("routeSet") }) || "").trim();
    if (name) mutate("create_route_set", { name }, t("saved"));
  };
  document.getElementById("rtDup").onclick = () => mutate("duplicate_route_set", { id: activeId }, t("saved"));
  document.getElementById("rtRename").onclick = async () => {
    const current = sets.find(s => s.id === activeId)?.name || "";
    const name = (await askText(t("renameRouteSet"), { label: t("routeSetName"), value: current, placeholder: t("routeSet") }) || "").trim();
    if (name) mutate("rename_route_set", { id: activeId, name }, t("saved"));
  };
  const del = document.getElementById("rtDelSet");
  if (del) del.onclick = () => mutate("delete_route_set", { id: activeId });
  ["fgPackets", "fgLength", "fgInterval"].forEach((id, i) => {
    const el = document.getElementById(id);
    if (el) el.oninput = e => { ui.frag[["packets", "length", "interval"][i]] = e.target.value; ui.fragDirty = true; };
  });
  const save = document.getElementById("fgSave");
  if (save) save.onclick = async () => {
    await rpc("set_many", { values: { fragment_packets: ui.frag.packets, fragment_length: ui.frag.length, fragment_interval: ui.frag.interval } });
    ui.fragDirty = false;
    toast(t("saved"));
    await refreshState();
  };
  const reorder = document.getElementById("rtReorder");
  if (reorder) reorder.onclick = () => { ui.editing = !ui.editing; render({ force: true }); };
  document.getElementById("rtAdd").onclick = () => push("route_editor", { id: "" });
  $page.querySelectorAll("[data-open]").forEach(b => { b.onclick = () => push("route_editor", { id: b.dataset.open }); });
  $page.querySelectorAll("[data-toggle-route]").forEach(sw => {
    sw.onchange = () => mutate("toggle_route", { id: sw.dataset.toggleRoute, enabled: sw.checked });
  });
  $page.querySelectorAll("[data-move]").forEach(b => {
    b.onclick = () => {
      const ids = routes().map(r => r.id);
      const id = b.closest("[data-route]").dataset.route;
      const i = ids.indexOf(id);
      const j = i + Number(b.dataset.move);
      if (i < 0 || j < 0 || j >= ids.length) return;
      [ids[i], ids[j]] = [ids[j], ids[i]];
      mutate("reorder_routes", { ids });
    };
  });
  document.getElementById("rtMenu").onclick = routingMenu;
}

async function routingMenu() {
  const choice = await chooseSheet(t("routing"), [
    ["preset", t("importPreset")], ["clash", t("importClashRules")], ["import", t("importRoutes")],
    ["merge", t("mergeRoutes")], ["export", t("exportRoutes")],
  ]);
  if (choice === "preset") {
    const name = await chooseSheet(t("importPreset"), ["global", "white", "black", "iran", "russia"].map(n => [n, presetTitle(n)]));
    if (name) mutate("preset", { name }, t("imported"));
  } else if (choice === "clash") {
    const r = await sheet({
      title: t("importClashRules"), subtitle: t("clashRulesHint"),
      fields: [{ id: "text", label: "", placeholder: "rules:", multiline: true, rows: 6 }],
      actions: [{ id: "cancel", label: t("cancel"), quiet: true }, { id: "ok", label: t("import"), primary: true }],
    });
    if (r?.action === "ok") importRoutes(r.values.text, true);
  } else if (choice === "import" || choice === "merge") {
    importRoutes(await readClipboard(), choice === "merge");
  } else if (choice === "export") {
    const reply = await rpc("export_routes");
    if (reply.ok && await writeClipboard(reply.data?.text || "[]")) toast(t("routesCopied"));
    else toast(reply.error || t("failed"), "error");
  }
}

function importRoutes(text, merge) {
  text = (text || "").trim();
  if (!text) return toast(t("clipboardEmpty"), "warning");
  mutate("import_routes", merge ? { text, merge: true } : { text }, t("imported"));
}

// --- Route editor ----------------------------------------------------------------------------
let draft = null;

function loadDraft(id) {
  const r = routes().find(x => x.id === id);
  const lines = v => Array.isArray(v) ? v.join("\n") : (v || "");
  draft = r
    ? { ...r, domains: lines(r.domains), ips: lines(r.ips), port: r.port || "", network: r.network || "", protocol: r.protocol || "" }
    : { id: "", enabled: true, remark: "", behavior: "direct", domains: "", ips: "", port: "", network: "", protocol: "" };
  draft._for = id;
}

export function renderRouteEditor(params) {
  if (!draft || draft._for !== params.id) loadDraft(params.id);
  $page.innerHTML = `
    ${subHeader(t("addRule"))}
    <div class="card pad">
      ${field("reName", t("name"), draft.remark, { placeholder: "Bypass Iran IP", latin: false })}
      <label class="field"><span class="field-label">${esc(t("tagBehavior"))}</span>
        ${selectEl("reBehavior", draft.behavior, [["proxy", t("behaviorProxy")], ["direct", t("behaviorDirect")], ["block", t("behaviorBlock")]], 'class="wide"')}</label>
    </div>
    ${sectionTitle(t("routes"))}
    <div class="card pad">
      ${field("reDomains", t("domains"), draft.domains, { placeholder: "geosite:ir\ndomain:example.com", multiline: true, rows: 4 })}
      ${field("reIps", t("ips"), draft.ips, { placeholder: "geoip:ir\n10.0.0.0/8", multiline: true, rows: 3 })}
      <div class="field-pair">
        ${field("rePort", t("port"), draft.port, { placeholder: "443,8000-9000" })}
        <label class="field"><span class="field-label">${esc(t("network"))}</span>${selectEl("reNetwork", draft.network, [["", "—"], ["tcp", "TCP"], ["udp", "UDP"], ["tcp,udp", "TCP + UDP"]], 'class="wide"')}</label>
      </div>
      ${field("reProtocol", t("protocol"), draft.protocol, { placeholder: "http,tls,bittorrent" })}
    </div>
    <p class="err-text" id="reError" hidden></p>
    <button class="btn primary wide" id="reSave">${icons.check}<span>${esc(t("save"))}</span></button>
    ${draft.id ? `<button class="btn danger wide" id="reDelete">${icons.trash}<span>${esc(t("deleteRule"))}</span></button>` : ""}`;
  bindCommon();
  const bind = (id, key) => { const el = document.getElementById(id); el.oninput = el.onchange = e => { draft[key] = e.target.value; }; };
  bind("reName", "remark"); bind("reBehavior", "behavior"); bind("reDomains", "domains"); bind("reIps", "ips");
  bind("rePort", "port"); bind("reNetwork", "network"); bind("reProtocol", "protocol");
  document.getElementById("reSave").onclick = saveRoute;
  const del = document.getElementById("reDelete");
  if (del) del.onclick = async () => { await mutate("delete_route", { id: draft.id }); draft = null; pop(); };
}

async function saveRoute() {
  const list = s => s.split(/\n|,(?![^\[]*\])/).map(x => x.trim()).filter(Boolean);
  const { _for, ...rest } = draft;
  const route = { ...rest, domains: list(draft.domains), ips: list(draft.ips), port: draft.port.trim(), network: draft.network, protocol: draft.protocol.trim() };
  if (!route.id) delete route.id;
  const reply = await rpc("save_route", { route });
  if (!reply.ok) {
    const el = document.getElementById("reError");
    el.textContent = reply.error || t("failed");
    el.hidden = false;
    return;
  }
  draft = null;
  await refreshState();
  pop();
}
