package app.v2open.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.Info
import androidx.compose.runtime.*
import android.content.Intent
import android.provider.Settings
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import app.v2open.core.Locales
import app.v2open.core.AppIcon
import app.v2open.core.Model
import app.v2open.core.ToastTone

/**
 * Port of `SettingsView`. Rows that only make sense on a Mac (menu bar, Dock, system proxy, app icon,
 * slider/FAB) are left out; Routing, DNS, Backup and Logs arrive with the rest of phase 3.
 */
@Composable
fun SettingsScreen(model: Model) {
    val s = model.settings
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState())
            .padding(horizontal = PageLayout.horizontal)
            .padding(bottom = PageLayout.bottom + PageLayout.tabBarClearance),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        PageHeader(model.t("settings"))

        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SettingsSectionLabel(model.t("general"))
            SettingsCard {
                SettingsSelectRow(model.t("language"), Icons.Filled.Language, model.language, Locales.options) { model.set("language", it) }
                SettingsDivider()
                SettingsSelectRow(
                    model.t("log"), Icons.Filled.Notes, s.optString("loglevel", "none"),
                    listOf("none", "error", "warning", "info", "debug").map { it to model.t("log" + it.replaceFirstChar(Char::uppercase)) },
                ) { model.set("loglevel", it) }
                SettingsDivider()
                SettingsSelectRow(
                    model.t("theme"), Icons.Filled.Contrast, s.optString("theme", "dark"),
                    listOf("dark" to model.t("themeDark"), "light" to model.t("themeLight"), "system" to model.t("themeSystem")),
                ) { model.set("theme", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("glassy"), isOn = s.optBoolean("glassy", false)) { model.set("glassy", it) }
                SettingsDivider()
                SettingsSelectRow(
                    model.t("connectButtonSize"), Icons.Filled.RadioButtonUnchecked, s.optString("connect_button_size", "medium"),
                    listOf("small" to model.t("sizeSmall"), "medium" to model.t("sizeMedium"), "large" to model.t("sizeLarge")),
                ) { model.set("connect_button_size", it) }
                SettingsDivider()
                SettingsSelectRow(
                    model.t("appIcon"), Icons.Filled.Image, s.optString("app_icon", "default"),
                    AppIcon.options.map { (value, key) -> value to model.t(key) },
                ) { model.set("app_icon", it) }
                // The launcher entry switches when the app is left (switching it now would close the app).
                if (s.optString("app_icon", "default") != model.appliedIcon) {
                    Mix(model.t("appIconAfterLeaving"), size = 11, color = C.muted, modifier = Modifier.padding(start = 14.dp, end = 14.dp, bottom = 10.dp))
                }
                SettingsDivider()
                SettingsToggleRow(model.t("legacySlider"), isOn = s.optBoolean("legacy_slider", false)) { model.set("legacy_slider", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("fabFixed"), isOn = s.optBoolean("fab_fixed", false)) { model.set("fab_fixed", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("fabHomeOnly"), isOn = s.optBoolean("fab_home_only", false)) { model.set("fab_home_only", it) }
                SettingsDivider()
                SettingsNavRow(Icons.Filled.Restore, model.t("resetAppearance"), chevron = false) { model.resetAppearance() }
                SettingsDivider()
                SettingsToggleRow(model.t("autoCheckUpdates"), model.t("autoCheckUpdatesHint"), s.optBoolean("app_update_check", true)) { model.set("app_update_check", it) }
                SettingsDivider()
                SettingsNavRow(Icons.Filled.SystemUpdate, model.t("checkForUpdates"), chevron = false) { model.checkForUpdates(interactive = true) }
            }
            SettingsCard {
                SettingsToggleRow(model.t("insecure"), isOn = s.optBoolean("allow_insecure", false)) { model.set("allow_insecure", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("ipv6"), isOn = s.optBoolean("prefer_ipv6", false)) { model.set("prefer_ipv6", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("autoReconnect"), model.t("autoReconnectHint"), s.optBoolean("auto_reconnect", true)) { model.set("auto_reconnect", it) }
                SettingsDivider()
                val hwid = s.optString("hwid")
                SettingsNavRow(Icons.Filled.Tag, model.t("deviceId"), value = hwid.take(10), chevron = false) { model.copy(hwid) }
                SettingsDivider()
                SettingsToggleRow(model.t("sendHwid"), model.t("sendHwidHint"), s.optBoolean("send_hwid", false)) { model.set("send_hwid", it) }
                SettingsDivider()
                SettingsToggleRow("Mux", isOn = s.optBoolean("mux_enabled", false)) { model.set("mux_enabled", it) }
                if (s.optBoolean("mux_enabled", false)) {
                    SettingsDivider()
                    MuxConcurrency(model, s.optInt("mux_concurrency", 8))
                }
            }
        }

        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SettingsSectionLabel(model.t("configs"))
            SettingsCard {
                SettingsToggleRow(model.t("subAutoUpdate"), model.t("subLastUpdate"), s.optBoolean("sub_auto_update", false)) { model.set("sub_auto_update", it) }
                SettingsDivider()
                SettingsSelectRow(
                    model.t("subAutoInterval"), Icons.Filled.Schedule, s.optInt("sub_auto_interval_hours", 24).toString(),
                    listOf("6", "12", "24", "48", "72").map { it to it },
                ) { model.set("sub_auto_interval_hours", it.toInt()) }
                SettingsDivider()
                SettingsToggleRow(model.t("throughputTest"), model.t("benchHint"), s.optBoolean("throughput_test", false)) { model.set("throughput_test", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("smartConnect"), model.t("smartConnectHint"), s.optBoolean("smart_connect", false)) { model.set("smart_connect", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("smartHistory"), model.t("smartHistoryHint"), s.optBoolean("smart_use_history", true)) { model.set("smart_use_history", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("autoConnectBest"), model.t("autoConnectBestHint"), s.optBoolean("auto_connect_best", false)) { model.set("auto_connect_best", it) }
                SettingsDivider()
                SettingsSelectRow(
                    model.t("smartStrategy"), Icons.Filled.Flag, s.optString("smart_strategy", "winner"),
                    listOf("winner" to model.t("smartWinner"), "urltest" to model.t("smartUrltest")),
                ) { model.set("smart_strategy", it) }
            }
        }

        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SettingsSectionLabel(model.t("networkSection"))
            SettingsCard {
                SettingsNavRow(Icons.Filled.CallSplit, model.t("routing")) { model.push("routing") }
                SettingsDivider(58.dp)
                SettingsNavRow(Icons.Filled.Dns, model.t("dns")) { model.push("dns") }
                SettingsDivider(inset = 58.dp)
                SettingsNavRow(Icons.Filled.SettingsEthernet, model.t("networkSection")) { model.push("network_settings") }
                SettingsDivider(58.dp)
                SettingsNavRow(Icons.Filled.Cloud, model.t("warpTitle"), value = if (s.optBoolean("warp_chain")) model.t("warpChain") else "") { model.push("warp") }
                SettingsDivider(58.dp)
                SettingsNavRow(Icons.Filled.Tune, model.t("xrayAdvanced")) { model.push("xray_advanced") }
                SettingsDivider(58.dp)
                SettingsNavRow(Icons.Filled.Apps, model.t("apps"), value = appsModeLabel(model)) { model.push("apps") }
                SettingsDivider(58.dp)
                SettingsNavRow(Icons.Filled.WifiProtectedSetup, model.t("onDemandTitle"), value = if (s.optBoolean("on_demand")) model.t("enabled") else "") { model.push("on_demand") }
                SettingsDivider(58.dp)
                SettingsNavRow(Icons.Filled.Tune, model.t("advanced")) { model.push("advanced") }
            }
            SettingsCard {
                SettingsToggleRow(model.t("startOnBoot"), model.t("startOnBootHint"), s.optBoolean("start_on_boot", false)) { model.set("start_on_boot", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("automationApps"), model.t("automationAppsHint"), s.optBoolean("allow_automation", false)) { model.set("allow_automation", it) }
                SettingsDivider()
                val context = LocalContext.current
                SettingsNavRow(Icons.Filled.VpnLock, model.t("alwaysOnVpn"), value = model.t("alwaysOnVpnHint")) {
                    runCatching { context.startActivity(Intent(Settings.ACTION_VPN_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                }
            }
            SettingsSectionLabel(model.t("notificationsSection"))
            SettingsCard {
                SettingsToggleRow(model.t("notifyDisconnect"), model.t("notifyDisconnectHint"), s.optBoolean("notify_disconnect", true)) { model.set("notify_disconnect", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("notifyErrors"), model.t("notifyErrorsHint"), s.optBoolean("notify_errors", true)) { model.set("notify_errors", it) }
                SettingsDivider()
                SettingsToggleRow(model.t("notifySubscription"), model.t("notifySubscriptionHint"), s.optBoolean("notify_subscription", true)) { model.set("notify_subscription", it) }
            }
        }

        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SettingsSectionLabel(model.t("dataSection"))
            SettingsCard {
                SettingsNavRow(Icons.Filled.History, model.t("backup")) { model.push("backup") }
                SettingsDivider(inset = 58.dp)
                SettingsNavRow(Icons.Filled.Restore, model.t("reset"), tint = Color(0xFFFFB861), chevron = false) { model.confirmWipe("reset") }
                SettingsDivider(inset = 58.dp)
                SettingsNavRow(Icons.Outlined.DeleteOutline, model.t("erase"), tint = Color(0xFFFF5C73), chevron = false) { model.confirmWipe("erase") }
                SettingsDivider(inset = 58.dp)
                SettingsNavRow(Icons.Outlined.Description, model.t("logs")) { model.push("logs") }
                SettingsDivider(inset = 58.dp)
                SettingsNavRow(Icons.Filled.MedicalServices, model.t("diagnostics")) { model.push("diagnostics") }
                SettingsDivider(inset = 58.dp)
                SettingsNavRow(Icons.Filled.Build, model.t("more")) { model.push("more") }
                SettingsDivider(inset = 58.dp)
                SettingsNavRow(Icons.Outlined.Info, model.t("about")) { model.push("about") }
            }
        }
    }
}

@Composable
internal fun MuxConcurrency(model: Model, current: Int) {
    var text by remember(current) { mutableStateOf(current.toString()) }
    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        SettingsSectionLabel(model.t("muxConcurrency"))
        val save = {
            text.toIntOrNull()?.takeIf { it > 0 }?.let { model.set("mux_concurrency", it) }
            model.showToast(model.t("saved"), ToastTone.Success)
        }
        SheetTextField(text, { text = it.filter(Char::isDigit).take(3) }, "8", keyboard = KeyboardType.Number, autoFocus = false, onDone = save)
        SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check, onClick = save)
    }
}
