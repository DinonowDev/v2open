package app.v2open.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import app.v2open.core.ToastTone

private const val DEFAULT_ENDPOINT = "https://www.gstatic.com/generate_204"

/** Port of `SpeedTestSettingsView`: method, concurrency, timeout and probe endpoint. */
@Composable
fun SpeedSettingsScreen(model: Model) {
    val s = model.settings
    val mode = s.optString("speed_mode", "http")
    val concurrency = s.optInt("speed_concurrency", 2).coerceIn(1, 8)
    var timeout by remember { mutableStateOf(s.optInt("speed_timeout", 8).toString()) }
    var endpoint by remember { mutableStateOf(s.optString("speed_endpoint").ifEmpty { s.optString("probe_url").ifEmpty { DEFAULT_ENDPOINT } }) }
    val tint = methodTint(mode)

    fun save() {
        timeout.trim().toIntOrNull()?.takeIf { it in 2..60 }?.let { model.set("speed_timeout", it) }
        val url = endpoint.trim()
        if (url.isNotEmpty()) {
            model.set("speed_endpoint", url)
            model.set("probe_url", url)
        }
        model.showToast(model.t("saved"), ToastTone.Success)
    }

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("speedTestSettings"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).imePadding()
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            SettingsCard {
                Row(Modifier.padding(14.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Box(
                        Modifier.size(52.dp).clip(CircleShape).background(Brush.linearGradient(listOf(tint.copy(alpha = 0.28f), tint.copy(alpha = 0.10f)))),
                        contentAlignment = Alignment.Center,
                    ) { Glyph(methodIcon(mode), 20.dp, tint) }
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Mix(methodTitle(model, mode), size = 18, weight = FontWeight.Bold, color = tint)
                        Mix(model.t("speedTestSettings"), size = 12, weight = FontWeight.Medium, color = C.muted, maxLines = 2)
                        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                            BasicText(endpointHost(endpoint), style = interStyle(11, FontWeight.Normal, C.muted), maxLines = 1)
                        }
                    }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingTile(methodIcon(mode), model.t("speedTestMethod"), methodTitle(model, mode), tint, Modifier.weight(1f))
                SettingTile(Icons.Filled.Schedule, model.t("speedTimeout"), "${timeout.ifEmpty { "8" }}s", C.accent, Modifier.weight(1f))
                SettingTile(Icons.Filled.SwapHoriz, model.t("speedConcurrency"), "$concurrency×", C.speedDown, Modifier.weight(1f))
            }

            SettingsSectionLabel(model.t("speedTestMethod"))
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                for ((id, detail) in listOf("http" to "speedModeHttpDesc", "tcp" to "speedModeTcpDesc", "icmp" to "speedModeIcmpDesc")) {
                    MethodCard(methodIcon(id), methodTitle(model, id), model.t(detail), methodTint(id), on = mode == id) { model.set("speed_mode", id) }
                }
            }

            SettingsSectionLabel(model.t("speedConcurrency"))
            SettingsCard {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Mix(model.t("speedConcurrencyHint"), size = 12, color = C.muted)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        for (value in listOf(1, 2, 4, 8)) {
                            Chip("$value", concurrency == value, 40, Modifier.weight(1f)) { model.set("speed_concurrency", value) }
                        }
                    }
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Mix(model.t("speedCustom"), size = 13, color = C.muted, modifier = Modifier.weight(1f))
                        StepButton(Icons.Filled.Remove, concurrency > 1) { model.set("speed_concurrency", concurrency - 1) }
                        Mix("$concurrency×", size = 15, weight = FontWeight.Bold, modifier = Modifier.widthIn(min = 36.dp))
                        StepButton(Icons.Filled.Add, concurrency < 8) { model.set("speed_concurrency", concurrency + 1) }
                    }
                }
            }

            SettingsSectionLabel(model.t("speedTimeout"))
            SettingsCard {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Mix(model.t("speedTimeoutHint"), size = 12, color = C.muted)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        for (value in listOf(4, 8, 12, 20)) {
                            Chip("${value}s", timeout.toIntOrNull() == value, 36, Modifier.weight(1f)) {
                                timeout = value.toString()
                                model.set("speed_timeout", value)
                            }
                        }
                    }
                    V2Field(model.t("speedTimeout"), timeout, { timeout = it.filter(Char::isDigit).take(2) }, icon = Icons.Filled.Schedule, placeholder = "8", number = true)
                }
            }

            SettingsSectionLabel(model.t("speedEndpoint"))
            SettingsCard {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Mix(model.t("speedEndpointHint"), size = 12, color = C.muted)
                    V2Field(model.t("speedEndpoint"), endpoint, { endpoint = it }, icon = Icons.Filled.Link, placeholder = DEFAULT_ENDPOINT)
                    SheetActionButton(model.t("speedResetDefault"), icon = Icons.Filled.Restore) {
                        endpoint = DEFAULT_ENDPOINT
                        model.set("speed_endpoint", DEFAULT_ENDPOINT)
                        model.set("probe_url", DEFAULT_ENDPOINT)
                        model.showToast(model.t("saved"), ToastTone.Success)
                    }
                }
            }

            SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) { save() }
        }
    }
}

private fun methodIcon(id: String): ImageVector = when (id) {
    "tcp" -> Icons.Filled.Hub
    "icmp" -> Icons.Filled.MonitorHeart
    else -> Icons.Filled.Sync
}

private fun methodTint(id: String): Color = when (id) {
    "tcp" -> C.speedUp
    "icmp" -> C.green
    else -> C.cyan
}

private fun methodTitle(model: Model, id: String): String = when (id) {
    "tcp" -> model.t("speedModeTcp")
    "icmp" -> model.t("speedModeIcmp")
    else -> model.t("speedModeHttp")
}

private fun endpointHost(endpoint: String): String {
    val raw = endpoint.trim()
    if (raw.isEmpty()) return "gstatic.com"
    return raw.removePrefix("https://").removePrefix("http://").substringBefore('/').ifEmpty { raw }
}

@Composable
private fun SettingTile(icon: ImageVector, title: String, value: String, tint: Color, modifier: Modifier) {
    val shape = RoundedCornerShape(14.dp)
    Column(
        modifier.heightIn(min = 96.dp).clip(shape).background(tint.copy(alpha = if (LocalLight.current) 0.07f else 0.10f))
            .border(1.dp, tint.copy(alpha = 0.22f), shape).padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(Modifier.size(24.dp).clip(CircleShape).background(tint.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
            Glyph(icon, 12.dp, tint)
        }
        Mix(title, size = 11, weight = FontWeight.Medium, color = C.muted, maxLines = 2)
        Spacer(Modifier.weight(1f, fill = false))
        Mix(value, size = 15, weight = FontWeight.Bold, maxLines = 1)
    }
}

@Composable
private fun MethodCard(icon: ImageVector, title: String, detail: String, tint: Color, on: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(16.dp)
    Row(
        Modifier.fillMaxWidth().clip(shape)
            .background(if (on) tint.copy(alpha = if (LocalLight.current) 0.08f else 0.12f) else C.cardElevated)
            .border(if (on) 1.5.dp else 1.dp, if (on) tint.copy(alpha = 0.7f) else C.line, shape)
            .quietClick(onClick = onClick).padding(14.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(40.dp).clip(RoundedCornerShape(12.dp)).background(tint.copy(alpha = if (on) 0.22f else 0.14f)), contentAlignment = Alignment.Center) {
            Glyph(icon, 16.dp, tint)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(5.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Mix(title, size = 15, weight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                if (on) Glyph(Icons.Filled.CheckCircle, 17.dp, C.cyan)
            }
            Mix(detail, size = 12, color = C.muted)
        }
    }
}

@Composable
private fun Chip(text: String, on: Boolean, height: Int, modifier: Modifier, onClick: () -> Unit) {
    val shape = RoundedCornerShape(12.dp)
    Box(
        modifier.height(height.dp).clip(shape)
            .background(if (on) Brush.linearGradient(listOf(C.cyan, C.accent)) else Brush.linearGradient(listOf(C.overlay.copy(alpha = 0.06f), C.overlay.copy(alpha = 0.06f))))
            .then(if (on) Modifier else Modifier.border(1.dp, C.line, shape))
            .quietClick(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        BasicText(text, style = interStyle(14, FontWeight.Bold, if (on) C.onAccent else C.text))
    }
}

@Composable
private fun StepButton(icon: ImageVector, enabled: Boolean, onClick: () -> Unit) {
    Box(
        Modifier.size(32.dp).alpha(if (enabled) 1f else 0.4f).clip(CircleShape).background(C.cyan.copy(alpha = 0.14f)).quietClick(enabled, onClick),
        contentAlignment = Alignment.Center,
    ) { Glyph(icon, 13.dp, C.cyan) }
}
