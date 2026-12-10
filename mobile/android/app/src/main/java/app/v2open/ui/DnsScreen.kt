package app.v2open.ui

import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import app.v2open.core.Sheet
import app.v2open.core.objects
import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID

/** Port of `DNSView`: remote/domestic DNS, query strategy, split, final, cache and fallback, hosts. */
@Composable
fun DnsScreen(model: Model) {
    val s = model.settings
    var remote by remember { mutableStateOf(s.optString("remote_dns")) }
    var domestic by remember { mutableStateOf(s.optString("domestic_dns")) }
    var hosts by remember {
        val map = s.optJSONObject("hosts")
        mutableStateOf(
            map?.keys()?.asSequence()?.sorted()?.mapNotNull { key ->
                when (val v = map.opt(key)) {
                    is String -> "$key $v"
                    is JSONArray -> "$key " + (0 until v.length()).joinToString(" ") { v.optString(it) }
                    else -> null
                }
            }?.joinToString("\n").orEmpty(),
        )
    }
    fun save() {
        model.set("remote_dns", remote.trim())
        model.set("domestic_dns", domestic.trim())
        model.call("import_hosts", JSONObject().put("text", hosts), ok = model.t("saved"))
    }

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("dns"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).imePadding()
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            SettingsCard {
                SettingsNavRow(Icons.Filled.ListAlt, model.t("dnsServers")) { model.push("dns_items") }
                SettingsDivider(58.dp)
                Box(Modifier.padding(14.dp)) { V2Field(model.t("remoteDns"), remote, { remote = it }, icon = Icons.Filled.Public, placeholder = "1.1.1.1") }
                SettingsDivider()
                Box(Modifier.padding(14.dp)) { V2Field(model.t("domesticDns"), domestic, { domestic = it }, icon = Icons.Filled.Dns, placeholder = "223.5.5.5") }
            }
            SettingsCard {
                SettingsSelectRow(
                    model.t("queryStrategy"), Icons.Filled.CallSplit, s.optString("query_strategy", "prefer_ipv4"),
                    listOf("prefer_ipv4", "prefer_ipv6", "ipv4_only", "ipv6_only").map { it to it },
                ) { model.set("query_strategy", it) }
                SettingsDivider()
                SettingsSelectRow(
                    model.t("dnsSplit"), Icons.Filled.Public, s.optString("dns_split", "none"),
                    listOf("none" to model.t("dnsSplitNone"), "cn" to "CN", "ir" to "IR", "ru" to "RU"),
                ) { model.set("dns_split", it) }
                SettingsDivider()
                SettingsSelectRow(
                    model.t("dnsFinal"), Icons.Filled.AltRoute, s.optString("final", "proxy"),
                    listOf("proxy" to model.t("behaviorProxy"), "direct" to model.t("behaviorDirect")),
                ) { model.set("final", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("dnsCache"), isOn = s.optBoolean("dns_cache", true)) { model.set("dns_cache", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("dnsDisableFallback"), isOn = s.optBoolean("dns_disable_fallback", false)) { model.set("dns_disable_fallback", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("dnsDisableFallbackIfMatch"), isOn = s.optBoolean("dns_disable_fallback_if_match", false)) {
                    model.set("dns_disable_fallback_if_match", it)
                }
            }
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("hostsSection"))
                SettingsCard {
                    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        Mix(model.t("hostsHint"), size = 12, color = C.muted)
                        V2Field(model.t("hostsSection"), hosts, { hosts = it }, icon = Icons.Filled.List, placeholder = "domain ip", lines = 4)
                        SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) { save() }
                    }
                }
            }
        }
    }
}

private fun dnsKindLabel(kind: String) = when (kind) { "https" -> "DoH"; "tls" -> "DoT"; "quic" -> "DoQ"; else -> "UDP" }

/** Port of `DnsItemsView`: the active remote/domestic servers and the server list. */
@Composable
fun DnsItemsScreen(model: Model) {
    val items = model.settings.optJSONArray("dns_items").objects()
    val options = items.mapNotNull { row -> row.optString("id").takeIf { it.isNotEmpty() }?.let { it to row.optString("name").ifEmpty { it } } }
    val s = model.settings
    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("dnsServers"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("activeDns"))
                SettingsCard {
                    val roles = listOf(
                        Triple("enabled", model.t("enabledDnsServer"), s.optString("enabledDnsServer").ifEmpty { s.optString("remote_dns_id") }),
                        Triple("remote", model.t("remoteDns"), s.optString("remote_dns_id")),
                        Triple("domestic", model.t("domesticDns"), s.optString("domestic_dns_id")),
                    )
                    roles.forEachIndexed { i, (role, title, current) ->
                        if (i > 0) SettingsDivider()
                        SettingsSelectRow(title, Icons.Outlined.CheckCircle, current, options) {
                            model.call("set_active_dns", JSONObject().put("role", role).put("id", it))
                        }
                    }
                }
            }
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("dnsServers"))
                SettingsCard {
                    if (items.isEmpty()) Box(Modifier.fillMaxWidth().padding(18.dp), contentAlignment = Alignment.Center) { Mix(model.t("empty"), size = 13, color = C.muted) }
                    items.forEachIndexed { i, item ->
                        if (i > 0) SettingsDivider(58.dp)
                        val kind = item.optString("type", "udp")
                        val count = item.optJSONArray("addresses")?.length() ?: 0
                        val icon = when (kind) { "https" -> Icons.Outlined.Shield; "tls" -> Icons.Outlined.Lock; "quic" -> Icons.Filled.Bolt; else -> Icons.Filled.CellTower }
                        Row(
                            Modifier.fillMaxWidth().quietClick { dnsItemSheet(model, item) }.padding(horizontal = 14.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Box(Modifier.width(32.dp), contentAlignment = Alignment.Center) { Glyph(icon, 16.dp, if (item.optBoolean("enabled", true)) C.cyan else C.muted) }
                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                Mix(item.optString("name").ifEmpty { item.optString("id") }, size = 15, weight = FontWeight.SemiBold, maxLines = 1)
                                Mix("${dnsKindLabel(kind)} · ${item.optString("server")}" + if (count > 0) " · $count IP" else "", size = 12, color = C.muted, maxLines = 1)
                            }
                            Glyph(Icons.AutoMirrored.Filled.KeyboardArrowRight, 16.dp, C.muted.copy(alpha = 0.7f))
                        }
                    }
                    SettingsDivider(58.dp)
                    SettingsNavRow(Icons.Filled.Add, model.t("addDnsServer"), chevron = false) {
                        dnsItemSheet(
                            model,
                            JSONObject().put("id", UUID.randomUUID().toString().lowercase()).put("name", "").put("type", "https")
                                .put("server", "1.1.1.1").put("path", "/dns-query").put("addresses", JSONArray()).put("enabled", true).put("role", "remote"),
                        )
                    }
                }
            }
        }
    }
}

/** `DnsItemEditorView` as a sheet. A server already in the list gets a Delete button. */
private fun dnsItemSheet(model: Model, item: JSONObject) {
    val existing = model.settings.optJSONArray("dns_items").objects().any { it.optString("id") == item.optString("id") }
    model.sheet = Sheet.Custom("dns_item") {
        var name by remember { mutableStateOf(item.optString("name")) }
        var kind by remember { mutableStateOf(item.optString("type", "https")) }
        var server by remember { mutableStateOf(item.optString("server")) }
        var path by remember { mutableStateOf(item.optString("path", "/dns-query")) }
        var role by remember { mutableStateOf(item.optString("role", "remote")) }
        var enabled by remember { mutableStateOf(item.optBoolean("enabled", true)) }
        var addresses by remember {
            val raw = item.optJSONArray("addresses")
            mutableStateOf(
                (0 until (raw?.length() ?: 0)).mapNotNull { i ->
                    raw?.optJSONObject(i)?.optString("value") ?: raw?.optString(i)
                }.filter { it.isNotEmpty() }.joinToString("\n"),
            )
        }
        SheetHeader(model.t("editDnsServer"), close = { model.sheet = null })
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            V2Field(model.t("name"), name, { name = it }, icon = Icons.Outlined.Label, latin = false, placeholder = "Cloudflare")
            SettingsSelectRow(
                model.t("dnsType"), Icons.Filled.List, kind,
                listOf("https" to "DoH", "tls" to "DoT", "udp" to "UDP", "quic" to "DoQ"), inset = false,
            ) { kind = it }
            V2Field(model.t("server"), server, { server = it }, icon = Icons.Filled.Dns, placeholder = "1.1.1.1")
            if (kind == "https") V2Field(model.t("dnsPath"), path, { path = it }, icon = Icons.Filled.Link, placeholder = "/dns-query")
            V2Field(model.t("dnsAddresses"), addresses, { addresses = it }, icon = Icons.Filled.Numbers, placeholder = "1.1.1.1\n1.0.0.1", lines = 2)
            Mix(model.t("dnsAddressesHint"), size = 11, color = C.muted)
            SettingsSelectRow(
                model.t("dnsRole"), Icons.Filled.CallSplit, role,
                listOf("remote" to model.t("remoteDns"), "domestic" to model.t("domesticDns")), inset = false,
            ) { role = it }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Mix(model.t("enabled"), size = 15, weight = FontWeight.Medium, modifier = Modifier.weight(1f))
                SoftSwitch(enabled) { enabled = it }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                SheetActionButton(model.t("cancel"), Modifier.weight(1f), icon = Icons.Filled.Close) { model.sheet = null }
                SheetActionButton(model.t("save"), Modifier.weight(1f), primary = true, icon = Icons.Filled.Check) {
                    val row = JSONObject(item.toString())
                        .put("name", name.trim()).put("type", kind).put("server", server.trim()).put("path", path.trim())
                        .put("role", role).put("enabled", enabled).put("addresses_text", addresses)
                    model.sheet = null
                    model.call("save_dns_item", row, ok = model.t("saved"))
                }
            }
            if (existing) SheetActionButton(model.t("deleteRule"), danger = true, icon = Icons.Outlined.Delete) {
                model.sheet = null
                model.call("delete_dns_item", JSONObject().put("id", item.optString("id")))
            }
        }
    }
}
