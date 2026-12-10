package app.v2open.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBackIos
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import app.v2open.core.Sheet
import app.v2open.core.objects
import org.json.JSONArray
import org.json.JSONObject

private val RED = Color(0xFFFF5C73)

/** Port of `RoutingView`: route sets, routing switches, fragment, and the ordered rule list. */
@Composable
fun RoutingScreen(model: Model) {
    val s = model.settings
    var reorder by remember { mutableStateOf(false) }
    val ids = model.routes.map { it.optString("id") }.filter { it.isNotEmpty() }

    Column(Modifier.fillMaxSize()) {
        RoutingHeader(model)
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).imePadding()
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            SettingsCard { SettingsNavRow(Icons.Filled.Public, model.t("geoAssets")) { model.push("geo_assets") } }
            RouteSetCard(model)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("routes"))
                SettingsCard {
                    SettingsToggleRow(model.t("enable"), isOn = s.optBoolean("routing_enabled", true)) { model.set("routing_enabled", it) }
                    SettingsDivider()
                    SettingsSelectRow(
                        model.t("strategy"), Icons.Filled.CallSplit, s.optString("domain_strategy", "AsIs"),
                        listOf("AsIs", "IPIfNonMatch", "IPOnDemand").map { it to it },
                    ) { model.set("domain_strategy", it) }
                    Mix(model.t("strategyInfo"), size = 12, color = C.muted, modifier = Modifier.padding(start = 14.dp, end = 14.dp, bottom = 10.dp))
                    SettingsDivider()
                    SettingsToggleRow(model.t("routeOnly"), model.t("routeOnlyInfo"), s.optBoolean("route_only", true)) { model.set("route_only", it) }
                    SettingsDivider()
                    SettingsToggleRow(model.t("apple"), model.t("appleInfo"), s.optBoolean("apple_direct", false)) { model.set("apple_direct", it) }
                    SettingsDivider()
                    SettingsToggleRow(model.t("sniffing"), model.t("sniffingInfo"), s.optBoolean("sniffing", true)) { model.set("sniffing", it) }
                    SettingsDivider()
                    SettingsToggleRow(model.t("blockUdp443"), model.t("blockUdp443Info"), s.optBoolean("block_udp_443", true)) { model.set("block_udp_443", it) }
                    SettingsDivider()
                    SettingsToggleRow(model.t("bypassLan"), model.t("bypassLanInfo"), s.optBoolean("bypass_lan", true)) { model.set("bypass_lan", it) }
                }
                SettingsCard {
                    SettingsToggleRow(model.t("fragment"), model.t("fragmentInfo"), s.optBoolean("fragment_enabled", false)) { model.set("fragment_enabled", it) }
                    if (s.optBoolean("fragment_enabled", false)) {
                        SettingsDivider()
                        FragmentFields(model)
                    }
                }
            }
            if (ids.size > 1) Row(verticalAlignment = Alignment.CenterVertically) {
                Mix(model.t("moveRoutes"), size = 12, color = C.muted, maxLines = 2, modifier = Modifier.weight(1f))
                Spacer(Modifier.width(8.dp))
                ChipButton(model.t(if (reorder) "reorderDone" else "reorderRoutes"), filled = reorder) { reorder = !reorder }
            }
            SettingsCard {
                SettingsNavRow(Icons.Filled.Add, model.t("addRule"), chevron = false) { openRule(model, null) }
                for (id in ids) {
                    SettingsDivider()
                    RouteRow(model, id, ids, reorder)
                }
            }
        }
    }
}

@Composable
private fun RoutingHeader(model: Model) {
    Row(
        Modifier.fillMaxWidth().padding(start = PageLayout.horizontal, end = PageLayout.horizontal, top = PageLayout.top, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier.size(32.dp).clip(CircleShape).background(C.cyan.copy(alpha = 0.14f)).quietClick { model.pop() },
            contentAlignment = Alignment.Center,
        ) { Glyph(Icons.AutoMirrored.Filled.ArrowBackIos, 14.dp, C.cyan, Modifier.offset(x = 2.dp)) }
        Spacer(Modifier.width(12.dp))
        Mix(model.t("routing"), size = PageLayout.titleSize, weight = FontWeight.Bold, maxLines = 1, modifier = Modifier.weight(1f))
        val context = LocalContext.current
        Box(
            Modifier.size(32.dp).clip(CircleShape).background(C.cardElevated.copy(alpha = 0.9f)).quietClick {
                model.sheet = Sheet.Custom("routing_menu") { RoutingMenuSheet(model, context) }
            },
            contentAlignment = Alignment.Center,
        ) { Glyph(Icons.Filled.MoreHoriz, 16.dp, C.cyan) }
    }
}

/** The Mac header's ⋯ menu, as an action sheet. */
@Composable
private fun RoutingMenuSheet(model: Model, context: android.content.Context) {
    fun act(block: () -> Unit) { model.sheet = null; block() }
    SheetHeader(model.t("routing"), close = { model.sheet = null })
    ActionGroup(
        listOf(
            { AddActionRow(Icons.Filled.Layers, model.t("importPreset"), tint = C.cyan, chevron = false) { model.sheet = Sheet.Custom("presets") { PresetSheet(model) } } },
            { AddActionRow(Icons.Filled.AutoAwesome, model.t("ruleQuickTemplates"), tint = C.speedUp, chevron = false) { model.sheet = Sheet.Custom("templates") { TemplateSheet(model) } } },
            { AddActionRow(Icons.Outlined.Description, model.t("importClashRules"), tint = C.ping, chevron = false) { model.sheet = Sheet.Custom("clash") { ClashRulesSheet(model) } } },
            { AddActionRow(Icons.Outlined.ContentPaste, model.t("importRoutes"), tint = C.cyan, chevron = false) { act { importRoutes(model, clipboardText(context), false) } } },
            { AddActionRow(Icons.Filled.MergeType, model.t("mergeRoutes"), tint = C.green, chevron = false) { act { importRoutes(model, clipboardText(context), true) } } },
            { AddActionRow(Icons.Outlined.ContentCopy, model.t("exportRoutes"), tint = C.speedUp, chevron = false) {
                act { model.call("export_routes") { r -> model.copy(r.optJSONObject("data")?.optString("text") ?: "[]", model.t("routesCopied")) } }
            } },
        ),
    )
    SheetActionButton(model.t("cancel"), Modifier.padding(top = 10.dp)) { model.sheet = null }
}

private fun importRoutes(model: Model, text: String, merge: Boolean) {
    if (text.isBlank()) { model.showToast(model.t("clipboardEmpty"), app.v2open.core.ToastTone.Warning); return }
    val args = JSONObject().put("text", text.trim())
    if (merge) args.put("merge", true)
    model.call("import_routes", args, ok = model.t("imported"))
}

@Composable
private fun PresetSheet(model: Model) {
    SheetHeader(model.t("importPreset"), close = { model.sheet = null })
    val titles = mapOf("global" to "presetGlobal", "white" to "presetWhite", "black" to "presetBlack", "iran" to "presetIran", "russia" to "presetRussia")
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for ((name, key) in titles) SheetActionButton(model.t(key), icon = Icons.Filled.Layers) {
            model.sheet = null
            model.call("preset", JSONObject().put("name", name), ok = model.t("imported"))
        }
        SheetActionButton(model.t("cancel")) { model.sheet = null }
    }
}

@Composable
private fun TemplateSheet(model: Model) {
    SheetHeader(model.t("ruleQuickTemplates"), close = { model.sheet = null })
    fun rule(title: String, behavior: String, domains: List<String>, ips: List<String> = emptyList()) = JSONObject()
        .put("remark", title).put("behavior", behavior).put("domains", JSONArray(domains)).put("ips", JSONArray(ips))
        .put("port", "").put("network", "").put("protocol", "").put("inbounds", JSONArray()).put("sources", JSONArray())
        .put("source_port", "").put("users", JSONArray()).put("balancer_tag", "").put("enabled", true)
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        val items = listOf(
            Triple(Icons.Outlined.GppBad, model.t("tplBlockAds")) { rule(model.t("tplBlockAds"), "block", listOf("geosite:category-ads-all")) },
            Triple(Icons.Filled.ArrowForward, model.t("tplDirectCn")) { rule(model.t("tplDirectCn"), "direct", listOf("geosite:cn"), listOf("geoip:cn")) },
            Triple(Icons.Filled.SwapHoriz, model.t("tplProxyGoogle")) { rule(model.t("tplProxyGoogle"), "proxy", listOf("geosite:google")) },
        )
        for ((icon, title, make) in items) SheetActionButton(title, icon = icon) {
            model.sheet = null
            model.call("save_route", JSONObject().put("route", make()), ok = model.t("imported"))
        }
        SheetActionButton(model.t("cancel")) { model.sheet = null }
    }
}

@Composable
private fun ClashRulesSheet(model: Model) {
    var text by remember { mutableStateOf("") }
    SheetHeader(model.t("importClashRules"), close = { model.sheet = null })
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Mix(model.t("clashRulesHint"), size = 12, color = C.muted)
        V2Field("", text, { text = it }, icon = Icons.Outlined.Description, placeholder = "rules:", lines = 5)
        SheetActionButton(model.t("import"), primary = true, icon = Icons.Filled.Download) {
            model.sheet = null
            importRoutes(model, text, true)
        }
    }
}

@Composable
private fun FragmentFields(model: Model) {
    val s = model.settings
    var packets by remember { mutableStateOf(s.optString("fragment_packets", "tlshello")) }
    var length by remember { mutableStateOf(s.optString("fragment_length", "100-200")) }
    var interval by remember { mutableStateOf(s.optString("fragment_interval", "10-20")) }
    Column(Modifier.padding(start = 14.dp, end = 14.dp, top = 4.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        V2Field(model.t("fragmentPackets"), packets, { packets = it }, icon = Icons.Filled.VerticalSplit, placeholder = "tlshello")
        V2Field(model.t("fragmentLength"), length, { length = it }, icon = Icons.Filled.Straighten, placeholder = "100-200")
        V2Field(model.t("fragmentInterval"), interval, { interval = it }, icon = Icons.Filled.Timer, placeholder = "10-20")
        SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) {
            model.set("fragment_packets", packets)
            model.set("fragment_length", length)
            model.set("fragment_interval", interval)
            model.showToast(model.t("saved"), app.v2open.core.ToastTone.Success)
        }
    }
}

@Composable
private fun RouteSetCard(model: Model) {
    val activeId = model.settings.optString("active_route_set_id")
    val sets = model.routeSets
    val activeName = sets.firstOrNull { it.optString("id") == activeId }?.optString("name") ?: model.t("routeSet")
    val options = sets.mapNotNull { set ->
        val id = set.optString("id"); val name = set.optString("name")
        if (id.isEmpty()) null else id to (if (set.optInt("rule_count") > 0) "$name (${set.optInt("rule_count")})" else name)
    }
    SettingsCard {
        SettingsSelectRow(model.t("routeSet"), Icons.Filled.Layers, activeId.ifEmpty { activeName }, options) {
            if (it != activeId) model.call("select_route_set", JSONObject().put("id", it))
        }
        Column(Modifier.padding(start = 14.dp, end = 14.dp, bottom = 14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SheetActionButton(model.t("newRouteSet"), Modifier.weight(1f), icon = Icons.Filled.Add) { nameSheet(model, "newRouteSet", "") }
                SheetActionButton(model.t("duplicateRouteSet"), Modifier.weight(1f), icon = Icons.Outlined.ContentCopy) {
                    model.call("duplicate_route_set", JSONObject().put("id", activeId), ok = model.t("saved"))
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SheetActionButton(model.t("renameRouteSet"), Modifier.weight(1f), icon = Icons.Outlined.Edit) { nameSheet(model, "renameRouteSet", activeName) }
                if (sets.size > 1) SheetActionButton(model.t("deleteRouteSet"), Modifier.weight(1f), icon = Icons.Outlined.Delete) {
                    model.sheet = Sheet.Confirm(model.t("deleteRouteSet"), activeName) {
                        model.call("delete_route_set", JSONObject().put("id", activeId))
                    }
                }
            }
        }
    }
}

/** New / rename route set: one name field and Save. */
private fun nameSheet(model: Model, titleKey: String, initial: String) {
    model.sheet = Sheet.Custom(titleKey) {
        var name by remember { mutableStateOf(initial) }
        fun save() {
            val trimmed = name.trim()
            if (trimmed.isEmpty()) return
            model.sheet = null
            val activeId = model.settings.optString("active_route_set_id")
            if (titleKey == "newRouteSet") model.call("create_route_set", JSONObject().put("name", trimmed), ok = model.t("saved"))
            else model.call("rename_route_set", JSONObject().put("id", activeId).put("name", trimmed), ok = model.t("saved"))
        }
        SheetHeader(model.t(titleKey), close = { model.sheet = null })
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            SheetTextField(name, { name = it }, model.t("routeSetName")) { save() }
            SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) { save() }
        }
    }
}

private fun behaviorLabel(model: Model, value: String) = when (value) {
    "direct" -> model.t("behaviorDirect")
    "block" -> model.t("behaviorBlock")
    else -> model.t("behaviorProxy")
}

@Composable
private fun RouteRow(model: Model, id: String, ids: List<String>, reorder: Boolean) {
    val rule = model.routes.firstOrNull { it.optString("id") == id } ?: return
    val behavior = rule.optString("behavior", "proxy")
    val match = rule.optString("match")
    val (tint, glyph) = when (behavior) {
        "direct" -> C.green to Icons.Filled.ArrowForward
        "block" -> RED to Icons.Filled.GppBad
        else -> C.cyan to Icons.Filled.SwapHoriz
    }
    Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(Modifier.weight(1f).quietClick { openRule(model, rule) }, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(Modifier.size(32.dp).clip(RoundedCornerShape(10.dp)).background(tint.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) { Glyph(glyph, 16.dp, tint) }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Mix(rule.optString("remark").ifEmpty { model.t("addRule") }, size = 15, weight = FontWeight.SemiBold, maxLines = 1)
                val label = behaviorLabel(model, behavior)
                Mix(if (match.isEmpty()) label else "$label · $match", size = 12, color = C.muted, maxLines = 1)
                MatcherChips(rule)
            }
        }
        SoftSwitch(rule.optBoolean("enabled", true)) { model.call("toggle_route", JSONObject().put("id", id).put("enabled", it)) }
        if (reorder) {
            val index = ids.indexOf(id)
            MoveButton(Icons.Filled.ArrowUpward, index > 0) { move(model, ids, index, -1) }
            MoveButton(Icons.Filled.ArrowDownward, index < ids.lastIndex) { move(model, ids, index, 1) }
        } else {
            Box(Modifier.quietClick { openRule(model, rule) }) { Glyph(Icons.Filled.ChevronRight, 16.dp, C.muted.copy(alpha = 0.7f)) }
        }
    }
}

private fun move(model: Model, ids: List<String>, index: Int, delta: Int) {
    val next = index + delta
    if (next !in ids.indices) return
    val list = ids.toMutableList()
    list[index] = list[next].also { list[next] = list[index] }
    model.call("reorder_routes", JSONObject().put("ids", JSONArray(list)))
}

@Composable
private fun MoveButton(icon: androidx.compose.ui.graphics.vector.ImageVector, enabled: Boolean, onClick: () -> Unit) {
    Box(
        Modifier.size(30.dp).clip(RoundedCornerShape(8.dp)).background(C.cyan.copy(alpha = if (enabled) 0.14f else 0.05f)).quietClick(enabled, onClick),
        contentAlignment = Alignment.Center,
    ) { Glyph(icon, 14.dp, if (enabled) C.cyan else C.muted.copy(alpha = 0.35f)) }
}

/** Small capsule button (`SettingsChipButton`). */
@Composable
fun ChipButton(title: String, filled: Boolean = false, onClick: () -> Unit) {
    val shape = RoundedCornerShape(percent = 50)
    Box(
        Modifier.clip(shape).background(if (filled) C.cyan else C.cyan.copy(alpha = 0.14f)).quietClick(onClick = onClick).padding(horizontal = 12.dp, vertical = 7.dp),
    ) { Mix(title, size = 12, weight = FontWeight.SemiBold, color = if (filled) C.onAccent else C.cyan, maxLines = 1) }
}

// --- matchers: domain / suffix / keyword / regex / geosite / geoip / ip / port / network / protocol ---

private val MATCHER_KINDS = listOf("domain", "domainSuffix", "domainKeyword", "domainRegex", "geosite", "geoip", "ipCidr", "port", "network", "protocolName")

private fun matcherLabel(model: Model, kind: String) = when (kind) {
    "domainSuffix" -> model.t("matcherSuffix")
    "domainKeyword" -> model.t("matcherKeyword")
    "domainRegex" -> model.t("matcherRegex")
    "geosite" -> model.t("matcherGeosite")
    "geoip" -> model.t("matcherGeoip")
    "ipCidr" -> model.t("matcherIp")
    "port" -> model.t("port")
    "network" -> model.t("network")
    "protocolName" -> model.t("protocol")
    else -> model.t("matcherDomain")
}

private fun matcherPlaceholder(kind: String) = when (kind) {
    "domainKeyword" -> "google"
    "domainRegex" -> ".*\\.google\\..*"
    "geosite" -> "category-ads-all"
    "geoip" -> "ir"
    "ipCidr" -> "10.0.0.0/8"
    "port" -> "443"
    "network" -> "tcp"
    "protocolName" -> "bittorrent"
    else -> "google.com"
}

class MatcherRow(kind: String, value: String) {
    val key = System.nanoTime()
    var kind by mutableStateOf(kind)
    var value by mutableStateOf(value)
}

private fun strings(value: Any?): List<String> = when (value) {
    is JSONArray -> (0 until value.length()).map { value.optString(it) }
    is String -> value.split("\n")
    else -> emptyList()
}.map { it.trim() }.filter { it.isNotEmpty() }

/** `RouteMatcherKind.rows`: a rule's domains / ips / port / network / protocol as typed rows. */
fun matcherRows(rule: JSONObject): List<MatcherRow> {
    val out = mutableListOf<MatcherRow>()
    for (d in strings(rule.opt("domains"))) out += when {
        d.startsWith("suffix:") -> MatcherRow("domainSuffix", d.removePrefix("suffix:"))
        d.startsWith("keyword:") -> MatcherRow("domainKeyword", d.removePrefix("keyword:"))
        d.startsWith("regexp:") -> MatcherRow("domainRegex", d.removePrefix("regexp:"))
        d.startsWith("geosite:") -> MatcherRow("geosite", d.removePrefix("geosite:"))
        d.startsWith("domain:") -> MatcherRow("domain", d.removePrefix("domain:"))
        else -> MatcherRow("domain", d)
    }
    for (ip in strings(rule.opt("ips"))) out += if (ip.startsWith("geoip:")) MatcherRow("geoip", ip.removePrefix("geoip:")) else MatcherRow("ipCidr", ip)
    val port = rule.optString("port").trim()
    if (port.isNotEmpty()) out += MatcherRow("port", port)
    val network = rule.optString("network")
    if (network == "tcp" || network == "udp") out += MatcherRow("network", network)
    val proto = rule.optString("protocol").trim()
    if (proto.isNotEmpty()) out += MatcherRow("protocolName", proto)
    return out
}

/** `RouteMatcherKind.flatten`: rows back into the rule fields `save_route` takes. */
fun flattenMatchers(rows: List<Pair<String, String>>, into: JSONObject) {
    val domains = JSONArray(); val ips = JSONArray()
    var port = ""; var network = ""; var proto = ""
    for ((kind, raw) in rows) {
        val v = raw.trim()
        if (v.isEmpty()) continue
        when (kind) {
            "domainSuffix" -> domains.put("suffix:$v")
            "domainKeyword" -> domains.put("keyword:$v")
            "domainRegex" -> domains.put("regexp:$v")
            "geosite" -> domains.put(if (v.startsWith("geosite:")) v else "geosite:$v")
            "geoip" -> ips.put(if (v.startsWith("geoip:")) v else "geoip:$v")
            "ipCidr" -> ips.put(v)
            "port" -> port = v
            "network" -> network = v.lowercase()
            "protocolName" -> proto = v
            else -> domains.put(v)
        }
    }
    into.put("domains", domains).put("ips", ips).put("port", port).put("network", network).put("protocol", proto)
}

@Composable
private fun MatcherChips(rule: JSONObject) {
    val rows = matcherRows(rule).take(6)
    if (rows.isEmpty()) return
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        for (row in rows) {
            val prefix = when (row.kind) {
                "geosite" -> "GEOSITE"; "geoip" -> "GEOIP"; "ipCidr" -> "IP"; "port" -> "PORT"
                "network" -> null; "protocolName" -> null
                else -> row.kind.uppercase()
            }
            val value = if (row.value.length > 18) row.value.take(16) + "…" else row.value
            val label = when (row.kind) { "network" -> row.value.uppercase(); "protocolName" -> row.value; else -> "$prefix $value" }
            Box(Modifier.clip(RoundedCornerShape(percent = 50)).background(C.cyan.copy(alpha = 0.12f)).padding(horizontal = 8.dp, vertical = 4.dp)) {
                BasicText(label, style = monoStyle(10, FontWeight.SemiBold, C.cyan), maxLines = 1)
            }
        }
    }
}

private fun openRule(model: Model, rule: JSONObject?) {
    model.routeDraft = if (rule == null) JSONObject().put("enabled", true).put("behavior", "direct") else JSONObject(rule.toString())
    model.push("route_editor")
}

/** Port of `RouteEditorView`: name, action, typed matchers, advanced fields; Save calls `save_route`. */
@Composable
fun RouteEditorScreen(model: Model) {
    val draft = model.routeDraft
    val id = draft.optString("id")
    var remark by remember(draft) { mutableStateOf(draft.optString("remark")) }
    var behavior by remember(draft) { mutableStateOf(draft.optString("behavior", "direct").ifEmpty { "direct" }) }
    val rows = remember(draft) { mutableStateListOf<MatcherRow>().apply { addAll(matcherRows(draft).ifEmpty { listOf(MatcherRow("domain", "")) }) } }
    fun lines(key: String) = strings(draft.opt(key)).joinToString("\n")
    var inbounds by remember(draft) { mutableStateOf(lines("inbounds")) }
    var sources by remember(draft) { mutableStateOf(lines("sources")) }
    var sourcePort by remember(draft) { mutableStateOf(draft.optString("source_port")) }
    var users by remember(draft) { mutableStateOf(lines("users")) }
    var balancer by remember(draft) { mutableStateOf(draft.optString("balancer_tag")) }
    var advanced by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf("") }
    val fa = model.language == "fa"

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("addRule"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).imePadding()
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            EditorSection(model.t("server")) {
                V2Field(if (fa) "نام" else "Name", remark, { remark = it }, icon = Icons.Filled.TextFields, latin = false, placeholder = "Bypass Iran IP")
                SettingsSelectRow(
                    model.t("tagBehavior"), Icons.Filled.CallSplit, behavior,
                    listOf("proxy" to model.t("behaviorProxy"), "direct" to model.t("behaviorDirect"), "block" to model.t("behaviorBlock")), inset = false,
                ) { behavior = it }
            }
            EditorSection(model.t("routes")) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Mix(model.t("ruleMatchers"), size = 13, weight = FontWeight.SemiBold, color = C.muted, modifier = Modifier.weight(1f))
                    Row(Modifier.quietClick { rows.add(MatcherRow("domain", "")) }, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        Glyph(Icons.Filled.AddCircle, 14.dp, C.cyan)
                        Mix(model.t("ruleAddMatcher"), size = 12, weight = FontWeight.SemiBold, color = C.cyan)
                    }
                }
                for (row in rows) key(row.key) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Box(Modifier.width(132.dp)) {
                            SettingsSelectRow("", null, row.kind, MATCHER_KINDS.map { it to matcherLabel(model, it) }, inset = false) { row.kind = it }
                        }
                        Box(Modifier.weight(1f)) { V2Field("", row.value, { row.value = it }, placeholder = matcherPlaceholder(row.kind)) }
                        Box(Modifier.quietClick { rows.remove(row) }) { Glyph(Icons.Filled.RemoveCircle, 20.dp, RED) }
                    }
                }
                if (rows.isEmpty()) Mix(model.t("ruleMatcherHint"), size = 12, color = C.muted)
                Row(Modifier.quietClick { advanced = !advanced }, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Glyph(if (advanced) Icons.Filled.KeyboardArrowDown else Icons.Filled.ChevronRight, 14.dp, C.muted)
                    Mix(model.t("routeAdvanced"), size = 13, weight = FontWeight.Medium, color = C.muted)
                }
                if (advanced) {
                    V2Field(model.t("inboundTag"), inbounds, { inbounds = it }, icon = Icons.Filled.Input, placeholder = "socks", lines = 2)
                    V2Field(model.t("sourceIps"), sources, { sources = it }, icon = Icons.Filled.Lan, placeholder = "10.0.0.0/24", lines = 2)
                    V2Field(model.t("sourcePort"), sourcePort, { sourcePort = it }, icon = Icons.Filled.Numbers, placeholder = "443")
                    V2Field(model.t("routeUsers"), users, { users = it }, icon = Icons.Filled.Person, placeholder = "alice", lines = 2)
                    V2Field(model.t("balancerTag"), balancer, { balancer = it }, icon = Icons.Filled.Shuffle, placeholder = "balancer")
                }
            }
            if (error.isNotEmpty()) Mix(error, size = 13, color = RED)
            SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) {
                val route = JSONObject().put("remark", remark).put("behavior", behavior)
                    .put("inbounds", inbounds).put("sources", sources).put("source_port", sourcePort)
                    .put("users", users).put("balancer_tag", balancer).put("enabled", draft.optBoolean("enabled", true))
                flattenMatchers(rows.map { it.kind to it.value }, route)
                if (id.isNotEmpty()) route.put("id", id)
                error = ""
                model.call("save_route", JSONObject().put("route", route)) { model.pop() }
            }
            if (id.isNotEmpty()) SheetActionButton(model.t("deleteRule"), danger = true, icon = Icons.Outlined.Delete) {
                model.call("delete_route", JSONObject().put("id", id)) { model.pop() }
            }
        }
    }
}
