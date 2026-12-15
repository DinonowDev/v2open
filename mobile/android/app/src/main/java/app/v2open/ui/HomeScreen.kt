package app.v2open.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.border
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.Info
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import kotlinx.coroutines.delay
import org.json.JSONObject

@Composable
fun HomeScreen(model: Model) {
    // Only values that change on connect / disconnect are read here; the speeds (every second)
    // are read inside the stats and the config card, so the whole page no longer recomposes.
    val connected = model.runtimeConnected
    val connecting = model.connecting || model.runtimePhase == "connecting"
    val profile = model.selectedProfile
    // Fills the screen like the Mac window, but scrolls when the screen is short (landscape, large
    // font): the column is never shorter than what the button, card and stats need.
    BoxWithConstraints(Modifier.fillMaxSize()) {
    Column(
        Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).height(maxOf(maxHeight, 620.dp))
            .padding(horizontal = PageLayout.horizontal)
            .padding(bottom = PageLayout.bottom + PageLayout.tabBarClearance),
    ) {
        PageHeader(
            title = model.t("app"),
            subtitle = profile?.optString("remark")?.ifEmpty { null } ?: model.t("none"),
        )
        val error = model.runtimeError
        if (error.isNotEmpty()) Mix(error, size = 13, color = C.danger, maxLines = 2, modifier = Modifier.padding(top = 8.dp))
        UpdateBanner(model, Modifier.padding(top = 10.dp))

        Spacer(Modifier.weight(1f).heightIn(min = 6.dp))
        Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (connected) ConnectionTimer(model.runtimeConnectedAt)
            if (model.settings.optBoolean("legacy_slider")) ConnectSlider(model, connected, connecting) { model.toggleConnection() }
            else PowerConnectButton(model, connected, connecting) { model.toggleConnection() }
        }
        Spacer(Modifier.weight(1f).heightIn(min = 6.dp))

        SmartConnectRow(model)
        Spacer(Modifier.height(10.dp))
        if (profile != null) {
            SelectedConfigCard(model, profile)
            Spacer(Modifier.height(10.dp))
        }
        HomeStats(model)
    }
    }
}

/** Reads the runtime here, so its once-a-second change redraws only the stats. */
@Composable
private fun HomeStats(model: Model) {
    val runtime = model.runtime
    val memory = runtime.optLong("memory")
    HomeStatsGrid(
        model,
        memory = if (memory > 0) formatBytes(memory) else model.t("zero"),
        upload = formatBps(runtime.optLong("upload_speed")),
        uploadTotal = formatBytes(runtime.optLong("upload_total")),
        download = formatBps(runtime.optLong("download_speed")),
        downloadTotal = formatBytes(runtime.optLong("download_total")),
    )
}

@Composable
private fun ConnectionTimer(connectedAt: Long) {
    var now by remember { mutableLongStateOf(System.currentTimeMillis() / 1000) }
    LaunchedEffect(Unit) { while (true) { delay(1000); now = System.currentTimeMillis() / 1000 } }
    BasicText(formatElapsed(if (connectedAt > 0) now - connectedAt else 0), style = interStyle(24, FontWeight.Bold, C.text))
}

@Composable
private fun SmartConnectRow(model: Model) {
    val shape = RoundedCornerShape(14.dp)
    Row(
        Modifier.fillMaxWidth().clip(shape).background(C.cardElevated).border(1.dp, C.line, shape)
            .padding(horizontal = 12.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Mix(model.t("smartConnect"), size = 13, weight = FontWeight.Medium)
        Glyph(Icons.Outlined.Info, 15.dp, C.muted, Modifier.quietClick { model.showToast(model.t("smartConnectHint")) })
        Spacer(Modifier.weight(1f))
        SoftSwitch(model.settings.optBoolean("smart_connect")) { model.set("smart_connect", it) }
    }
}

@Composable
fun SelectedConfigCard(model: Model, profile: JSONObject, showPower: Boolean = false) {
    val runtime = model.runtime
    val connected = runtime.optBoolean("connected")
    val ping = profile.optInt("ping", -1)
    val proto = profile.optString("protocol").uppercase()
    val address = profile.optString("address")
    val port = profile.optInt("port")
    val endpoint = if (port > 0) "$address:$port" else address
    val shape = RoundedCornerShape(28.dp)
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
        Row(
            Modifier.fillMaxWidth()
                .shadow(14.dp, shape, spotColor = Color.Black.copy(alpha = if (LocalLight.current) 0.08f else 0.22f))
                .clip(shape).background(C.material).border(1.dp, C.hairline, shape)
                .padding(horizontal = 14.dp, vertical = 11.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Mix(profile.optString("remark"), size = 13, weight = FontWeight.SemiBold, maxLines = 1, modifier = Modifier.weight(1f, fill = false))
                    if (connected) Box(Modifier.size(6.dp).background(C.lime, CircleShape))
                }
                if (proto.isNotEmpty()) Mix(proto, size = 11, weight = FontWeight.Medium, color = C.muted, maxLines = 1)
                if (endpoint.isNotEmpty()) Mix(endpoint, size = 11, color = C.muted, maxLines = 1)
            }
            Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    Glyph(if (ping == 0) Icons.Filled.WifiOff else Icons.Filled.Sensors, 11.dp, PingMark.color(ping))
                    Mix(PingMark.label(ping, model.t("pingTimeout")), size = 11, weight = FontWeight.Bold, color = PingMark.color(ping))
                }
                SpeedLine(Icons.Filled.ArrowDownward, formatBps(runtime.optLong("download_speed")))
                SpeedLine(Icons.Filled.ArrowUpward, formatBps(runtime.optLong("upload_speed")))
            }
            if (showPower) {
                val connecting = model.connecting || runtime.optString("phase") == "connecting"
                PowerConnectButton(model, connected, connecting, dock = true) { model.toggleConnection() }
            }
        }
    }
}

@Composable
private fun SpeedLine(icon: ImageVector, text: String) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        Glyph(icon, 11.dp, C.lime.copy(alpha = 0.9f))
        BasicText(text, style = interStyle(11, FontWeight.SemiBold, C.muted))
    }
}

@Composable
private fun HomeStatsGrid(model: Model, memory: String, upload: String, uploadTotal: String, download: String, downloadTotal: String) {
    val shape = RoundedCornerShape(18.dp)
    Row(
        Modifier.fillMaxWidth().clip(shape).background(C.cardElevated)
            .background(Brush.verticalGradient(listOf(C.shine, Color.Transparent)))
            .border(1.dp, C.line, shape).padding(vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        HomeStatTile(Icons.Filled.Memory, model.t("memory"), memory, null, C.cyan)
        Box(Modifier.width(1.dp).height(62.dp).background(C.line))
        HomeStatTile(Icons.Filled.ArrowUpward, model.t("upload"), upload, uploadTotal, C.speedUp)
        Box(Modifier.width(1.dp).height(62.dp).background(C.line))
        HomeStatTile(Icons.Filled.ArrowDownward, model.t("download"), download, downloadTotal, C.speedDown)
    }
}

@Composable
private fun RowScope.HomeStatTile(icon: ImageVector, title: String, value: String, detail: String?, accent: Color) {
    val space = value.lastIndexOf(' ')
    val number = if (space > 0) value.substring(0, space) else value
    val unit = if (space > 0) value.substring(space + 1) else null
    Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Box(Modifier.size(14.dp, 3.dp).background(accent, CircleShape))
        // Number then unit, left to right in every language ("536 B/s").
        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
            Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                BasicText(number, style = interStyle(17, FontWeight.Bold, C.text), maxLines = 1)
                if (unit != null) BasicText(unit, style = interStyle(10, FontWeight.SemiBold, C.muted), maxLines = 1, modifier = Modifier.padding(bottom = 2.dp))
            }
        }
        Box(Modifier.height(13.dp)) {
            if (detail != null) BasicText(detail, style = interStyle(11, FontWeight.Medium, accent.copy(alpha = 0.9f)), maxLines = 1)
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Glyph(icon, 10.dp, accent)
            Mix(title, size = 10, weight = FontWeight.Medium, color = C.muted, maxLines = 1)
        }
    }
}

/** The Mac's `ConnectSlider` (Settings → Appearance → slide to connect): drag the knob past 72 %. */
@Composable
private fun ConnectSlider(model: Model, connected: Boolean, connecting: Boolean, action: () -> Unit) {
    val density = androidx.compose.ui.platform.LocalDensity.current
    var drag by remember { mutableFloatStateOf(0f) }
    val shown by androidx.compose.animation.core.animateFloatAsState(drag, label = "slider")
    // The knob travels in the reading direction: left to right, or right to left in Persian.
    BoxWithConstraints(
        Modifier.fillMaxWidth().padding(horizontal = 8.dp).height(56.dp)
            .clip(androidx.compose.foundation.shape.RoundedCornerShape(50))
            .background(if (connected) C.lime.copy(alpha = 0.22f) else C.fieldFill)
            // While connecting the knob can't be dragged; a tap anywhere cancels instead.
            .then(if (connecting) Modifier.quietClick(onClick = action) else Modifier),
        contentAlignment = Alignment.CenterStart,
    ) {
        val travel = with(density) { (maxWidth - 56.dp).toPx() }.coerceAtLeast(1f)
        Mix(
            if (connecting) model.t("connecting") + " · " + model.t("tapToCancel") else model.t(if (connected) "slideOff" else "slideOn"),
            size = 13, weight = FontWeight.SemiBold, color = C.muted,
            modifier = Modifier.align(Alignment.Center),
        )
        val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
        Box(
            Modifier.padding(horizontal = 6.dp).offset { androidx.compose.ui.unit.IntOffset(shown.toInt(), 0) }
                .size(44.dp).clip(androidx.compose.foundation.shape.CircleShape)
                .background(androidx.compose.ui.graphics.Brush.linearGradient(if (connected) listOf(C.lime, C.accent) else listOf(C.cyan, C.accent)))
                .then(
                    if (connecting) Modifier else Modifier.pointerInput(connected) {
                        detectHorizontalDragGestures(
                            onDragEnd = { if (drag > travel * 0.72f) action(); drag = 0f },
                            onDragCancel = { drag = 0f },
                        ) { _, amount -> drag = (drag + if (rtl) -amount else amount).coerceIn(0f, travel) }
                    },
                ),
            contentAlignment = Alignment.Center,
        ) { Glyph(Icons.Filled.PowerSettingsNew, 18.dp, Color.White) }
    }
}
