package app.v2open.ui

import kotlinx.coroutines.flow.first
import android.Manifest
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ListAlt
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.Description
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.v2open.core.DeviceNet
import app.v2open.core.Model
import app.v2open.core.Sheet
import app.v2open.core.objects
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONObject

private const val ASKED_LOCATION = "diagLocationAsked"

/** Port of `DiagnosticsView`: health, network snapshot, Wi-Fi, interfaces, proxy, DNS, routes and files. */
@Composable
fun DiagnosticsScreen(model: Model) {
    val context = LocalContext.current
    var data by remember { mutableStateOf(JSONObject()) }
    var wifi by remember { mutableStateOf("" to "") }
    var tick by remember { mutableIntStateOf(0) }
    val prefs = remember { context.getSharedPreferences("ui", Context.MODE_PRIVATE) }
    val askLocation = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { tick++ }

    // `diagnostics` every 2 s like the Mac; Android's network facts are read off the main thread.
    LaunchedEffect(tick) {
        while (true) {
            // Paused while the app is off screen (it kept probing the network every 2 s).
            androidx.compose.runtime.snapshotFlow { model.foreground }.first { it }
            val device = withContext(Dispatchers.IO) { DeviceNet.collect(context) }
            wifi = withContext(Dispatchers.IO) { DeviceNet.wifi(context) }
            data = model.rpcNow("diagnostics", JSONObject().put("device", device)).optJSONObject("data") ?: JSONObject()
            delay(2000)
        }
    }

    val locationKey = when {
        DeviceNet.locationGranted(context) -> "locationGranted"
        prefs.getBoolean(ASKED_LOCATION, false) -> "locationDenied"
        else -> "locationNotDetermined"
    }
    val d = DiagData(model, data, wifi, locationKey)

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("diagnostics"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            HealthCard(model, d)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                StatusTile(d.networkIcon, model.t("networkWifi"), d.networkLabel, C.cyan, Modifier.weight(1f))
                StatusTile(Icons.Filled.Hub, model.t("demandInterface"), dash(d.str("interface")), C.accent, Modifier.weight(1f))
                StatusTile(Icons.Filled.AltRoute, model.t("defaultGateway"), dash(d.str("gateway")), C.speedUp, Modifier.weight(1f))
            }

            SettingsSectionLabel(model.t("loggingSettings"))
            SettingsCard {
                SettingsToggleRow(model.t("enableLogging"), model.t("loggingHint"), model.settings.optBoolean("logging_enabled", true)) {
                    model.set("logging_enabled", it)
                }
                SettingsDivider()
                SettingsNavRow(Icons.Filled.Hub, model.t("clashApi")) { model.push("clash_status") }
            }

            SettingsSectionLabel(model.t("networkWifi"))
            SettingsCard {
                Row(Modifier.padding(12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    CopyTile("SSID", d.ssid, C.cyan, Modifier.weight(1f)) { d.copy(d.ssid) }
                    CopyTile("BSSID", d.bssid, C.speedUp, Modifier.weight(1f)) { d.copy(d.bssid) }
                }
                SettingsDivider()
                Row(Modifier.padding(horizontal = 14.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Mix(model.t("locationPermission"), size = 13, color = C.muted, modifier = Modifier.weight(1f))
                    Badge(model.t(locationKey), d.locationTint)
                }
                SettingsDivider()
                val denied = locationKey == "locationDenied"
                SettingsNavRow(
                    if (denied) Icons.Filled.Settings else Icons.Filled.LocationOn,
                    if (denied) model.t("locationOpenSettings") else model.t("requestLocation"),
                    chevron = false,
                ) {
                    if (denied) {
                        runCatching {
                            context.startActivity(
                                Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null))
                                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                            )
                        }
                    } else {
                        prefs.edit().putBoolean(ASKED_LOCATION, true).apply()
                        askLocation.launch(Manifest.permission.ACCESS_FINE_LOCATION)
                    }
                    tick++
                }
            }

            SettingsSectionLabel(model.t("activeInterfaces"))
            SettingsCard {
                val rows = data.optJSONArray("iface_rows").objects()
                if (rows.isEmpty()) EmptyState(Icons.Filled.Lan, model.t("noInterfaces"))
                else Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    rows.forEach { IfaceRow(model, it) }
                }
            }

            SettingsSectionLabel(model.t("systemProxy"))
            SettingsCard {
                val info = data.optJSONObject("proxy_info") ?: JSONObject()
                val active = info.optBoolean("active")
                Row(Modifier.padding(horizontal = 14.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Mix(model.t("systemProxy"), size = 13, color = C.muted, modifier = Modifier.weight(1f))
                    Badge(if (active) model.t("proxyActive") else model.t("diagNone"), if (active) C.green else C.muted)
                }
                SettingsDivider()
                ProxyLine(d, model.t("proxyHttp"), summary(info.optJSONObject("http")))
                SettingsDivider()
                ProxyLine(d, model.t("proxyHttps"), summary(info.optJSONObject("https")))
                SettingsDivider()
                ProxyLine(d, model.t("proxySocks"), summary(info.optJSONObject("socks")))
                val pac = info.optJSONObject("pac")?.optString("url").orEmpty()
                if (pac.isNotEmpty()) {
                    SettingsDivider()
                    ProxyLine(d, model.t("proxyPac"), pac)
                }
                SettingsDivider()
                SettingsNavRow(Icons.Outlined.Description, model.t("showSystemProxyDetails")) { detailSheet(model, "proxy", data) }
            }

            SettingsSectionLabel(model.t("systemDns"))
            SettingsCard {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    DnsBlock(d, model.t("deviceDns"), d.list("dns_servers"), model.t("noDnsServers"))
                    KeyValue(model.t("activeVpnDns"), d.vpnDns) { d.copy(d.vpnDns) }
                    KeyValue(model.t("serverEndpoint"), d.endpoint) { d.copy(d.endpoint) }
                    DnsBlock(d, model.t("bootstrapServers"), d.list("bootstrap_servers"), model.t("noBootstrap"))
                }
            }

            SettingsSectionLabel(model.t("routeTable"))
            SettingsCard {
                Row(Modifier.padding(horizontal = 14.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Box(Modifier.size(32.dp).clip(RoundedCornerShape(10.dp)).background(C.cyan.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
                        Glyph(Icons.Filled.Route, 15.dp, C.cyan)
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        // Like the Mac: without parsed rows, count the lines of the raw table.
                        val routeCount = d.list("route_rows").size.takeIf { it > 0 } ?: d.str("routes").lines().count { it.isNotBlank() }
                        Mix("$routeCount ${model.t("routesSuffix")}", size = 15, weight = FontWeight.SemiBold)
                        val gateway = d.str("gateway")
                        Mix(
                            if (gateway.isEmpty()) model.t("deviceRoutingTable") else "${model.t("defaultGateway")} · $gateway",
                            size = 11, color = C.muted, maxLines = 1,
                        )
                    }
                }
                SettingsDivider()
                SettingsNavRow(Icons.AutoMirrored.Filled.ListAlt, model.t("showRoutingTable")) { detailSheet(model, "routes", data) }
            }

            SettingsSectionLabel(model.t("configFiles"))
            SettingsCard {
                val files = data.optJSONArray("files").objects()
                files.forEachIndexed { index, file ->
                    if (index > 0) SettingsDivider()
                    FileRow(model, file)
                }
                if (files.isNotEmpty()) SettingsDivider()
                SettingsNavRow(Icons.Filled.ManageSearch, model.t("showLiveConfig")) { detailSheet(model, "config", data) }
            }

            SheetActionButton(model.t("copyDiagnostics"), primary = true, icon = Icons.Filled.ContentCopy) { model.copy(d.report()) }
        }
    }
}

private fun dash(value: String) = value.trim().ifEmpty { "—" }

private fun summary(item: JSONObject?): String {
    if (item == null) return ""
    item.optString("summary").takeIf { it.isNotEmpty() }?.let { return it }
    if (item.optBoolean("enabled")) {
        val host = item.optString("host")
        val port = item.optString("port")
        if (host.isNotEmpty()) return if (port.isEmpty()) host else "$host:$port"
    }
    return ""
}

/** The values `DiagnosticsView` derives from the `diagnostics` reply. */
private class DiagData(val model: Model, val data: JSONObject, wifi: Pair<String, String>, val locationKey: String) {
    fun str(key: String) = data.optString(key)
    fun list(key: String): List<String> {
        val array = data.optJSONArray(key) ?: return emptyList()
        return (0 until array.length()).map { array.optString(it) }.filter { it.isNotEmpty() }
    }

    val connected = if (data.has("connected")) data.optBoolean("connected") else model.runtime.optBoolean("connected")
    val connecting = (str("phase").ifEmpty { model.runtime.optString("phase", "idle") }) == "connecting"
    val healthTitle = when {
        connected -> model.t("connected")
        connecting -> model.t("connecting")
        else -> model.t("disconnected")
    }
    val healthSubtitle = listOf(str("profile"), str("engine"), str("profile_proto")).map { it.trim() }.filter { it.isNotEmpty() }
        .joinToString(" · ").ifEmpty { model.t("diagNone") }

    val networkLabel = when (str("network")) {
        "wifi" -> model.t("demandNetworkWifi")
        "ethernet" -> model.t("demandNetworkEthernet")
        "cellular" -> model.t("demandNetworkCellular")
        "" -> "—"
        else -> model.t("networkOther")
    }
    val networkIcon: ImageVector = when (str("network")) {
        "wifi" -> Icons.Filled.Wifi
        "ethernet" -> Icons.Filled.SettingsEthernet
        "cellular" -> Icons.Filled.SignalCellularAlt
        else -> Icons.Filled.Lan
    }

    val ssid = wifi.first.ifEmpty { str("ssid") }.ifEmpty { if (locationKey == "locationGranted") model.t("wifiUnavailable") else "—" }
    val bssid = wifi.second.ifEmpty {
        when (locationKey) {
            "locationDenied" -> model.t("locationPermissionDenied")
            "locationGranted" -> model.t("wifiUnavailable")
            else -> model.t("locationPermissionRequired")
        }
    }

    val vpnDns: String = run {
        val name = str("vpn_dns_name")
        val uri = str("vpn_dns")
        if (name.isNotEmpty() && uri.isNotEmpty()) "$name · $uri" else uri.ifEmpty { name }
    }
    val endpoint: String = run {
        val endpoint = str("endpoint")
        val proto = str("profile_proto")
        if (endpoint.isEmpty()) str("profile") else if (proto.isEmpty()) endpoint else "$proto · $endpoint"
    }

    fun copy(text: String) {
        val value = text.trim()
        if (value.isEmpty() || value == "—" || value == model.t("diagNone")) return
        model.copy(value)
    }

    fun report(): String {
        val ifaces = data.optJSONArray("iface_rows").objects().joinToString("\n") { row ->
            listOf(row.optString("name"), row.optString("ipv4"), row.optString("ipv6")).filter { it.isNotEmpty() }.joinToString(" ")
        }
        val files = data.optJSONArray("files").objects().joinToString("\n") { "${it.optString("name")}=${it.optString("path")}" }
        val tun = data.optJSONObject("tun") ?: JSONObject()
        return listOf(
            "status=$healthTitle",
            "profile=${str("profile")}",
            "endpoint=$endpoint",
            "engine=${str("engine")}",
            "core=${str("core")}",
            "ssid=$ssid",
            "bssid=$bssid",
            "network=${str("network")}",
            "iface=${str("interface")}",
            "gateway=${str("gateway")}",
            "tun=${tun.optString("name")} ${tun.optString("ipv4")}",
            "hwid=${str("hwid")}",
            "vpn_dns=$vpnDns",
            "device_dns=${list("dns_servers").joinToString(", ")}",
            "bootstrap=${list("bootstrap_servers").joinToString(", ")}",
            "proxy=\n${str("proxy")}",
            "ifaces=\n$ifaces",
            "routes=\n${str("routes")}",
            "files=\n$files",
            "live=\n${str("config")}",
        ).joinToString("\n")
    }

    val locationTint: Color
        get() = when (locationKey) {
            "locationGranted" -> C.green
            "locationDenied" -> C.pingBad
            else -> C.pingWarn
        }
}

@Composable
private fun HealthCard(model: Model, d: DiagData) {
    val tint = when {
        d.connected -> C.green
        d.connecting -> C.pingWarn
        else -> C.muted
    }
    SettingsCard {
        Row(
            Modifier.fillMaxWidth().quietClick { model.copy(d.report()) }.padding(14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                Modifier.size(52.dp).clip(CircleShape).background(Brush.linearGradient(listOf(tint.copy(alpha = 0.28f), tint.copy(alpha = 0.10f)))),
                contentAlignment = Alignment.Center,
            ) {
                Glyph(if (d.connected) Icons.Filled.Verified else if (d.connecting) Icons.Filled.Schedule else Icons.Filled.WifiOff, 20.dp, tint)
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Mix(d.healthTitle, size = 18, weight = FontWeight.Bold, color = tint)
                Mix(d.healthSubtitle, size = 12, weight = FontWeight.Medium, color = C.muted, maxLines = 2)
                val core = d.str("core")
                if (core.isNotEmpty()) Mix(core, size = 11, color = C.muted, maxLines = 1)
            }
            Glyph(Icons.Filled.ContentCopy, 12.dp, C.muted.copy(alpha = 0.7f))
        }
    }
}

@Composable
private fun Ltr(content: @Composable () -> Unit) = CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr, content = content)

@Composable
private fun StatusTile(icon: ImageVector, title: String, value: String, tint: Color, modifier: Modifier) {
    val shape = RoundedCornerShape(14.dp)
    Column(
        modifier.heightIn(min = 72.dp).clip(shape).background(tint.copy(alpha = if (LocalLight.current) 0.07f else 0.10f))
            .border(1.dp, tint.copy(alpha = 0.22f), shape).padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Glyph(icon, 12.dp, tint)
            Mix(title, size = 11, weight = FontWeight.Medium, color = C.muted, maxLines = 1)
        }
        Ltr { BasicText(value, style = interStyle(13, FontWeight.SemiBold, C.text), maxLines = 2, overflow = TextOverflow.Ellipsis) }
    }
}

@Composable
private fun CopyTile(title: String, value: String, tint: Color, modifier: Modifier, onClick: () -> Unit) {
    val shape = RoundedCornerShape(14.dp)
    Column(
        modifier.heightIn(min = 64.dp).clip(shape).background(tint.copy(alpha = if (LocalLight.current) 0.07f else 0.10f))
            .border(1.dp, tint.copy(alpha = 0.22f), shape).quietClick(onClick = onClick).padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Mix(title, size = 11, weight = FontWeight.Medium, color = C.muted)
        // SSID / BSSID stay left to right in Persian and Arabic, as on the Mac (MAC addresses reorder otherwise).
        Ltr { Mix(value, size = 13, weight = FontWeight.SemiBold, maxLines = 2, modifier = Modifier.fillMaxWidth()) }
    }
}

@Composable
private fun Badge(text: String, tint: Color) {
    Box(Modifier.height(22.dp).clip(CircleShape).background(tint.copy(alpha = 0.14f)).padding(horizontal = 8.dp), contentAlignment = Alignment.Center) {
        Mix(text, size = 12, weight = FontWeight.SemiBold, color = tint, maxLines = 1)
    }
}

@Composable
private fun ProxyLine(d: DiagData, title: String, value: String) {
    Row(
        Modifier.fillMaxWidth().quietClick { d.copy(value) }.padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Mix(title, size = 13, color = C.muted, modifier = Modifier.weight(1f))
        Ltr {
            Mix(value.ifEmpty { d.model.t("diagNone") }, size = 13, weight = FontWeight.SemiBold, color = if (value.isEmpty()) C.muted else C.text, maxLines = 1)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DnsBlock(d: DiagData, title: String, values: List<String>, empty: String) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Mix(title, size = 12, weight = FontWeight.SemiBold, color = C.muted)
        if (values.isEmpty()) Mix(empty, size = 13, color = C.muted)
        else Ltr {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                for (value in values) {
                    Box(
                        Modifier.height(26.dp).clip(CircleShape).background(C.cyan.copy(alpha = 0.12f)).quietClick { d.copy(value) }
                            .padding(horizontal = 8.dp),
                        contentAlignment = Alignment.Center,
                    ) { BasicText(value, style = interStyle(11, FontWeight.SemiBold, C.cyan), maxLines = 1) }
                }
            }
        }
    }
}

@Composable
private fun KeyValue(title: String, value: String, onClick: () -> Unit) {
    Column(Modifier.fillMaxWidth().quietClick(onClick = onClick), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Mix(title, size = 12, weight = FontWeight.SemiBold, color = C.muted)
        Ltr { Mix(value.ifEmpty { "—" }, size = 13, weight = FontWeight.SemiBold, modifier = Modifier.fillMaxWidth()) }
    }
}

@Composable
private fun IfaceRow(model: Model, row: JSONObject) {
    val name = row.optString("name")
    val kind = row.optString("kind")
    val ipv4 = row.optString("ipv4")
    val ipv6 = row.optString("ipv6")
    val active = row.optString("status", "active") == "active"
    val tint = when (kind) {
        "tun" -> C.cyan
        "wifi" -> C.green
        else -> C.speedUp
    }
    val icon = when (kind) {
        "wifi" -> Icons.Filled.Wifi
        "tun" -> Icons.Filled.Shield
        "ethernet" -> Icons.Filled.SettingsEthernet
        "cellular" -> Icons.Filled.SignalCellularAlt
        else -> Icons.Filled.Lan
    }
    Row(
        Modifier.fillMaxWidth().alpha(if (active) 1f else 0.6f).clip(RoundedCornerShape(12.dp)).background(C.overlay.copy(alpha = 0.04f))
            .quietClick { model.copy(listOf(name, ipv4, ipv6).filter { it.isNotEmpty() }.joinToString(" ")) }
            .padding(10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(Modifier.size(32.dp).clip(RoundedCornerShape(10.dp)).background(tint.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
            Glyph(icon, 14.dp, tint)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Mix(name, size = 13, weight = FontWeight.SemiBold)
                if (kind == "tun") {
                    Box(Modifier.height(16.dp).clip(CircleShape).background(C.cyan.copy(alpha = 0.14f)).padding(horizontal = 6.dp), contentAlignment = Alignment.Center) {
                        Mix("TUN", size = 10, weight = FontWeight.Bold, color = C.cyan)
                    }
                }
            }
            Ltr {
                Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    if (ipv4.isNotEmpty()) BasicText(ipv4, style = interStyle(11, FontWeight.Medium, C.muted))
                    if (ipv6.isNotEmpty()) BasicText(ipv6, style = interStyle(11, FontWeight.Medium, C.muted), maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
        Box(Modifier.size(7.dp).clip(CircleShape).background(if (active) C.green else C.muted))
    }
}

/** On the Mac a file opens Finder; a phone has no file browser for the app's folder, so the row copies the path. */
@Composable
private fun FileRow(model: Model, file: JSONObject) {
    val name = file.optString("name")
    val exists = file.optBoolean("exists")
    val tint = if (exists) C.cyan else C.muted
    Row(
        Modifier.fillMaxWidth().quietClick { model.copy(file.optString("path")) }.padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(32.dp).clip(RoundedCornerShape(10.dp)).background(tint.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
            Glyph(if (name.endsWith(".log")) Icons.Outlined.Description else Icons.Filled.InsertDriveFile, 15.dp, tint)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Mix(name, size = 14, weight = FontWeight.SemiBold)
            Mix(if (exists) "\u2066${formatBytes(file.optLong("size"))}\u2069" else model.t("fileMissing"), size = 11, color = C.muted)
        }
        Glyph(Icons.Filled.ContentCopy, 12.dp, C.muted.copy(alpha = 0.7f))
    }
}

@Composable
private fun EmptyState(icon: ImageVector, text: String) {
    Column(Modifier.fillMaxWidth().padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Box(Modifier.size(40.dp).clip(RoundedCornerShape(12.dp)).background(C.cyan.copy(alpha = 0.14f)), contentAlignment = Alignment.Center) {
            Glyph(icon, 17.dp, C.cyan)
        }
        Mix(text, size = 13, color = C.muted)
    }
}

/** `DiagnosticsDetailSheet`: system proxy details, the routing table or the live config. */
private fun detailSheet(model: Model, kind: String, data: JSONObject) {
    val none = model.t("diagNone")
    val title = when (kind) {
        "proxy" -> model.t("systemProxyDetails")
        "routes" -> model.t("deviceRoutingTable")
        else -> model.t("showLiveConfig")
    }
    val text = when (kind) {
        "proxy" -> {
            val info = data.optJSONObject("proxy_info")
            if (info != null) {
                val pac = info.optJSONObject("pac")?.optString("url").orEmpty()
                val formatted = listOf(
                    "HTTP  ${summary(info.optJSONObject("http")).ifEmpty { none }}",
                    "HTTPS ${summary(info.optJSONObject("https")).ifEmpty { none }}",
                    "SOCKS ${summary(info.optJSONObject("socks")).ifEmpty { none }}",
                    "PAC   ${pac.ifEmpty { none }}",
                ).joinToString("\n")
                val raw = data.optString("proxy").trim()
                if (raw.isEmpty()) formatted else "$formatted\n\n$raw"
            } else data.optString("proxy").trim().ifEmpty { model.t("noSystemProxy") }
        }
        "routes" -> {
            val rows = data.optJSONArray("route_rows")
            if (rows != null && rows.length() > 0) (0 until rows.length()).joinToString("\n") { rows.optString(it) }
            else data.optString("routes").trim().ifEmpty { "—" }
        }
        else -> data.optString("config")
    }
    model.sheet = Sheet.Custom("diag_$kind") {
        SheetHeader(title, close = { model.sheet = null })
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Box(Modifier.fillMaxWidth().heightIn(max = 280.dp).verticalScroll(rememberScrollState()).padding(bottom = 12.dp)) {
                Ltr { BasicText(text, Modifier.fillMaxWidth(), style = interStyle(12, FontWeight.Medium, C.muted)) }
            }
            SheetActionButton(model.t("copyDiagnostics"), icon = Icons.Filled.ContentCopy) { model.copy(text) }
            SheetActionButton(model.t("cancel")) { model.sheet = null }
        }
    }
}
