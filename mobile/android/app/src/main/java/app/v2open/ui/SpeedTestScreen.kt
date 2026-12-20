package app.v2open.ui

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Color as AndroidColor
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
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
import androidx.compose.ui.viewinterop.AndroidView
import app.v2open.core.Model
import app.v2open.core.ToastTone
import app.v2open.core.V2Core
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.util.Locale

/**
 * One speed test for the whole app (`SpeedTestView`'s @State): it keeps running and keeps its result
 * when the user switches tabs, like the Mac's cached tab. The core does the work (`speed_start`,
 * then `speed_progress` every 100 ms); this only mirrors the numbers.
 */
object SpeedRun {
    var running by mutableStateOf(false)
    var tested by mutableStateOf(false)
    var phase by mutableStateOf("")
    var liveBps by mutableLongStateOf(0)
    var tcpMs by mutableIntStateOf(-1)
    var icmpMs by mutableIntStateOf(-1)
    var jitterMs by mutableIntStateOf(-1)
    var down by mutableLongStateOf(-1)
    var up by mutableLongStateOf(-1)
    var exitIp by mutableStateOf("")
    var exitCountry by mutableStateOf("")
    var countryCode by mutableStateOf("")
    var vpnActive by mutableStateOf(false)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    private suspend fun rpc(method: String) = withContext(Dispatchers.IO) { V2Core.rpc(method) }

    fun start(model: Model) {
        if (running) return
        running = true; tested = false; liveBps = 0; phase = "starting"
        down = -1; up = -1; tcpMs = -1; icmpMs = -1; jitterMs = -1
        exitIp = ""; exitCountry = ""; countryCode = ""
        scope.launch {
            if (!rpc("speed_start").optBoolean("ok")) {
                running = false
                model.showToast(model.t("speedFailed"), ToastTone.Error)
                return@launch
            }
            while (true) {
                delay(100)
                val reply = rpc("speed_progress")
                val data = reply.optJSONObject("data") ?: continue
                if (!reply.optBoolean("ok")) continue
                progress(data)
                val now = data.optString("phase")
                if (now == "error") {
                    running = false
                    model.showToast(model.t("speedFailed"), ToastTone.Error)
                    return@launch
                }
                if (now == "done" || !data.optBoolean("running")) {
                    finish(data)
                    running = false
                    if (vpnActive) model.showToast(model.t("speedDone"), ToastTone.Success)
                    else model.showToast(model.t("vpnNotProtected"), ToastTone.Warning)
                    return@launch
                }
            }
        }
    }

    private fun progress(data: JSONObject) {
        val now = data.optString("phase", phase)
        phase = now
        liveBps = data.optLong("live_bps").coerceAtLeast(0)
        val d = data.optLong("download_bps", -1)
        val u = data.optLong("upload_bps", -1)
        if ((d > 0 || now == "upload" || now == "done") && d >= 0) down = d
        if ((u > 0 || now == "done") && u >= 0) up = u
        val ping = data.optInt("icmp_ms", -1)
        if (ping > 0) icmpMs = ping
        val tcp = data.optInt("tcp_ms", -1)
        if (tcp > 0) tcpMs = tcp else if (ping > 0 && tcpMs <= 0) tcpMs = ping
        val jit = data.optInt("jitter_ms", -1)
        if (jit >= 0) jitterMs = jit
    }

    private fun finish(data: JSONObject) {
        tested = true
        tcpMs = data.optInt("tcp_ms", -1)
        icmpMs = data.optInt("icmp_ms", -1)
        jitterMs = data.optInt("jitter_ms", -1)
        down = data.optLong("download_bps", -1)
        up = data.optLong("upload_bps", -1)
        exitIp = data.optString("exit_ip")
        exitCountry = data.optString("exit_country")
        countryCode = data.optString("country_code")
        vpnActive = data.optBoolean("vpn_active")
        liveBps = 0
        phase = ""
    }

    // --- what the page shows (same rules as SpeedTestView) ---

    val displayDown: Long
        get() = when {
            running && phase == "download" -> liveBps
            else -> down
        }

    val displayUp: Long
        get() = when {
            running && phase == "upload" && liveBps > 0 -> liveBps
            else -> up
        }

    val gaugeMbps: Double
        get() {
            val bps = when {
                running && phase == "upload" -> if (liveBps > 0) liveBps else up.coerceAtLeast(0)
                running -> if (liveBps > 0) liveBps else down.coerceAtLeast(0)
                tested -> if (down > 0) down else up.coerceAtLeast(0)
                down > 0 -> down
                up > 0 -> up
                else -> 0
            }
            return bps.coerceAtLeast(0) * 8 / 1_000_000.0
        }

    val gaugePhase: String
        get() = when {
            running && phase == "upload" -> "upload"
            running -> "download"
            tested -> "finished"
            else -> "idle"
        }
}

/** `formatSpeedRate` in ViewFormatting.swift. */
fun formatSpeedRate(bps: Long, megabit: Boolean): String = when {
    bps <= 0 -> "—"
    megabit -> String.format(Locale.US, "%.2f Mbps", bps * 8 / 1_000_000.0)
    else -> String.format(Locale.US, "%.2f MB/s", bps / 1_000_000.0)
}

private const val UNIT_KEY = "speedUseMegabit"

private fun uiPrefs(context: Context) = context.getSharedPreferences("ui", Context.MODE_PRIVATE)

private val warnColor = Color(1f, 0.62f, 0.38f)

/** Port of `SpeedTestView` (Speed tab). */
@Composable
fun SpeedTestScreen(model: Model) {
    val context = LocalContext.current
    var megabit by remember { mutableStateOf(uiPrefs(context).getBoolean(UNIT_KEY, true)) }
    val run = SpeedRun
    val gaugeIdle = !(run.running || (run.tested && run.gaugeMbps > 0))
    Column(Modifier.fillMaxSize().padding(horizontal = PageLayout.horizontal)) {
        PageHeader(model.t("speed")) {
            MethodChip(model)
            Spacer(Modifier.width(8.dp))
            SpeedUnitSwitch(model, megabit) {
                megabit = it
                uiPrefs(context).edit().putBoolean(UNIT_KEY, it).apply()
            }
        }
        LatencyStrip(model, Modifier.padding(top = PageLayout.headerToContent))
        if (run.tested) {
            LocationCard(model, Modifier.padding(top = PageLayout.sectionGap))
        } else if (!run.running && !model.runtimeConnected) {
            // "Not on V2Open VPN": only true while disconnected (it showed while connected too).
            VpnHint(model, Modifier.padding(top = PageLayout.sectionGap))
        }
        Spacer(Modifier.weight(1f).heightIn(min = 8.dp))
        SpeedGauge(model, gaugeIdle, megabit)
        Spacer(Modifier.weight(1f).heightIn(min = 8.dp))
        Row(Modifier.padding(bottom = PageLayout.tabBarClearance + 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val downActive = run.running && run.phase == "download"
            val upActive = run.running && run.phase == "upload"
            FlowCell(Icons.Filled.ArrowDownward, model.t("download"), formatSpeedRate(run.displayDown, megabit), C.speedDown, downActive, upActive, Modifier.weight(1f))
            FlowCell(Icons.Filled.ArrowUpward, model.t("upload"), formatSpeedRate(run.displayUp, megabit), C.speedUp, upActive, downActive, Modifier.weight(1f))
        }
    }
}

@Composable
private fun MethodChip(model: Model) {
    val label = when (model.settings.optString("speed_mode", "http")) {
        "tcp" -> model.t("speedModeTcp")
        "icmp" -> model.t("speedModeIcmp")
        else -> model.t("speedModeHttp")
    }
    Row(
        Modifier.height(32.dp).clip(CircleShape).background(C.cyan.copy(alpha = 0.14f))
            .border(1.dp, C.cyan.copy(alpha = 0.22f), CircleShape)
            .quietClick { if (model.current != "speed_settings") model.push("speed_settings") }
            .padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Glyph(Icons.Filled.Settings, 13.dp, C.cyan)
        Mix(label, size = 11, weight = FontWeight.Bold, color = C.cyan, maxLines = 1)
    }
}

/** `SpeedUnitSwitch`: Mbps / MB/s capsule with a sliding gradient thumb. */
@Composable
fun SpeedUnitSwitch(model: Model, megabit: Boolean, onChange: (Boolean) -> Unit) {
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
        Row(
            Modifier.clip(CircleShape).background(C.fieldFill).border(1.dp, C.line, CircleShape).padding(3.dp),
        ) {
            for ((title, icon, value) in listOf(
                Triple(model.t("unitMbps"), Icons.Filled.SettingsInputAntenna, true),
                Triple(model.t("unitMBps"), Icons.Filled.Download, false),
            )) {
                val on = megabit == value
                Row(
                    Modifier.height(28.dp).clip(CircleShape)
                        .then(if (on) Modifier.background(Brush.linearGradient(listOf(C.cyan, C.accent))) else Modifier)
                        .quietClick { onChange(value) }
                        .padding(horizontal = 9.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    val tint = if (on) C.onAccent else C.muted
                    Glyph(icon, 11.dp, tint)
                    BasicText(title, style = interStyle(11, FontWeight.Bold, tint), maxLines = 1)
                }
            }
        }
    }
}

@Composable
private fun cardFill(): Modifier {
    val elevated = C.cardElevated
    val shine = C.shine
    return Modifier.background(elevated).background(Brush.verticalGradient(listOf(shine, Color.Transparent)))
}

@Composable
private fun LatencyStrip(model: Model, modifier: Modifier) {
    val run = SpeedRun
    val shape = RoundedCornerShape(16.dp)
    val hasJitter = run.jitterMs >= 0 && (run.tested || run.running)
    Row(
        modifier.fillMaxWidth().clip(shape).then(cardFill())
            .border(BorderStroke(1.dp, Brush.linearGradient(listOf(C.hairline, C.line))), shape)
            .padding(vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        StatCell(Icons.Filled.MonitorHeart, model.t("pingLabel"), run.icmpMs.takeIf { it > 0 }, C.cyan, Modifier.weight(1f))
        Box(Modifier.width(1.dp).height(44.dp).background(C.line))
        StatCell(Icons.Filled.ShowChart, model.t("jitter"), run.jitterMs.takeIf { hasJitter }, C.speedUp, Modifier.weight(1f))
        Box(Modifier.width(1.dp).height(44.dp).background(C.line))
        StatCell(Icons.Filled.Timer, model.t("latency"), run.tcpMs.takeIf { it > 0 }, C.accent, Modifier.weight(1f))
    }
}

@Composable
private fun StatCell(icon: ImageVector, title: String, ms: Int?, tint: Color, modifier: Modifier) {
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(7.dp)) {
        Box(Modifier.size(28.dp).clip(RoundedCornerShape(8.dp)).background(tint.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
            Glyph(icon, 13.dp, tint)
        }
        Mix(title, size = 10, weight = FontWeight.Medium, color = C.muted, maxLines = 1)
        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
            Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                BasicText(ms?.toString() ?: "—", style = interStyle(17, FontWeight.Bold, C.text))
                if (ms != null) BasicText("ms", style = interStyle(10, FontWeight.SemiBold, C.muted), modifier = Modifier.padding(bottom = 2.dp))
            }
        }
    }
}

@Composable
private fun VpnHint(model: Model, modifier: Modifier) {
    val shape = RoundedCornerShape(16.dp)
    Row(
        modifier.fillMaxWidth().clip(shape).then(cardFill())
            .border(BorderStroke(1.dp, Brush.linearGradient(listOf(C.hairline, C.line))), shape)
            .padding(12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(Modifier.size(32.dp).clip(RoundedCornerShape(10.dp)).background(C.cyan.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
            Glyph(Icons.Filled.Info, 15.dp, C.cyan)
        }
        Mix(model.t("speedOfflineHint"), size = PageLayout.captionSize, color = C.muted, maxLines = 2)
    }
}

@Composable
private fun LocationCard(model: Model, modifier: Modifier) {
    val run = SpeedRun
    val status = if (run.vpnActive) C.green else warnColor
    val shape = RoundedCornerShape(16.dp)
    Column(
        modifier.fillMaxWidth().clip(shape).then(cardFill())
            .border(1.dp, status.copy(alpha = if (run.vpnActive) 0.4f else 0.55f), shape)
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Glyph(if (run.vpnActive) Icons.Filled.VerifiedUser else Icons.Filled.Warning, 14.dp, status)
            Mix(
                if (run.vpnActive) model.t("connected") else model.t("vpnNotProtected"),
                size = PageLayout.captionSize, weight = FontWeight.SemiBold, color = status, maxLines = 2,
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            InfoTile(Icons.Filled.Public, model.t("exitIp"), run.exitIp.ifEmpty { "—" }, Modifier.weight(1f))
            val country = when {
                run.exitCountry.isEmpty() -> "—"
                run.countryCode.isEmpty() -> run.exitCountry
                else -> "${run.exitCountry} (${run.countryCode})"
            }
            InfoTile(Icons.Filled.Place, model.t("exitCountry"), country, Modifier.weight(1f))
        }
    }
}

@Composable
private fun InfoTile(icon: ImageVector, title: String, value: String, modifier: Modifier) {
    val shape = RoundedCornerShape(12.dp)
    Column(
        modifier.clip(shape).background(C.fieldFill).border(1.dp, C.line, shape).padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Glyph(icon, 11.dp, C.cyan)
            Mix(title, size = 10, weight = FontWeight.Medium, color = C.muted, maxLines = 1)
        }
        BasicText(value, style = interStyle(12, FontWeight.SemiBold, C.text), maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun FlowCell(icon: ImageVector, title: String, value: String, tint: Color, active: Boolean, dimmed: Boolean, modifier: Modifier) {
    val shape = RoundedCornerShape(16.dp)
    Row(
        modifier.alpha(if (dimmed) 0.55f else 1f).clip(shape).then(cardFill())
            .then(if (active) Modifier.background(tint.copy(alpha = 0.10f)) else Modifier)
            .border(if (active) 1.5.dp else 1.dp, if (active) tint.copy(alpha = 0.55f) else C.hairline, shape)
            .padding(12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(40.dp).clip(RoundedCornerShape(12.dp)).background(tint.copy(alpha = if (active) 0.28f else 0.16f)), contentAlignment = Alignment.Center) {
            Glyph(icon, 16.dp, tint)
        }
        Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Mix(title, size = 11, weight = FontWeight.SemiBold, color = if (active) tint else C.muted, maxLines = 1)
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                BasicText(value, style = interStyle(16, FontWeight.Bold, if (dimmed) C.muted else C.text), maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

/** `SpeedTestGoGauge`: the shared ECharts gauge (assets/speedometer, same files as the Mac) with the GO button over it. */
@Composable
private fun SpeedGauge(model: Model, idle: Boolean, megabit: Boolean) {
    val run = SpeedRun
    val showGo = !run.running && !run.tested
    val caption = when {
        run.running -> when (run.phase) {
            "download" -> model.t("download")
            "upload" -> model.t("upload")
            "ping" -> model.t("pingLabel")
            else -> model.t("testing")
        }
        run.tested -> model.t("speedRetry")
        else -> model.t("runSpeed")
    }
    val state = JSONObject()
        .put("mbps", run.gaugeMbps)
        .put("idle", idle)
        .put("running", run.running)
        .put("phase", if (run.gaugePhase == "idle") "download" else run.gaugePhase)
        .put("light", LocalLight.current)
        .put("unit", if (megabit) "Mbps" else "MB/s")
        .toString()
    Column(Modifier.fillMaxWidth().height(260.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Box(Modifier.fillMaxWidth().height(220.dp), contentAlignment = Alignment.Center) {
            GaugeWeb(state, idle, Modifier.fillMaxSize())
            if (run.tested && !run.running && !idle) {
                Box(Modifier.fillMaxSize().quietClick { run.start(model) })
            }
            if (showGo) GoButton(model.t("speedGo")) { run.start(model) }
        }
        val tint = when {
            run.tested && !run.running -> C.cyan
            run.running && !idle -> if (run.gaugePhase == "upload") C.speedUp else C.speedDown
            else -> C.muted
        }
        Mix(
            caption, size = 13, weight = FontWeight.SemiBold, color = tint, maxLines = 1,
            modifier = Modifier.height(18.dp).then(if (run.tested && !run.running) Modifier.quietClick { run.start(model) } else Modifier),
        )
    }
}

/**
 * In an Android WebView the page's `height: 100%` (and `100vh`) resolve to 0 although `innerHeight` is right,
 * so the page and the chart div get the window height in pixels (the body clips with `overflow: hidden`), and ECharts is resized when it changes.
 */
private const val FIT = "(function(){var c=document.getElementById('chart');var h=innerHeight+'px';" +
    "if(c&&c.style.height!==h){document.documentElement.style.height=h;document.body.style.height=h;" +
    "c.style.height=h;window.dispatchEvent(new Event('resize'))}})();"

@SuppressLint("SetJavaScriptEnabled")
@Composable
private fun GaugeWeb(state: String, idle: Boolean, modifier: Modifier) {
    val holder = remember { arrayOf(false, "") } // [ready, pending state]
    AndroidView(
        modifier = modifier,
        factory = { ctx ->
            WebView(ctx).apply {
                setBackgroundColor(AndroidColor.TRANSPARENT)
                settings.javaScriptEnabled = true
                isVerticalScrollBarEnabled = false
                isHorizontalScrollBarEnabled = false
                webViewClient = object : WebViewClient() {
                    override fun onPageFinished(view: WebView, url: String?) {
                        // The Mac app has Inter installed; here the page loads it from the copied font files.
                        view.evaluateJavascript(
                            """(function(){var s=document.createElement('style');
s.textContent="@font-face{font-family:Inter;src:url('Inter-SemiBold.ttf');font-weight:600}@font-face{font-family:Inter;src:url('Inter-Bold.ttf');font-weight:700}";
document.head.appendChild(s);document.fonts.load('700 22px Inter').then(function(){window.dispatchEvent(new Event('resize'))});})()""",
                            null,
                        )
                        holder[0] = true
                        view.evaluateJavascript("$FIT window.gaugeSet && window.gaugeSet(${holder[1]})", null)
                    }
                }
                loadUrl("file:///android_asset/speedometer/index.html")
            }
        },
        update = { web ->
            holder[1] = state
            // A Compose alpha layer leaves a WebView blank, so the view's own alpha hides the idle gauge.
            web.alpha = if (idle) 0f else 1f
            if (holder[0] == true) web.evaluateJavascript("$FIT window.gaugeSet && window.gaugeSet($state)", null)
        },
    )
}

/** `SpeedGoButton`: glowing ring around a dark disc with "GO". */
@Composable
private fun GoButton(title: String, onClick: () -> Unit) {
    val ring = Brush.sweepGradient(listOf(C.cyan, C.accent, C.accentDeep, C.accent, C.cyan))
    Box(Modifier.size(172.dp).clip(CircleShape).quietClick(onClick = onClick), contentAlignment = Alignment.Center) {
        Box(Modifier.size(172.dp).background(Brush.radialGradient(listOf(C.cyan.copy(alpha = 0.18f), Color.Transparent)), CircleShape))
        Box(Modifier.size(156.dp).border(BorderStroke(1.dp, Brush.linearGradient(listOf(C.hairline, C.line))), CircleShape))
        Box(Modifier.size(146.dp).border(BorderStroke(4.dp, ring), CircleShape))
        Box(Modifier.size(126.dp).border(2.dp, C.cyan.copy(alpha = 0.28f), CircleShape))
        Box(
            Modifier.size(112.dp).clip(CircleShape)
                .background(Brush.radialGradient(listOf(C.powerOffTop, C.powerOffBottom)))
                .background(Brush.verticalGradient(0f to C.overlay.copy(alpha = 0.14f), 0.5f to Color.Transparent))
                .border(1.dp, C.overlay.copy(alpha = 0.12f), CircleShape),
        )
        Mix(title, size = 26, weight = FontWeight.Bold)
    }
}

