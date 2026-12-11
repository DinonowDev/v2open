package app.v2open.ui

import android.Manifest
import android.content.Intent
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.v2open.core.DeviceNet
import app.v2open.core.Model
import app.v2open.core.Sheet

/** A line of `on_demand_text`: `network,ssid|ssid,action`, as the Mac's `DemandRule`. */
data class DemandRule(val network: String, val ssids: List<String>, val action: String) {
    val line: String get() = "$network,${if (ssids.isEmpty()) "*" else ssids.joinToString("|")},$action"

    companion object {
        fun parse(line: String): DemandRule? {
            val parts = line.split(',', limit = 3).map { it.trim() }
            if (parts.size < 3) return null
            val ssids = parts[1].split('|').map { it.trim() }.filter { it.isNotEmpty() && it != "*" }
            return DemandRule(parts[0].ifEmpty { "any" }, ssids, parts[2].ifEmpty { "connect" })
        }

        fun parseAll(text: String): List<DemandRule> = text.lines().mapNotNull(::parse)
        fun join(rules: List<DemandRule>): String = rules.joinToString("\n") { it.line }
    }
}

/** Port of the Mac `OnDemandView`. Arrows reorder rules (the Mac drags them). */
@Composable
fun OnDemandScreen(model: Model) {
    val context = LocalContext.current
    val s = model.settings
    val rules = remember(s.optString("on_demand_text")) { DemandRule.parseAll(s.optString("on_demand_text")) }
    fun save(next: List<DemandRule>) = model.set("on_demand_text", DemandRule.join(next))
    // The app's sheet layer (above the tab bar). index -1 adds a rule.
    fun edit(index: Int, rule: DemandRule) {
        val close = { model.sheet = null }
        model.sheet = Sheet.Custom("on_demand_rule") {
            RuleSheet(
                model, rule, isNew = index < 0,
                onSave = { next -> save(if (index < 0) rules + next else rules.toMutableList().apply { set(index, next) }); close() },
                onDelete = { save(rules.filterIndexed { i, _ -> i != index }); close() },
                onClose = close,
            )
        }
    }

    // Permissions are re-read when the page comes back from Android's settings.
    var tick by remember { mutableIntStateOf(0) }
    LaunchedEffect(model.foreground) { tick++ }
    val locationOk = remember(tick) { DeviceNet.backgroundLocationGranted(context) }
    val batteryOk = remember(tick) { context.getSystemService(PowerManager::class.java)?.isIgnoringBatteryOptimizations(context.packageName) == true }
    val background = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { tick++ }
    val foreground = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        tick++
        if (granted && Build.VERSION.SDK_INT >= 29) background.launch(Manifest.permission.ACCESS_BACKGROUND_LOCATION)
    }

    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize()) {
            BackTitle(model, model.t("onDemandTitle"))
            Column(
                Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                    .padding(horizontal = PageLayout.horizontal)
                    .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Mix(model.t("onDemandDesc"), size = 12, color = C.muted)
                SettingsCard {
                    SettingsToggleRow(model.t("demand"), isOn = s.optBoolean("on_demand")) { model.set("on_demand", it) }
                }

                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    SettingsSectionLabel(model.t("onDemandRules"))
                    SettingsCard {
                        if (rules.isEmpty()) {
                            Mix(model.t("onDemandEmpty"), size = 13, color = C.muted, modifier = Modifier.padding(14.dp))
                        } else {
                            rules.forEachIndexed { index, rule ->
                                if (index > 0) SettingsDivider()
                                RuleRow(
                                    model, rule,
                                    up = if (index > 0) ({ save(rules.toMutableList().apply { add(index - 1, removeAt(index)) }) }) else null,
                                    down = if (index < rules.lastIndex) ({ save(rules.toMutableList().apply { add(index + 1, removeAt(index)) }) }) else null,
                                ) { edit(index, rule) }
                            }
                            Mix(model.t("onDemandReorderMobile"), size = 11, color = C.muted, modifier = Modifier.padding(start = 14.dp, end = 14.dp, top = 4.dp, bottom = 8.dp))
                        }
                        Box(Modifier.padding(start = 14.dp, end = 14.dp, bottom = 12.dp, top = if (rules.isEmpty()) 0.dp else 4.dp)) {
                            SheetActionButton(model.t("addRule"), icon = Icons.Filled.Add) { edit(-1, DemandRule("wifi", emptyList(), "connect")) }
                        }
                    }
                }

                // What Android needs so On Demand works with the app closed.
                val needsLocation = rules.any { it.ssids.isNotEmpty() } && !locationOk
                if (needsLocation || !batteryOk) {
                    SettingsCard {
                        if (needsLocation) {
                            PermissionRow(Icons.Filled.Wifi, model.t("demandLocation"), model.t("demandLocationHint")) {
                                if (DeviceNet.locationGranted(context) && Build.VERSION.SDK_INT >= 29) background.launch(Manifest.permission.ACCESS_BACKGROUND_LOCATION)
                                else foreground.launch(Manifest.permission.ACCESS_FINE_LOCATION)
                            }
                        }
                        if (needsLocation && !batteryOk) SettingsDivider()
                        if (!batteryOk) {
                            PermissionRow(Icons.Filled.BatteryChargingFull, model.t("demandBattery"), model.t("demandBatteryHint")) {
                                runCatching { context.startActivity(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                            }
                        }
                    }
                }

                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    SettingsSectionLabel(model.t("onDemandHow"))
                    SettingsCard {
                        Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Mix(model.t("onDemandExplainerMobile"), size = 12, color = C.muted)
                            Spacer(Modifier.height(2.dp))
                            Mix(model.t("onDemandConnectHelp"), size = 12, color = C.muted)
                            Mix(model.t("onDemandDisconnectHelp"), size = 12, color = C.muted)
                            Mix(model.t("onDemandIgnoreHelp"), size = 12, color = C.muted)
                        }
                    }
                }
            }
        }
    }
}

private fun actionLabel(model: Model, action: String) = when (action) {
    "disconnect" -> model.t("disconnect")
    "ignore" -> model.t("demandIgnore")
    else -> model.t("connect")
}

private fun networkLabel(model: Model, network: String) = when (network) {
    "wifi" -> model.t("demandNetworkWifi")
    "ethernet" -> model.t("demandNetworkEthernet")
    "cellular" -> model.t("demandNetworkCellular")
    else -> model.t("demandNetworkAny")
}

@Composable
private fun RuleRow(model: Model, rule: DemandRule, up: (() -> Unit)?, down: (() -> Unit)?, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().quietClick(onClick = onClick).padding(start = 14.dp, end = 8.dp, top = 10.dp, bottom = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Mix(actionLabel(model, rule.action), size = 14, weight = FontWeight.SemiBold)
            val net = networkLabel(model, rule.network)
            Mix(if (rule.ssids.isEmpty()) net else "$net · ${rule.ssids.joinToString(", ")}", size = 11, color = C.muted, maxLines = 2)
        }
        for ((icon, act) in listOf(Icons.Filled.KeyboardArrowUp to up, Icons.Filled.KeyboardArrowDown to down)) {
            Box(
                Modifier.size(34.dp).clip(CircleShape).then(if (act != null) Modifier.quietClick(onClick = act) else Modifier),
                contentAlignment = Alignment.Center,
            ) { Glyph(icon, 18.dp, if (act != null) C.muted else C.muted.copy(alpha = 0.25f)) }
        }
    }
}

@Composable
private fun PermissionRow(icon: androidx.compose.ui.graphics.vector.ImageVector, title: String, hint: String, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().quietClick(onClick = onClick).padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(32.dp).clip(RoundedCornerShape(10.dp)).background(C.pingWarn.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
            Glyph(icon, 16.dp, C.pingWarn)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Mix(title, size = 14, weight = FontWeight.SemiBold)
            Mix(hint, size = 11, color = C.muted)
        }
        Glyph(Icons.Filled.ChevronRight, 16.dp, C.muted)
    }
}

@Composable
private fun ColumnScope.RuleSheet(model: Model, start: DemandRule, isNew: Boolean, onSave: (DemandRule) -> Unit, onDelete: () -> Unit, onClose: () -> Unit) {
    var rule by remember(start) { mutableStateOf(start) }
    var draft by remember(start) { mutableStateOf("") }
    fun addSsid() {
        val name = draft.trim()
        if (name.isNotEmpty() && name !in rule.ssids) rule = rule.copy(ssids = rule.ssids + name)
        draft = ""
    }
    SheetHeader(model.t(if (isNew) "addRule" else "editRule"), model.t("onDemandRuleSettings"), close = onClose)
    SettingsSelectRow(
        model.t("demandAction"), Icons.Filled.Bolt, rule.action,
        listOf("connect" to model.t("connect"), "disconnect" to model.t("disconnect"), "ignore" to model.t("demandIgnore")),
        inset = false,
    ) { rule = rule.copy(action = it) }
    Spacer(Modifier.height(10.dp))
    SettingsSelectRow(
        model.t("demandNetwork"), Icons.Filled.Wifi, rule.network,
        listOf(
            "any" to model.t("demandNetworkAny"), "wifi" to model.t("demandNetworkWifi"),
            "ethernet" to model.t("demandNetworkEthernet"), "cellular" to model.t("demandNetworkCellular"),
        ),
        inset = false,
    ) { rule = rule.copy(network = it) }
    Spacer(Modifier.height(12.dp))
    Mix(model.t("demandSsid"), size = 12, weight = FontWeight.SemiBold, color = C.muted)
    Spacer(Modifier.height(6.dp))
    if (rule.ssids.isEmpty()) {
        Mix(model.t("demandEmptySsids"), size = 11, color = C.muted)
    } else {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (name in rule.ssids) {
                Row(
                    Modifier.clip(RoundedCornerShape(50)).background(C.cyan.copy(alpha = 0.12f))
                        .quietClick { rule = rule.copy(ssids = rule.ssids - name) }.padding(horizontal = 10.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Mix(name, size = 12, weight = FontWeight.SemiBold)
                    Glyph(Icons.Filled.Close, 10.dp, C.muted)
                }
            }
        }
    }
    Spacer(Modifier.height(8.dp))
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Box(Modifier.weight(1f)) { SheetTextField(draft, { draft = it }, model.t("demandEnterSsid"), autoFocus = false) { addSsid() } }
        Box(
            Modifier.size(40.dp).clip(CircleShape).background(C.cyan.copy(alpha = 0.14f)).quietClick { addSsid() },
            contentAlignment = Alignment.Center,
        ) { Glyph(Icons.Filled.Add, 16.dp, C.cyan) }
    }
    Spacer(Modifier.height(14.dp))
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) {
            // A name typed but not added with + still counts, as the user expects.
            val pending = draft.trim()
            onSave(if (pending.isNotEmpty() && pending !in rule.ssids) rule.copy(ssids = rule.ssids + pending) else rule)
        }
        if (!isNew) SheetActionButton(model.t("delete"), icon = Icons.Filled.DeleteOutline, danger = true, onClick = onDelete)
    }
}
