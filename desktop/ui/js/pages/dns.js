// Settings → DNS (Mac: Settings/DNSView.swift), DNS servers (DnsItemsView.swift) and the server
// editor (DnsItemEditorView).
import { rpc } from "../rpc.js";
import { t } from "../i18n.js";
import {
  app, $page, esc, icons, toast, setting, mergeState, mutate, refreshState, render, push, pop,
  subHeader, sectionTitle, toggleRow, selectRow, selectEl, navRow, field, bindCommon,
} from "../core.js";

// --- DNS -------------------------------------------------------------------------------------
let form = null;   // {remote, domestic, hosts} while the page is being edited

function hostsText() {
  const map = setting("hosts", {});
  if (!map || typeof map !== "object") return "";
  return Object.keys(map).sort().map(k => `${k} ${Array.isArray(map[k]) ? map[k].join(" ") : map[k]}`).join("\n");
}

export function resetDnsForm() { form = null; }

export function renderDns() {
  if (!form) form = { remote: setting("remote_dns", ""), domestic: setting("domestic_dns", ""), hosts: hostsText() };
  $page.innerHTML = `
    ${subHeader(t("dns"))}
    <div class="card">
      ${navRow("dns_items", t("dnsServers"), icons.server)}
      <div class="pad">
        ${field("dnsRemote", t("remoteDns"), form.remote, { placeholder: "1.1.1.1" })}
        ${field("dnsDomestic", t("domesticDns"), form.domestic, { placeholder: "223.5.5.5" })}
      </div>
    </div>
    <div class="card">
      ${selectRow("query_strategy", t("queryStrategy"), [["prefer_ipv4", "prefer_ipv4"], ["prefer_ipv6", "prefer_ipv6"], ["ipv4_only", "ipv4_only"], ["ipv6_only", "ipv6_only"]], "prefer_ipv4")}
      ${selectRow("dns_split", t("dnsSplit"), [["none", t("dnsSplitNone")], ["cn", "CN"], ["ir", "IR"], ["ru", "RU"]], "none")}
      ${selectRow("final", t("dnsFinal"), [["proxy", t("behaviorProxy")], ["direct", t("behaviorDirect")]], "proxy")}
      ${toggleRow("dns_cache", t("dnsCache"), "", true)}
      ${toggleRow("dns_disable_fallback", t("dnsDisableFallback"), "", false)}
      ${toggleRow("dns_disable_fallback_if_match", t("dnsDisableFallbackIfMatch"), "", false)}
    </div>
    ${sectionTitle(t("hostsSection"))}
    <div class="card pad">
      <p class="caption">${esc(t("hostsHint"))}</p>
      ${field("dnsHosts", t("hostsSection"), form.hosts, { placeholder: "domain ip", multiline: true, rows: 4 })}
      <button class="btn primary wide" id="dnsSave">${icons.check}<span>${esc(t("save"))}</span></button>
    </div>`;
  bindCommon();
  [["dnsRemote", "remote"], ["dnsDomestic", "domestic"], ["dnsHosts", "hosts"]].forEach(([id, key]) => {
    document.getElementById(id).oninput = e => { form[key] = e.target.value; };
  });
  document.getElementById("dnsSave").onclick = saveDns;
}

async function saveDns() {
  const set = await rpc("set_many", { values: { remote_dns: form.remote.trim(), domestic_dns: form.domestic.trim() } });
  if (!set.ok) return toast(set.error || t("failed"), "error");
  const reply = await rpc("import_hosts", { text: form.hosts });
  if (!reply.ok) return toast(reply.error || t("failed"), "error");
  form = null;
  toast(t("saved"));
  await refreshState();
}

// --- DNS servers -----------------------------------------------------------------------------
const items = () => setting("dns_items", []) || [];

function kindLabel(kind) {
  return { https: "DoH", tls: "DoT", quic: "DoQ" }[kind] || "UDP";
}

function activeSelect(role, title) {
  const current = role === "domestic" ? setting("domestic_dns_id", "")
    : role === "enabled" ? setting("enabledDnsServer", setting("remote_dns_id", ""))
      : setting("remote_dns_id", "");
  const options = items().filter(i => i.id).map(i => [i.id, i.name || i.id]);
  if (!options.some(([id]) => id === current)) options.unshift([current, "—"]);
  return `<div class="row"><div class="label">${esc(title)}</div>${selectEl(`dnsActive-${role}`, current, options, `data-role="${role}"`)}</div>`;
}

export function renderDnsItems() {
  const list = items();
  $page.innerHTML = `
    ${subHeader(t("dnsServers"))}
    ${sectionTitle(t("activeDns"))}
    <div class="card">
      ${activeSelect("enabled", t("enabledDnsServer"))}
      ${activeSelect("remote", t("remoteDns"))}
      ${activeSelect("domestic", t("domesticDns"))}
    </div>
    ${sectionTitle(t("dnsServers"))}
    <div class="card">
      ${list.length ? "" : `<div class="row"><span class="caption">${esc(t("empty"))}</span></div>`}
      ${list.map(i => {
        const n = Array.isArray(i.addresses) ? i.addresses.length : 0;
        return `<button class="row nav-row" data-item="${esc(i.id)}">
          <span class="row-icon ${i.enabled === false ? "off" : ""}">${i.type === "udp" ? icons.server : icons.shield}</span>
          <span class="info"><span class="pname">${esc(i.name || i.id)}</span>
            <span class="meta" dir="ltr">${esc(`${kindLabel(i.type)} · ${i.server || ""}${n ? ` · ${n} IP` : ""}`)}</span></span>
          <span class="chev">${icons.chevron}</span></button>`;
      }).join("")}
      <button class="row nav-row" id="dnsAdd"><span class="row-icon">${icons.plus}</span><div class="label">${esc(t("addDnsServer"))}</div></button>
    </div>`;
  bindCommon();
  $page.querySelectorAll("select[data-role]").forEach(sel => {
    sel.onchange = async () => {
      const reply = await rpc("set_active_dns", { role: sel.dataset.role, id: sel.value });
      if (!reply.ok) toast(reply.error || t("failed"), "error");
      mergeState(reply);
      await refreshState();
    };
  });
  $page.querySelectorAll("[data-item]").forEach(b => { b.onclick = () => push("dns_item", { id: b.dataset.item }); });
  document.getElementById("dnsAdd").onclick = () => push("dns_item", { id: "" });
}

// --- DNS server editor -----------------------------------------------------------------------
let item = null;

function newId() {
  return (crypto.randomUUID ? crypto.randomUUID() : `${Date.now().toString(16)}-${Math.random().toString(16).slice(2)}`).toLowerCase();
}

export function renderDnsItem(params) {
  if (!item || item._for !== params.id) {
    const src = items().find(i => i.id === params.id);
    const addr = src && Array.isArray(src.addresses) ? src.addresses.map(a => (typeof a === "string" ? a : a?.value || "")).filter(Boolean).join("\n") : "";
    item = src
      ? { ...src, addresses_text: addr }
      : { id: "", name: "", type: "https", server: "1.1.1.1", path: "/dns-query", addresses: [], addresses_text: "", enabled: true, role: "remote" };
    item._for = params.id;
  }
  const doq = Boolean(app.about?.doq);
  $page.innerHTML = `
    ${subHeader(t("editDnsServer"))}
    <div class="card pad">
      ${field("diName", t("name"), item.name, { placeholder: "Cloudflare", latin: false })}
      <label class="field"><span class="field-label">${esc(t("dnsType"))}</span>
        ${selectEl("diType", item.type, [["https", "DoH"], ["tls", "DoT"], ["udp", "UDP"], ["quic", doq ? "DoQ" : `DoQ · ${t("notSupported")}`]], 'class="wide"')}</label>
      ${item.type === "quic" && !doq ? `<p class="caption">${esc(t("doqRuntimeHint"))}</p>` : ""}
      ${field("diServer", t("server"), item.server, { placeholder: "1.1.1.1" })}
      ${item.type === "https" ? field("diPath", t("dnsPath"), item.path || "", { placeholder: "/dns-query" }) : ""}
      ${field("diAddr", t("dnsAddresses"), item.addresses_text, { placeholder: "1.1.1.1\n1.0.0.1", multiline: true, rows: 2, hint: t("dnsAddressesHint") })}
      <label class="field"><span class="field-label">${esc(t("dnsRole"))}</span>
        ${selectEl("diRole", item.role || "remote", [["remote", t("remoteDns")], ["domestic", t("domesticDns")]], 'class="wide"')}</label>
    </div>
    <div class="card"><label class="row toggle-row"><div class="label">${esc(t("enabled"))}</div>
      <input type="checkbox" class="switch" id="diEnabled" ${item.enabled !== false ? "checked" : ""}></label></div>
    <button class="btn primary wide" id="diSave">${icons.check}<span>${esc(t("save"))}</span></button>
    ${item.id ? `<button class="btn danger wide" id="diDelete">${icons.trash}<span>${esc(t("deleteRule"))}</span></button>` : ""}`;
  bindCommon();
  const bind = (id, key) => { const el = document.getElementById(id); if (el) el.oninput = e => { item[key] = e.target.value; }; };
  bind("diName", "name"); bind("diServer", "server"); bind("diPath", "path"); bind("diAddr", "addresses_text");
  document.getElementById("diType").onchange = e => { item.type = e.target.value; render({ force: true }); };
  document.getElementById("diRole").onchange = e => { item.role = e.target.value; };
  document.getElementById("diEnabled").onchange = e => { item.enabled = e.target.checked; };
  document.getElementById("diSave").onclick = async () => {
    const { _for, ...row } = item;
    Object.assign(row, { id: row.id || newId(), name: (row.name || "").trim(), server: (row.server || "").trim(), path: (row.path || "").trim() });
    const reply = await rpc("save_dns_item", row);
    if (!reply.ok) return toast(reply.error || t("failed"), "error");
    item = null;
    toast(t("saved"));
    await refreshState();
    pop();
  };
  const del = document.getElementById("diDelete");
  if (del) del.onclick = async () => { await mutate("delete_dns_item", { id: item.id }); item = null; pop(); };
}
