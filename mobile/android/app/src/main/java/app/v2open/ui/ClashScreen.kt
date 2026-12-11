package app.v2open.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.Cancel
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject

/**
 * Port of the Mac `ClashStatusView` ("clash_status"): the running sing-box's Clash API, refreshed
 * every 3 s while the page is open. Proxy groups can be switched and pinged; connections can be
 * searched, filtered, sorted and closed. The calls go through the core (`clash_*` RPCs).
 */
@Composable
fun ClashScreen(model: Model) {
    var data by remember { mutableStateOf(JSONObject()) }
    val delays = remember { mutableStateMapOf<String, Int>() }
    var busy by remember { mutableStateOf("") }
    var search by remember { mutableStateOf("") }
    var filter by remember { mutableStateOf("all") }
    var sort by remember { mutableStateOf("recent") }
    val history = remember { mutableStateListOf<Pair<Double, Double>>() }
    var lastTotals by remember { mutableStateOf<Triple<Long, Long, Long>?>(null) }
    val speeds = remember { mutableStateMapOf<String, Pair<Long, Long>>() }
    val lastBytes = remember { mutableMapOf<String, Triple<Long, Long, Long>>() }
    val scope = rememberCoroutineScope()

    fun apply(next: JSONObject) {
        data = next
        val now = System.currentTimeMillis()
        val up = next.optLong("upload_total")
        val down = next.optLong("download_total")
        lastTotals?.let { (u, d, at) ->
            val dt = (now - at) / 1000.0
            if (dt > 0.5) {
                history += ((down - d).coerceAtLeast(0) / dt / 1_000_000) to ((up - u).coerceAtLeast(0) / dt / 1_000_000)
                while (history.size > 40) history.removeAt(0)
            }
        }
        lastTotals = Triple(up, down, now)
        val rows = next.optJSONArray("connections") ?: JSONArray()
        for (i in 0 until rows.length()) {
            val row = rows.optJSONObject(i) ?: continue
            val id = row.optString("id")
            if (id.isEmpty()) continue
            val u = row.optLong("upload")
            val d = row.optLong("download")
            lastBytes[id]?.let { (pu, pd, at) ->
                val dt = (now - at) / 1000.0
                if (dt > 0.2) speeds[id] = ((u - pu).coerceAtLeast(0) / dt).toLong() to ((d - pd).coerceAtLeast(0) / dt).toLong()
            }
            lastBytes[id] = Triple(u, d, now)
        }
    }

    suspend fun load(method: String = "clash_status", args: JSONObject = JSONObject()) {
        val response = model.rpcNow(method, args)
        if (response.optBoolean("ok")) response.optJSONObject("data")?.let { apply(it) }
        else model.showToast(response.optString("error").ifEmpty { model.t("failed") }, app.v2open.core.ToastTone.Error)
    }

    LaunchedEffect(Unit) {
        while (true) {
            if (model.foreground) load()
            delay(3000)
        }
    }

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("clashApi"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).imePadding()
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            val connected = data.optBoolean("connected")
            SettingsCard {
                InfoRow("Port", data.optInt("port").takeIf { it > 0 }?.toString() ?: "-")
                SettingsDivider()
                InfoRow(model.t("connected"), model.t(if (connected) "connected" else "disconnected"))
                SettingsDivider()
                InfoRow(model.t("upload"), formatBytes(data.optLong("upload_total")))
                SettingsDivider()
                InfoRow(model.t("download"), formatBytes(data.optLong("download_total")))
            }

            if (history.size > 1) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    SettingsSectionLabel(model.t("clashTrafficHistory"))
                    SettingsCard {
                        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            TrafficChart(history.toList(), Modifier.fillMaxWidth().height(120.dp))
                            Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                                Mix("↓ ${model.t("download")}", size = 11, color = C.cyan)
                                Mix("↑ ${model.t("upload")}", size = 11, color = C.speedUp)
                                Spacer(Modifier.weight(1f))
                                Mix(model.t("unitMBps"), size = 11, color = C.muted)
                            }
                        }
                    }
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("clashProxies"))
                SettingsCard {
                    val proxies = data.optJSONObject("proxies") ?: JSONObject()
                    val names = proxies.keys().asSequence().toList().sorted()
                    if (names.isEmpty()) Mix(model.t("empty"), size = 13, color = C.muted, modifier = Modifier.padding(14.dp))
                    names.forEachIndexed { index, name ->
                        if (index > 0) SettingsDivider()
                        ProxyRow(model, name, proxies.optJSONObject(name) ?: JSONObject(), delays[name], busy == name,
                            onDelay = {
                                busy = name
                                scope.launch {
                                    val reply = model.rpcNow("clash_delay", JSONObject().put("name", name))
                                    reply.optJSONObject("data")?.optInt("delay")?.takeIf { it > 0 }?.let { delays[name] = it }
                                    busy = ""
                                }
                            },
                            onSelect = { option -> scope.launch { load("clash_select", JSONObject().put("group", name).put("name", option)) } },
                        )
                    }
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("clashConnections"))
                SettingsCard {
                    Column(Modifier.padding(start = 12.dp, end = 12.dp, top = 10.dp)) {
                        V2Field("", search, { search = it }, Icons.Filled.Search, placeholder = model.t("search"))
                    }
                    Chips(
                        listOf("all" to "clashFilterAll", "tcp" to "clashFilterTcp", "udp" to "clashFilterUdp", "direct" to "clashFilterDirect", "proxy" to "clashFilterProxy")
                            .map { it.first to model.t(it.second) },
                        filter,
                    ) { filter = it }
                    Chips(
                        listOf("recent" to model.t("clashSortRecent"), "download" to model.t("clashSortDownload"), "upload" to model.t("clashSortUpload")),
                        sort,
                    ) { sort = it }
                    val rows = clashConnections(data.optJSONArray("connections") ?: JSONArray(), search, filter, sort)
                    if (rows.isEmpty()) Mix(model.t("clashNoMatch"), size = 13, color = C.muted, modifier = Modifier.padding(14.dp))
                    rows.forEachIndexed { index, row ->
                        if (index > 0) SettingsDivider()
                        ConnectionRow(model, row, speeds[row.optString("id")]) {
                            scope.launch { load("clash_close", JSONObject().put("id", row.optString("id"))) }
                        }
                    }
                }
            }

            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SheetActionButton(model.t("update"), Modifier.weight(1f), primary = true, icon = Icons.Filled.Refresh) { scope.launch { load() } }
                SheetActionButton(model.t("closeAll"), Modifier.weight(1f), danger = true, icon = Icons.Outlined.Cancel) {
                    scope.launch { load("clash_close", JSONObject().put("id", "")) }
                }
            }
        }
    }
}

/** Search, filter (`all` / `tcp` / `udp` / `direct` / `proxy`) and sort, as the Mac `filteredConnections`. Pure, unit tested. */
fun clashConnections(all: JSONArray, search: String, filter: String, sort: String): List<JSONObject> {
    var rows = (0 until all.length()).mapNotNull { all.optJSONObject(it) }
    val query = search.trim().lowercase()
    if (query.isNotEmpty()) rows = rows.filter { row ->
        val chains = row.optJSONArray("chains")?.let { c -> (0 until c.length()).joinToString(" ") { c.optString(it) } }.orEmpty()
        listOf(row.optString("host"), row.optString("process"), row.optString("rule"), row.optString("rulePayload"), row.optString("network"), chains)
            .joinToString(" ").lowercase().contains(query)
    }
    fun direct(row: JSONObject): Boolean {
        val chains = row.optJSONArray("chains") ?: return false
        if (chains.length() == 0) return false
        return (0 until chains.length()).all { chains.optString(it).uppercase().contains("DIRECT") }
    }
    rows = when (filter) {
        "tcp" -> rows.filter { it.optString("network").equals("tcp", true) }
        "udp" -> rows.filter { it.optString("network").equals("udp", true) }
        "direct" -> rows.filter(::direct)
        "proxy" -> rows.filterNot(::direct)
        else -> rows
    }
    val key = when (sort) { "download" -> "download"; "upload" -> "upload"; else -> "start" }
    return rows.sortedByDescending { it.optLong(key) }
}

@Composable
private fun InfoRow(title: String, value: String) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 11.dp), verticalAlignment = Alignment.CenterVertically) {
        Mix(title, size = 13, color = C.muted)
        Spacer(Modifier.weight(1f))
        // Numbers and units stay left to right in Persian and Arabic ("0 B", not "B 0").
        Mix("\u2066$value\u2069", size = 13, weight = FontWeight.SemiBold)
    }
}

@Composable
private fun Chips(options: List<Pair<String, String>>, value: String, onPick: (String) -> Unit) {
    Row(
        Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        for ((key, title) in options) {
            val on = key == value
            Box(
                Modifier.clip(CircleShape).background(if (on) C.cyan else C.overlay.copy(alpha = 0.08f))
                    .quietClick { onPick(key) }.padding(horizontal = 12.dp, vertical = 7.dp),
            ) { Mix(title, size = 12, weight = if (on) FontWeight.Bold else FontWeight.Medium, color = if (on) C.onAccent else C.text, maxLines = 1) }
        }
    }
}

@Composable
private fun ProxyRow(model: Model, name: String, item: JSONObject, measured: Int?, busy: Boolean, onDelay: () -> Unit, onSelect: (String) -> Unit) {
    val kind = item.optString("type")
    val now = item.optString("now")
    val all = item.optJSONArray("all")?.let { a -> (0 until a.length()).map { a.optString(it) } }.orEmpty()
    val history = item.optJSONArray("history")
    val delay = measured ?: history?.optJSONObject(history.length() - 1)?.optInt("delay") ?: 0
    Column(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Mix(name, size = 13, weight = FontWeight.SemiBold, maxLines = 1)
                Mix(listOf(kind, now).filter { it.isNotEmpty() }.joinToString("  ·  "), size = 11, color = C.muted, maxLines = 1)
            }
            if (delay > 0) Mix("$delay ms", size = 11, weight = FontWeight.SemiBold, color = C.cyan)
            Box(Modifier.size(40.dp).clip(CircleShape).quietClick(enabled = !busy, onClick = onDelay), contentAlignment = Alignment.Center) {
                Glyph(if (busy) Icons.Filled.HourglassTop else Icons.Filled.Timer, 16.dp, C.cyan, description = model.t("pingLabel"))
            }
        }
        if (all.isNotEmpty()) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for (option in all) {
                val on = option == now
                Box(
                    Modifier.clip(CircleShape).background(if (on) C.cyan else C.overlay.copy(alpha = 0.08f))
                        .quietClick { if (!on) onSelect(option) }.padding(horizontal = 10.dp, vertical = 6.dp),
                ) { Mix(option, size = 11, weight = if (on) FontWeight.Bold else FontWeight.Medium, color = if (on) C.onAccent else C.text, maxLines = 1) }
            }
        }
    }
}

@Composable
private fun ConnectionRow(model: Model, item: JSONObject, speed: Pair<Long, Long>?, onClose: () -> Unit) {
    val rule = item.optString("rule")
    val payload = item.optString("rulePayload")
    val chains = item.optJSONArray("chains")?.let { c -> (0 until c.length()).joinToString(" → ") { c.optString(it) } }.orEmpty()
    Column(Modifier.fillMaxWidth().padding(start = 14.dp, end = 4.dp, top = 8.dp, bottom = 8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(verticalAlignment = Alignment.Top) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Mix(item.optString("host").ifEmpty { "-" }, size = 13, weight = FontWeight.SemiBold, maxLines = 1)
                Mix(listOf(item.optString("network"), item.optString("process")).filter { it.isNotEmpty() }.joinToString(" · "), size = 11, color = C.muted, maxLines = 1)
            }
            Box(Modifier.size(40.dp).clip(CircleShape).quietClick(onClick = onClose), contentAlignment = Alignment.Center) {
                Glyph(Icons.Outlined.Cancel, 16.dp, C.muted, description = model.t("cancel"))
            }
        }
        if (rule.isNotEmpty() || payload.isNotEmpty()) Mix("${model.t("clashRule")}: $rule${if (payload.isEmpty()) "" else " / $payload"}", size = 11, color = C.muted)
        if (chains.isNotEmpty()) Mix("${model.t("clashChains")}: $chains", size = 11, color = C.muted)
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Mix("↑ ${formatBytes(item.optLong("upload"))}", size = 11, color = C.muted)
            Mix("↓ ${formatBytes(item.optLong("download"))}", size = 11, color = C.muted)
            if (speed != null && (speed.first > 0 || speed.second > 0)) {
                Mix("${model.t("clashSpeed")}: ↑${formatBps(speed.first)} ↓${formatBps(speed.second)}", size = 11, color = C.cyan)
            }
        }
    }
}

/** Download (cyan) and upload (violet) MB/s, the Mac's line chart without axes. */
@Composable
private fun TrafficChart(samples: List<Pair<Double, Double>>, modifier: Modifier) {
    val down = C.cyan
    val up = C.speedUp
    val grid = C.line
    Canvas(modifier) {
        val top = maxOf(0.01, samples.maxOf { maxOf(it.first, it.second) })
        val step = size.width / (samples.size - 1).coerceAtLeast(1)
        for (i in 0..2) {
            val y = size.height * i / 2f
            drawLine(grid, Offset(0f, y), Offset(size.width, y), strokeWidth = 1f)
        }
        fun line(pick: (Pair<Double, Double>) -> Double, color: Color) {
            val path = Path()
            samples.forEachIndexed { i, s ->
                val x = i * step
                val y = (size.height * (1 - pick(s) / top)).toFloat()
                if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            drawPath(path, color, style = Stroke(width = 2.dp.toPx()))
        }
        line({ it.first }, down)
        line({ it.second }, up)
    }
}
