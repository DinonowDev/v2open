package app.v2open.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.v2open.core.DeviceNet
import app.v2open.core.Model
import app.v2open.core.ToastTone
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject

/**
 * Port of `ToolsView` ("more"): connection snapshot, shortcuts to the tool pages and the catalog
 * tools (lock backup / open locked file, lock / unlock a group, copy Xray JSON).
 * Mac-only shortcuts (Advanced, Clash API, On-Demand, iCloud) are left out; Inbounds opens the Network page; Android has no
 * LAN sharing, so its tile shows the app tunnel instead.
 */
@Composable
fun ToolsScreen(model: Model) {
    val context = LocalContext.current
    var password by rememberSaveable { mutableStateOf("") }
    var result by rememberSaveable { mutableStateOf("") }
    val groups = model.groups
    var groupId by rememberSaveable { mutableStateOf("") }
    val chosen = groupId.takeIf { id -> groups.any { it.optString("id") == id } } ?: groups.firstOrNull()?.optString("id").orEmpty()

    // The phone's own uplink (Wi-Fi / cellular / …), read off the main thread.
    var uplink by remember { mutableStateOf(JSONObject()) }
    LaunchedEffect(Unit) {
        uplink = withContext(Dispatchers.IO) { runCatching { DeviceNet.collect(context) }.getOrDefault(JSONObject()) }
    }

    val seal = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) model.exportTo(uri, "seal", JSONObject().put("password", password), "V2Open.v2open")
    }
    val unseal = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) model.importFrom(uri, "unseal", JSONObject().put("password", password))
    }

    fun lock(locking: Boolean) {
        if (chosen.isEmpty()) { model.showToast(model.t("nothingToShare"), ToastTone.Warning); return }
        model.call(
            if (locking) "lock_group" else "unlock_group",
            JSONObject().put("id", chosen).put("password", password),
            ok = model.t("saved"),
        ) { result = model.t(if (locking) "lock" else "unlock") }
    }

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("more"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).imePadding()
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            HeroCard(model, uplink.optString("ssid"))
            SnapshotStrip(model, uplink.optString("network"))

            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("shortcuts"))
                NavGrid(
                    listOf(
                        Shortcut(Icons.Outlined.Description, model.t("logs"), C.speedUp) { model.push("logs") },
                        Shortcut(Icons.Filled.MedicalServices, model.t("diagnostics"), C.green) { model.push("diagnostics") },
                        Shortcut(Icons.Filled.Apps, model.t("apps"), C.pingWarn) { model.push("apps") },
                        Shortcut(Icons.Filled.History, model.t("backup"), C.cyan) { model.push("backup") },
                        Shortcut(Icons.Filled.SettingsEthernet, model.t("networkSection"), C.green) { model.push("network_settings") },
                        Shortcut(Icons.Filled.Hub, model.t("clashApi"), C.accent) { model.push("clash_status") },
                        Shortcut(Icons.Filled.WifiProtectedSetup, model.t("onDemandTitle"), C.cyan) { model.push("on_demand") },
                        Shortcut(Icons.Filled.Tune, model.t("advanced"), C.speedUp) { model.push("advanced") },
                        Shortcut(Icons.Filled.Radar, model.t("cleanIpTitle"), C.accent) { model.push("clean_ip") },
                        Shortcut(Icons.Filled.ContentCut, model.t("fragmentFinder"), C.pingWarn) { model.push("fragment_finder") },
                    ),
                )
            }

            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("catalogTools"))
                SettingsCard {
                    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        V2Field(model.t("filePassword"), password, { password = it }, icon = Icons.Filled.Lock, secure = true, placeholder = "••••••••")
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            SheetActionButton(model.t("seal"), Modifier.weight(1f), icon = Icons.Outlined.Lock) { seal.launch("V2Open.v2open") }
                            SheetActionButton(model.t("unseal"), Modifier.weight(1f), icon = Icons.Outlined.LockOpen) { unseal.launch(arrayOf("*/*")) }
                        }
                        if (groups.size > 1) {
                            SettingsSelectRow(
                                model.t("groupName"), Icons.Outlined.Folder, chosen,
                                groups.map { g -> g.optString("id") to groupLabel(g) }, inset = false,
                            ) { groupId = it }
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            SheetActionButton(model.t("lock"), Modifier.weight(1f), icon = Icons.Filled.Lock) { lock(true) }
                            SheetActionButton(model.t("unlock"), Modifier.weight(1f), icon = Icons.Filled.LockOpen) { lock(false) }
                        }
                        SheetActionButton(model.t("xray"), primary = true, icon = Icons.Outlined.ContentCopy) {
                            model.call("xray_json") { response ->
                                model.copy(response.optJSONObject("data")?.optString("text").orEmpty())
                                result = model.t("copied")
                            }
                        }
                        if (result.isNotEmpty()) Mix(result, size = 13, color = C.muted)
                    }
                }
            }
        }
    }
}

private fun groupLabel(group: JSONObject): String {
    val name = group.optString("name").ifEmpty { group.optString("id") }
    return if (group.optBoolean("locked")) "🔒 $name" else name
}

@Composable
private fun HeroCard(model: Model, ssid: String) {
    val connected = model.runtimeConnected
    val tint = if (connected) C.green else C.cyan
    SettingsCard {
        Row(Modifier.padding(14.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(
                Modifier.size(52.dp).clip(CircleShape)
                    .background(Brush.linearGradient(listOf(tint.copy(alpha = 0.28f), tint.copy(alpha = 0.10f)))),
                contentAlignment = Alignment.Center,
            ) {
                Glyph(if (connected) Icons.Filled.Shield else Icons.Filled.Build, 20.dp, tint)
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Mix(ssid.ifEmpty { model.t("more") }, size = 18, weight = FontWeight.Bold, maxLines = 1)
                Mix(model.t("toolsHint"), size = 12, color = C.muted, maxLines = 2)
                Mix(
                    model.t(if (connected) "connected" else "disconnected"),
                    size = 12, weight = FontWeight.SemiBold, color = if (connected) C.green else C.muted,
                )
            }
        }
    }
}

@Composable
private fun SnapshotStrip(model: Model, network: String) {
    val s = model.settings
    val (netIcon, netLabel) = when (network) {
        "wifi" -> Icons.Filled.Wifi to model.t("demandNetworkWifi")
        "ethernet" -> Icons.Filled.SettingsEthernet to model.t("demandNetworkEthernet")
        "cellular" -> Icons.Filled.SignalCellularAlt to model.t("demandNetworkCellular")
        "" -> Icons.Filled.Public to "—"
        else -> Icons.Filled.Public to model.t("networkOther")
    }
    val appsMode = s.optString("per_app_mode", "off")
    val appsOn = appsMode == "include" || appsMode == "exclude"
    val logLevel = s.optString("loglevel", "none")
    val logsOn = s.optBoolean("logging_enabled", true) && logLevel != "none"
    val logLabel = when (logLevel) {
        "error" -> model.t("logError")
        "warning" -> model.t("logWarning")
        "info" -> model.t("logInfo")
        "debug" -> model.t("logDebug")
        else -> model.t("logNone")
    }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        ToolTile(Modifier.weight(1f), netIcon, model.t("networkWifi"), netLabel, C.cyan)
        ToolTile(Modifier.weight(1f), Icons.Filled.Apps, model.t("apps"), if (appsOn) appsModeLabel(model) else model.t("diagNone"), if (appsOn) C.green else C.muted)
        ToolTile(Modifier.weight(1f), Icons.Outlined.Description, model.t("logs"), if (logsOn) logLabel else model.t("diagNone"), if (logsOn) C.speedUp else C.muted)
    }
}

@Composable
private fun ToolTile(modifier: Modifier, icon: ImageVector, title: String, value: String, tint: Color) {
    val shape = RoundedCornerShape(14.dp)
    Column(
        modifier.heightIn(min = 72.dp).clip(shape)
            .background(tint.copy(alpha = if (LocalLight.current) 0.07f else 0.10f))
            .border(1.dp, tint.copy(alpha = 0.22f), shape)
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Glyph(icon, 12.dp, tint)
            Mix(title, size = 11, weight = FontWeight.Medium, color = C.muted, maxLines = 1)
        }
        Mix(value, size = 12, weight = FontWeight.SemiBold, maxLines = 2)
    }
}

private class Shortcut(val icon: ImageVector, val title: String, val tint: Color, val action: () -> Unit)

@Composable
private fun NavGrid(items: List<Shortcut>) {
    val shape = RoundedCornerShape(16.dp)
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        items.chunked(2).forEach { pair ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                pair.forEach { item ->
                    Row(
                        Modifier.weight(1f).heightIn(min = 58.dp).clip(shape).background(C.cardElevated)
                            .border(1.dp, C.hairline, shape).quietClick(onClick = item.action).padding(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Box(Modifier.size(32.dp).clip(RoundedCornerShape(10.dp)).background(item.tint.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
                            Glyph(item.icon, 15.dp, item.tint)
                        }
                        Mix(item.title, size = 13, weight = FontWeight.SemiBold, maxLines = 2)
                    }
                }
                if (pair.size == 1) Spacer(Modifier.weight(1f))
            }
        }
    }
}
