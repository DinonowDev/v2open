package app.v2open.ui

import androidx.compose.runtime.produceState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.FormatAlignLeft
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
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import app.v2open.core.ToastTone
import kotlinx.coroutines.delay
import org.json.JSONObject

/** [title] is shown as is when [titleKey] is empty (a name, not a word to translate). */
private data class LogTab(val id: String, val titleKey: String, val icon: ImageVector, val title: String = "")

/**
 * The Mac's error / access / DNS / sidecar tabs. On Android the only sidecar is the xray that
 * fronts the tunnel (`xray-*.log`), so that tab is called Xray.
 */
private val LOG_TABS = listOf(
    LogTab("error", "logErrorTab", Icons.Filled.Warning),
    LogTab("access", "logAccessTab", Icons.Filled.SwapHoriz),
    LogTab("dns", "logDnsTab", Icons.Filled.Public),
    LogTab("sidecar", "", Icons.Filled.GraphicEq, title = "Xray"),
)

private fun Model.tabTitle(tab: LogTab) = if (tab.titleKey.isEmpty()) tab.title else t(tab.titleKey)

/**
 * Keyword fallback of the Mac `LogClassifier` (the Mac trains a CoreML model first and uses
 * these same rules when it cannot): one label for the shown text.
 */
fun classifyLog(text: String): String {
    val lower = text.trim().lowercase()
    if (lower.isEmpty()) return "info"
    return when {
        "dns" in lower || "doh" in lower || "dot" in lower || ("query" in lower && "a " in lower) -> "dns"
        "inbound" in lower || "accepted" in lower || ("from " in lower && ("tcp" in lower || "udp" in lower)) -> "access"
        "error" in lower || "fatal" in lower || "failed" in lower || "panic" in lower -> "error"
        "warn" in lower || "deprecated" in lower -> "warning"
        "debug" in lower || "trace" in lower -> "debug"
        else -> "info"
    }
}

/** Same filter as the Mac: search text and level, both case-insensitive. */
fun filterLog(text: String, query: String, level: String): String {
    val q = query.trim().lowercase()
    return text.split('\n').filter { line ->
        val raw = line.lowercase()
        (q.isEmpty() || q in raw) && (level == "all" || level in raw)
    }.joinToString("\n")
}

/** Port of `LogsView`: logging switch and level, per-kind tabs, filters, live refresh, copy/export/clear. */
@Composable
fun LogsScreen(model: Model) {
    var kind by rememberSaveable { mutableStateOf("error") }
    var query by rememberSaveable { mutableStateOf("") }
    var level by rememberSaveable { mutableStateOf("all") }
    var live by rememberSaveable { mutableStateOf(true) }
    var data by remember { mutableStateOf(JSONObject()) }
    var reloads by remember { mutableIntStateOf(0) }

    LaunchedEffect(kind, live, reloads) {
        while (true) {
            // Not while the app is off screen: this loop kept reading the log every 2 s in the background.
            androidx.compose.runtime.snapshotFlow { model.foreground }.first { it }
            val fresh = model.rpcNow("logs", JSONObject().put("kind", kind)).optJSONObject("data") ?: JSONObject()
            // Same text: keep the old object, so nothing below is filtered or highlighted again.
            if (fresh.optString("text") != data.optString("text") || fresh.length() != data.length()) data = fresh
            if (!live) break
            delay(2000)
        }
    }

    val text = data.optString("text")
    // Filtering (and highlighting, in LogCard) runs off the main thread and only when its input changes.
    val shown by produceState(if (query.isBlank() && level == "all") text else "", text, query, level) {
        value = withContext(Dispatchers.Default) { filterLog(text, query, level) }
    }
    val empty = shown.isBlank()
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/plain")) { uri ->
        if (uri != null) model.writeTo(uri, shown)
    }

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("logs"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).imePadding()
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 4.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            HeroCard(model, kind, data, shown, empty)
            LoggingCard(model)
            TabStripRow(model, kind) { kind = it }
            LevelChips(model, level) { level = it }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                LiveChip(model.t("logAutoRefresh"), live) { live = !live }
                Spacer(Modifier.weight(1f))
                IconTool(Icons.Outlined.IosShare, enabled = !empty) { export.launch("$kind.log") }
                IconTool(Icons.Outlined.ContentCopy, enabled = !empty) { model.copy(shown) }
                // xray keeps its log open while it runs, so its tab is not cleared (the Mac does not clear it either).
                IconTool(Icons.Outlined.DeleteOutline, enabled = kind != "sidecar") {
                    model.call("clear_logs", ok = model.t("saved")) { reloads++ }
                }
            }
            V2Field("", query, { query = it }, icon = Icons.Filled.Search, placeholder = model.t("search"))
            LogCard(model, shown, empty)
        }
    }
}

@Composable
private fun heroTint(model: Model, kind: String): Color = when {
    !model.settings.optBoolean("logging_enabled", true) -> C.muted
    kind == "error" -> C.pingBad
    kind == "access" -> C.speedUp
    kind == "dns" -> C.cyan
    else -> C.green
}

private fun levelLabel(model: Model, value: String) = when (value) {
    "error" -> model.t("logError")
    "warning" -> model.t("logWarning")
    "info" -> model.t("logInfo")
    "debug" -> model.t("logDebug")
    else -> model.t("logNone")
}

@Composable
private fun HeroCard(model: Model, kind: String, data: JSONObject, shown: String, empty: Boolean) {
    val tab = LOG_TABS.firstOrNull { it.id == kind } ?: LOG_TABS[0]
    val tint = heroTint(model, kind)
    val exists = data.optBoolean("exists")
    val size = data.optLong("size")
    SettingsCard {
        Row(Modifier.fillMaxWidth().padding(14.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(
                Modifier.size(52.dp).clip(CircleShape).background(Brush.linearGradient(listOf(tint.copy(alpha = 0.28f), tint.copy(alpha = 0.10f)))),
                contentAlignment = Alignment.Center,
            ) { Glyph(tab.icon, 20.dp, tint) }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Mix(model.tabTitle(tab), size = 18, weight = FontWeight.Bold, maxLines = 1)
                Mix(
                    if (empty) model.t("logEmptyHint") else "${model.t("logClassified")} · ${classifyLog(shown)}",
                    size = 12, color = C.muted, maxLines = 2,
                )
            }
            val badge = if (exists) C.green else C.muted
            Box(Modifier.clip(RoundedCornerShape(percent = 50)).background(badge.copy(alpha = 0.14f)).padding(horizontal = 8.dp, vertical = 3.dp)) {
                Mix(model.t(if (exists) "fileExists" else "fileMissing"), size = 11, weight = FontWeight.SemiBold, color = badge, maxLines = 1)
            }
        }
        Row(Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, bottom = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            LogStat(Icons.AutoMirrored.Filled.FormatAlignLeft, model.t("logLines"), (data.optInt("lines").takeIf { it > 0 } ?: data.optString("text").lines().count { it.isNotBlank() }).toString(), C.cyan)
            LogStat(Icons.Outlined.Storage, model.t("logSize"), if (size == 0L) "—" else formatBytes(size), C.speedUp)
            LogStat(Icons.Filled.Tune, model.t("log"), levelLabel(model, model.settings.optString("loglevel", "none")), C.accent)
        }
    }
}

@Composable
private fun RowScope.LogStat(icon: ImageVector, title: String, value: String, tint: Color) {
    Column(
        Modifier.weight(1f).clip(RoundedCornerShape(12.dp)).background(tint.copy(alpha = if (LocalLight.current) 0.07f else 0.10f)).padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
            Glyph(icon, 11.dp, tint)
            Mix(title, size = 10, weight = FontWeight.Medium, color = C.muted, maxLines = 1)
        }
        Mix(value, size = 13, weight = FontWeight.SemiBold, maxLines = 1)
    }
}

@Composable
private fun LoggingCard(model: Model) {
    val s = model.settings
    SettingsCard {
        SettingsToggleRow(model.t("enableLogging"), hint = model.t("loggingHint"), isOn = s.optBoolean("logging_enabled", true)) {
            model.set("logging_enabled", it)
        }
        SettingsDivider()
        SettingsSelectRow(
            model.t("log"), Icons.AutoMirrored.Filled.FormatAlignLeft, s.optString("loglevel", "none"),
            listOf("none", "error", "warning", "info", "debug").map { it to levelLabel(model, it) },
        ) { model.set("loglevel", it) }
    }
}

@Composable
private fun TabStripRow(model: Model, kind: String, onPick: (String) -> Unit) {
    val shape = RoundedCornerShape(16.dp)
    Row(Modifier.fillMaxWidth().clip(shape).background(C.cardElevated).border(1.dp, C.hairline, shape)) {
        LOG_TABS.forEach { tab ->
            val on = kind == tab.id
            Column(
                Modifier.weight(1f).background(if (on) C.cyan.copy(alpha = if (LocalLight.current) 0.10f else 0.12f) else Color.Transparent)
                    .quietClick { onPick(tab.id) }.padding(vertical = 10.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Glyph(tab.icon, 14.dp, if (on) C.cyan else C.muted)
                Mix(model.tabTitle(tab), size = 10, weight = FontWeight.SemiBold, color = if (on) C.cyan else C.muted, maxLines = 1)
            }
        }
    }
}

@Composable
private fun LevelChips(model: Model, level: String, onPick: (String) -> Unit) {
    val options = listOf("all" to model.t("sortDefault")) + listOf("error", "warning", "info", "debug").map { it to levelLabel(model, it) }
    Row(Modifier.horizontalScroll(rememberScrollState()), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Mix(model.t("logFilter"), size = 11, color = C.muted)
        options.forEach { (id, title) -> ChipButton(title, filled = level == id) { onPick(id) } }
    }
}

@Composable
private fun LiveChip(title: String, on: Boolean, onClick: () -> Unit) {
    val tint = if (on) C.green else C.muted
    Box(
        Modifier.clip(RoundedCornerShape(percent = 50)).background(if (on) tint else tint.copy(alpha = 0.14f)).quietClick(onClick = onClick).padding(horizontal = 12.dp, vertical = 7.dp),
    ) { Mix(title, size = 12, weight = FontWeight.SemiBold, color = if (on) C.onAccent else tint, maxLines = 1) }
}

@Composable
private fun IconTool(icon: ImageVector, enabled: Boolean, onClick: () -> Unit) {
    Box(
        Modifier.size(34.dp).clip(RoundedCornerShape(10.dp)).background(C.cyan.copy(alpha = if (enabled) 0.14f else 0.06f)).quietClick(enabled, onClick),
        contentAlignment = Alignment.Center,
    ) { Glyph(icon, 15.dp, if (enabled) C.cyan else C.muted.copy(alpha = 0.45f)) }
}

@Composable
private fun LogCard(model: Model, shown: String, empty: Boolean) {
    SettingsCard {
        if (empty) {
            Column(Modifier.fillMaxWidth().padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Box(Modifier.size(40.dp).clip(RoundedCornerShape(12.dp)).background(C.cyan.copy(alpha = 0.14f)), contentAlignment = Alignment.Center) {
                    Glyph(Icons.Outlined.Description, 18.dp, C.cyan)
                }
                Mix(model.t("logEmptyHint"), size = 13, color = C.muted, align = androidx.compose.ui.text.style.TextAlign.Center)
            }
        } else {
            val styled by produceState(AnnotatedString(shown), shown) {
                value = withContext(Dispatchers.Default) { highlightLog(shown) }
            }
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                SelectionContainer {
                    BasicText(styled, Modifier.fillMaxWidth().padding(14.dp), style = interStyle(12, FontWeight.Normal, C.text.copy(alpha = 0.82f)))
                }
            }
        }
    }
}

private val HIGHLIGHTS: List<Pair<Regex, () -> Color>> = listOf(
    Regex("\\b\\d{1,3}(?:\\.\\d{1,3}){3}(?::\\d+)?\\b") to { C.accent },
    Regex("https?://\\S+|vless://\\S+|vmess://\\S+|trojan://\\S+|ss://\\S+|ssr://\\S+", RegexOption.IGNORE_CASE) to { C.cyan },
    Regex("\"[A-Za-z0-9_\\-]+\"") to { C.speedUp },
    Regex("\\b(error|fatal|panic|failed)\\b", RegexOption.IGNORE_CASE) to { C.pingBad },
    Regex("\\b(warn|warning|deprecated)\\b", RegexOption.IGNORE_CASE) to { Color(0xFFFF9500) },
    Regex("\\b(info|started|listening)\\b", RegexOption.IGNORE_CASE) to { C.lime },
    Regex("\\b(dns|doh|dot|query|nameserver)\\b", RegexOption.IGNORE_CASE) to { C.cyan },
    Regex("\\b(accepted|inbound|from)\\b", RegexOption.IGNORE_CASE) to { C.speedUp },
)

/** The Mac `highlight`: later patterns paint over earlier ones. */
private fun highlightLog(raw: String): AnnotatedString = buildAnnotatedString {
    append(raw)
    for ((regex, color) in HIGHLIGHTS) {
        val c = color()
        regex.findAll(raw).forEach { addStyle(SpanStyle(color = c), it.range.first, it.range.last + 1) }
    }
}
