package app.v2open.ui

import android.content.Intent
import android.provider.Settings
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.v2open.core.Model

/**
 * The Mac's `AdvancedSettingsView`, with what applies on Android: On Demand, Fake DNS, the kill
 * switch (Android's own Always-on VPN + "Block connections without VPN"), Mux, XHTTP and Xray.
 * LAN / proxy sharing, iCloud and the Apple tunnel flags are left out: the core turns local
 * listeners off on mobile, and the rest are macOS Network Extension options.
 */
@Composable
fun AdvancedScreen(model: Model) {
    val context = LocalContext.current
    val s = model.settings
    val demandOn = s.optBoolean("on_demand")
    val rules = DemandRule.parseAll(s.optString("on_demand_text")).size
    val fakeOn = s.optBoolean("fake_dns")
    val muxOn = s.optBoolean("mux_enabled")
    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("advancedTitle"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 4.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            HeroCard(model, if (demandOn || fakeOn || muxOn) C.cyan else C.muted)
            Row(Modifier.fillMaxWidth().height(IntrinsicSize.Max), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                StatusTile(Icons.Filled.WifiProtectedSetup, model.t("demand"), if (demandOn) "$rules" else model.t("diagNone"), if (demandOn) C.cyan else C.muted)
                StatusTile(Icons.Filled.Dns, model.t("fake"), if (fakeOn) model.t("enabled") else model.t("diagNone"), if (fakeOn) C.green else C.muted)
                StatusTile(Icons.Filled.CallMerge, "Mux", if (muxOn) "${s.optInt("mux_concurrency", 8)}" else model.t("diagNone"), if (muxOn) C.speedUp else C.muted)
            }

            Section(model.t("onDemandTitle")) {
                Mix(model.t("onDemandDesc"), size = 12, color = C.muted, modifier = Modifier.padding(start = 14.dp, end = 14.dp, top = 12.dp, bottom = 2.dp))
                SettingsToggleRow(model.t("demand"), model.t("onDemandEmpty"), demandOn) { model.set("on_demand", it) }
                SettingsDivider()
                SettingsNavRow(Icons.Filled.ListAlt, model.t("onDemandRules"), value = if (rules == 0) model.t("diagNone") else "$rules") { model.push("on_demand") }
            }

            Section(model.t("connectionSection")) {
                SettingsToggleRow(model.t("fake"), model.t("fakeHint"), fakeOn) { model.set("fake_dns", it) }
                SettingsDivider()
                SettingsNavRow(Icons.Filled.VpnLock, model.t("kill"), value = model.t("alwaysOnVpnHint")) {
                    runCatching { context.startActivity(Intent(Settings.ACTION_VPN_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                }
                Mix(model.t("killHintMobile"), size = 11, color = C.muted, modifier = Modifier.padding(start = 14.dp, end = 14.dp, bottom = 10.dp))
            }

            Section(model.t("coreSection")) {
                SettingsToggleRow("Mux", model.t("muxHint"), muxOn) { model.set("mux_enabled", it) }
                if (muxOn) {
                    SettingsDivider()
                    MuxConcurrency(model, s.optInt("mux_concurrency", 8))
                }
                SettingsDivider()
                SettingsSelectRow(
                    model.t("xhttpOpt"), Icons.Filled.Bolt, s.optString("xhttp_optimization", "none"),
                    listOf("none" to model.t("xhttpNone"), "normal" to model.t("xhttpNormal"), "aggressive" to model.t("xhttpAggressive")),
                ) { model.set("xhttp_optimization", it) }
                Mix(model.t("xhttpHint"), size = 11, color = C.muted, modifier = Modifier.padding(start = 14.dp, end = 14.dp, bottom = 8.dp))
                SettingsDivider()
                SettingsNavRow(Icons.Filled.Tune, model.t("xrayAdvanced")) { model.push("xray_advanced") }
            }
        }
    }
}

@Composable
private fun Section(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SettingsSectionLabel(title)
        SettingsCard { content() }
    }
}

@Composable
private fun HeroCard(model: Model, tint: Color) {
    SettingsCard {
        Row(Modifier.padding(14.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(
                Modifier.size(52.dp).clip(CircleShape)
                    .background(Brush.linearGradient(listOf(tint.copy(alpha = 0.28f), tint.copy(alpha = 0.10f)))),
                contentAlignment = Alignment.Center,
            ) { Glyph(Icons.Filled.Tune, 20.dp, tint) }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Mix(model.t("advancedTitle"), size = 18, weight = FontWeight.Bold)
                Mix(model.t("advancedHintMobile"), size = 12, color = C.muted, maxLines = 3)
            }
        }
    }
}

@Composable
private fun RowScope.StatusTile(icon: ImageVector, title: String, value: String, tint: Color) {
    val shape = RoundedCornerShape(14.dp)
    Column(
        Modifier.weight(1f).fillMaxHeight().heightIn(min = 104.dp).clip(shape)
            .background(tint.copy(alpha = if (LocalLight.current) 0.07f else 0.10f))
            .border(1.dp, tint.copy(alpha = 0.22f), shape).padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(Modifier.size(24.dp).clip(CircleShape).background(tint.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) { Glyph(icon, 13.dp, tint) }
        Mix(title, size = 11, weight = FontWeight.Medium, color = C.muted, maxLines = 2)
        Spacer(Modifier.weight(1f))
        Mix(value, size = 13, weight = FontWeight.Bold, maxLines = 2)
    }
}
