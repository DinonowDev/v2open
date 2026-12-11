package app.v2open.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.filled.*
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

/** Port of `XrayAdvancedView`: fragment noise, policy, observatory and balancers for the xray in front. */
@Composable
fun XrayAdvancedScreen(model: Model) {
    val s = model.settings
    val noises = remember {
        mutableStateListOf<Map<String, String>>().apply {
            s.optJSONArray("xray_noises").objects().forEach { row -> add(row.keys().asSequence().associateWith { row.opt(it).toString() }) }
        }
    }
    var policyLevel by remember { mutableStateOf(s.optInt("xray_policy_level", 0).toString()) }
    var uplinkOnly by remember { mutableStateOf(s.optInt("xray_policy_uplink_only", 0).toString()) }
    var downlinkOnly by remember { mutableStateOf(s.optInt("xray_policy_downlink_only", 0).toString()) }
    var probeUrl by remember { mutableStateOf(s.optString("probe_url").ifEmpty { s.optString("speed_endpoint") }) }
    var probeInterval by remember { mutableStateOf(s.optString("probe_interval", "1m")) }
    var smartInterval by remember { mutableStateOf(s.optString("smart_interval", "1m")) }
    val noiseOn = s.optBoolean("xray_noise_enabled")
    val balancers = s.optJSONArray("xray_balancers").objects()

    fun cleanNoises(): JSONArray = JSONArray().also { out ->
        noises.map { row -> row.mapValues { it.value.trim() } }.filter { it["packet"].orEmpty().isNotEmpty() }
            .forEach { out.put(JSONObject(it)) }
    }

    fun saveNoises() {
        val rows = cleanNoises()
        model.set("xray_noises", rows)
        noises.clear()
        rows.objects().forEach { row -> noises.add(row.keys().asSequence().associateWith { row.optString(it) }) }
        model.showToast(model.t("saved"), app.v2open.core.ToastTone.Success)
    }

    fun savePolicy() {
        val payload = JSONObject()
            .put("xray_policy_level", policyLevel.toIntOrNull() ?: 0)
            .put("xray_policy_uplink_only", uplinkOnly.toIntOrNull() ?: 0)
            .put("xray_policy_downlink_only", downlinkOnly.toIntOrNull() ?: 0)
            .put("xray_policy_stats_user_uplink", s.optBoolean("xray_policy_stats_user_uplink"))
            .put("xray_policy_stats_user_downlink", s.optBoolean("xray_policy_stats_user_downlink"))
            .put("observatory_enabled", s.optBoolean("observatory_enabled"))
            .put("burst_observatory", s.optBoolean("burst_observatory"))
            .put("probe_url", probeUrl.trim())
            .put("probe_interval", probeInterval.trim())
            .put("smart_interval", smartInterval.trim())
            .put("xray_noise_enabled", noiseOn)
            .put("xray_noises", cleanNoises())
        model.call("save_xray_advanced", payload, ok = model.t("saved"))
    }

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("xrayAdvanced"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            SettingsSectionLabel(model.t("xrayNoise"))
            SettingsCard {
                SettingsToggleRow(model.t("xrayNoise"), model.t("xrayNoiseInfo"), noiseOn) { model.set("xray_noise_enabled", it) }
                if (noiseOn) {
                    noises.indices.forEach { index ->
                        SettingsDivider()
                        NoiseRow(model, noises, index)
                    }
                    SettingsDivider(58.dp)
                    SettingsNavRow(Icons.Filled.Add, model.t("addNoise"), chevron = false) {
                        noises.add(mapOf("type" to "rand", "packet" to "10-20", "delay" to "10-16", "apply_to" to "ip"))
                    }
                }
            }
            if (noiseOn) SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) { saveNoises() }

            SettingsSectionLabel(model.t("xrayPolicy"))
            SettingsCard {
                Box(Modifier.padding(14.dp)) { V2Field(model.t("policyLevel"), policyLevel, { policyLevel = it }, Icons.Filled.Numbers, placeholder = "0", number = true) }
                SettingsDivider()
                Box(Modifier.padding(14.dp)) { V2Field(model.t("policyUplinkOnly"), uplinkOnly, { uplinkOnly = it }, Icons.Filled.ArrowUpward, placeholder = "0") }
                SettingsDivider()
                Box(Modifier.padding(14.dp)) { V2Field(model.t("policyDownlinkOnly"), downlinkOnly, { downlinkOnly = it }, Icons.Filled.ArrowDownward, placeholder = "0") }
                SettingsDivider()
                SettingsToggleRow(model.t("policyStatsUplink"), isOn = s.optBoolean("xray_policy_stats_user_uplink")) { model.set("xray_policy_stats_user_uplink", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("policyStatsDownlink"), isOn = s.optBoolean("xray_policy_stats_user_downlink")) { model.set("xray_policy_stats_user_downlink", it) }
            }
            SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) { savePolicy() }

            SettingsSectionLabel(model.t("observatory"))
            SettingsCard {
                SettingsToggleRow(model.t("observatoryEnabled"), isOn = s.optBoolean("observatory_enabled")) { model.set("observatory_enabled", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("burstObservatory"), isOn = s.optBoolean("burst_observatory")) { model.set("burst_observatory", it) }
                SettingsDivider()
                Box(Modifier.padding(14.dp)) { V2Field(model.t("probeUrl"), probeUrl, { probeUrl = it }, Icons.Filled.Link, placeholder = "https://www.gstatic.com/generate_204") }
                SettingsDivider()
                Box(Modifier.padding(14.dp)) { V2Field(model.t("probeInterval"), probeInterval, { probeInterval = it }, Icons.Filled.Schedule, placeholder = "1m") }
                SettingsDivider()
                Box(Modifier.padding(14.dp)) { V2Field(model.t("smartInterval"), smartInterval, { smartInterval = it }, Icons.Filled.Timer, placeholder = "1m") }
            }
            SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) { savePolicy() }

            SettingsSectionLabel(model.t("xrayBalancer"))
            SettingsCard {
                if (balancers.isEmpty()) {
                    Box(Modifier.fillMaxWidth().padding(18.dp), contentAlignment = Alignment.Center) { Mix(model.t("empty"), size = 13, color = C.muted) }
                } else {
                    balancers.forEachIndexed { index, row ->
                        if (index > 0) SettingsDivider(58.dp)
                        BalancerRow(model, row) { balancerSheet(model, row) }
                    }
                }
                SettingsDivider(58.dp)
                SettingsNavRow(Icons.Filled.Add, model.t("addBalancer"), chevron = false) {
                    balancerSheet(model, blankBalancer(balancers.isEmpty()))
                }
            }
        }
    }
}

@Composable
private fun NoiseRow(model: Model, noises: MutableList<Map<String, String>>, index: Int) {
    fun value(key: String, fallback: String) = noises.getOrNull(index)?.get(key).orEmpty().ifEmpty { fallback }
    fun set(key: String, value: String) { if (index in noises.indices) noises[index] = noises[index] + (key to value) }
    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Box(Modifier.weight(1f)) {
                SettingsSelectRow(
                    model.t("noiseType"), null, value("type", "rand"),
                    listOf("rand" to "rand", "str" to "str", "hex" to "hex", "base64" to "base64"), inset = false,
                ) { set("type", it) }
            }
            Box(Modifier.weight(1f)) {
                SettingsSelectRow(
                    model.t("noiseApplyTo"), null, value("apply_to", "ip"),
                    listOf("ip" to "IPv4 + IPv6", "ipv4" to "IPv4", "ipv6" to "IPv6"), inset = false,
                ) { set("apply_to", it) }
            }
        }
        V2Field(model.t("noisePacket"), value("packet", ""), { set("packet", it) }, Icons.Filled.Inventory2,
            placeholder = if (value("type", "rand") == "rand") "10-20" else "packet")
        V2Field(model.t("noiseDelay"), value("delay", ""), { set("delay", it) }, Icons.Filled.Timer, placeholder = "10-16")
        SheetActionButton(model.t("delete"), danger = true, icon = Icons.Filled.Delete) { if (index in noises.indices) noises.removeAt(index) }
    }
}

@Composable
private fun BalancerRow(model: Model, row: JSONObject, onClick: () -> Unit) {
    val enabled = row.optBoolean("enabled", true)
    Row(
        Modifier.fillMaxWidth().quietClick(onClick = onClick).padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.width(32.dp), contentAlignment = Alignment.Center) { Glyph(Icons.Filled.Shuffle, 18.dp, if (enabled) C.cyan else C.muted) }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Mix(row.optString("tag"), size = 15, weight = FontWeight.SemiBold)
            Mix(row.optString("strategy", "random"), size = 12, color = C.muted)
        }
        if (row.optBoolean("default")) Mix(model.t("balancerDefault"), size = 11, color = C.cyan)
        Glyph(Icons.AutoMirrored.Filled.KeyboardArrowRight, 18.dp, C.muted.copy(alpha = 0.7f))
    }
}

private fun blankBalancer(first: Boolean) = JSONObject()
    .put("id", "")
    .put("enabled", true)
    .put("tag", "balancer")
    .put("strategy", "random")
    .put("selector", JSONArray().put("proxy"))
    .put("domains", JSONArray())
    .put("ips", JSONArray())
    .put("networks", "tcp,udp")
    .put("default", first)

private fun lines(array: JSONArray?, separator: String) =
    (0 until (array?.length() ?: 0)).joinToString(separator) { array!!.optString(it) }

/** `XrayBalancerEditorView` as a sheet: tag, strategy, selector, domains, IPs, networks, enabled, default. */
private fun balancerSheet(model: Model, row: JSONObject) {
    val id = row.optString("id")
    model.sheet = Sheet.Custom("xray_balancer") {
        var tag by remember { mutableStateOf(row.optString("tag")) }
        var strategy by remember { mutableStateOf(row.optString("strategy", "random")) }
        var selector by remember { mutableStateOf(lines(row.optJSONArray("selector"), ", ").ifEmpty { "proxy" }) }
        var domains by remember { mutableStateOf(lines(row.optJSONArray("domains"), "\n")) }
        var ips by remember { mutableStateOf(lines(row.optJSONArray("ips"), "\n")) }
        var networks by remember { mutableStateOf(row.optString("networks", "tcp,udp")) }
        var enabled by remember { mutableStateOf(row.optBoolean("enabled", true)) }
        var isDefault by remember { mutableStateOf(row.optBoolean("default")) }
        fun list(text: String, split: Regex) = JSONArray().also { out -> text.split(split).map { it.trim() }.filter { it.isNotEmpty() }.forEach { out.put(it) } }
        fun commit() {
            val sel = list(selector, Regex(","))
            val payload = JSONObject(row.toString())
                .put("id", id.ifEmpty { UUID.randomUUID().toString().lowercase() })
                .put("tag", tag.trim())
                .put("strategy", strategy)
                .put("selector", if (sel.length() == 0) JSONArray().put("proxy") else sel)
                .put("domains", list(domains, Regex("\n")))
                .put("ips", list(ips, Regex("\n")))
                .put("networks", networks.trim())
                .put("enabled", enabled)
                .put("default", isDefault)
            model.sheet = null
            model.call("save_xray_balancer", payload, ok = model.t("saved"))
        }
        SheetHeader(model.t("editBalancer"), close = { model.sheet = null })
        Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            V2Field(model.t("balancerTag"), tag, { tag = it }, Icons.Filled.Sell, placeholder = "balancer")
            SettingsSelectRow(
                model.t("balancerStrategy"), Icons.Filled.Shuffle, strategy,
                listOf("random" to "random", "roundRobin" to "roundRobin", "leastPing" to "leastPing"), inset = false,
            ) { strategy = it }
            V2Field(model.t("balancerSelector"), selector, { selector = it }, Icons.AutoMirrored.Filled.List, placeholder = "proxy")
            V2Field(model.t("balancerDomains"), domains, { domains = it }, Icons.Filled.Public, placeholder = "domain:google.com", lines = 3)
            V2Field(model.t("balancerIps"), ips, { ips = it }, Icons.Filled.Map, placeholder = "geoip:us", lines = 3)
            V2Field(model.t("balancerNetworks"), networks, { networks = it }, Icons.Filled.Lan, placeholder = "tcp,udp")
            SettingsCard {
                SettingsToggleRow(model.t("enabled"), isOn = enabled) { enabled = it }
                SettingsDivider()
                SettingsToggleRow(model.t("balancerDefault"), isOn = isDefault) { isDefault = it }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                SheetActionButton(model.t("cancel"), Modifier.weight(1f), icon = Icons.Filled.Close) { model.sheet = null }
                SheetActionButton(model.t("save"), Modifier.weight(1f), primary = true, icon = Icons.Filled.Check) { commit() }
            }
            if (id.isNotEmpty()) {
                SheetActionButton(model.t("deleteRule"), danger = true, icon = Icons.Filled.Delete) {
                    model.sheet = null
                    model.call("delete_xray_balancer", JSONObject().put("id", id))
                }
            }
        }
    }
}
