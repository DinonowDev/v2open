package app.v2open.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import app.v2open.core.ToastTone
import kotlinx.coroutines.launch

/**
 * Port of `NetworkSettingsView` ("network_settings"): tunnel MTU, the MTU optimizer and the tunnel
 * options that apply to the Android VPN. Left out on purpose:
 * - SOCKS/HTTP inbounds, LAN sharing and the Clash port: the mobile tunnel has no local listeners
 *   (`mobile_config` turns them off).
 * - The MasterDNS MTU bounds, parallelism/retries/timeout, "optimize" and "save log": they tune
 *   the MasterDNS sidecar, which the phone does not run yet (the TUN test has its own range).
 * - Xray as TUN, include all networks / APNs / cellular services, memory limit, reset tunnel:
 *   macOS/iOS Network Extension options.
 */
@Composable
fun NetworkScreen(model: Model) {
    val s = model.settings
    fun num(key: String, def: Int) = s.optInt(key, def).toString()
    var mtu by rememberSaveable { mutableStateOf(num("mtu", 1500)) }
    var running by remember { mutableStateOf(false) }

    fun saveInts(vararg pairs: Pair<String, String>) {
        val values = pairs.map { (key, text) -> key to text.trim().toIntOrNull() }
        if (values.any { it.second == null || it.second!! <= 0 }) {
            model.showToast(model.t("failed"), ToastTone.Warning)
            return
        }
        values.forEach { (key, value) -> model.set(key, value!!) }
        model.showToast(model.t("saved"), ToastTone.Success)
    }

    val scope = rememberCoroutineScope()
    // The search makes several requests (each up to the speed-test timeout); the core runs it
    // without its lock, and here it runs off the main thread.
    fun runOptimizer() {
        if (running) return
        running = true
        scope.launch {
            val response = model.rpcNow("optimize_mtu")
            running = false
            model.refresh()
            if (!response.optBoolean("ok")) {
                model.showToast(response.optString("error").ifEmpty { model.t("failed") }, ToastTone.Error)
                return@launch
            }
            val found = response.optJSONObject("data")?.optJSONObject("result")?.optInt("mtu") ?: 0
            if (found > 0) mtu = found.toString()
            model.showToast("${model.t("mtuLastResult")}: $found", ToastTone.Success)
        }
    }

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("networkSection"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).imePadding()
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("tunnelOptions"))
                SettingsCard {
                    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        V2Field("MTU", mtu, { mtu = it.filter(Char::isDigit) }, Icons.Filled.SwapVert, placeholder = "1500", number = true)
                        SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) { saveInts("mtu" to mtu) }
                    }
                    SettingsDivider()
                    SettingsToggleRow(model.t("enforceRoutes"), isOn = s.optBoolean("enforce_routes", false)) { model.set("enforce_routes", it) }
                    SettingsDivider()
                    SettingsToggleRow(model.t("includeLocal"), isOn = s.optBoolean("include_local", false)) { model.set("include_local", it) }
                    SettingsDivider()
                    SettingsSelectRow(
                        model.t("xhttpOpt"), Icons.Filled.Bolt, s.optString("xhttp_optimization", "none"),
                        listOf("none" to model.t("xhttpNone"), "normal" to model.t("xhttpNormal"), "aggressive" to model.t("xhttpAggressive")),
                    ) { model.set("xhttp_optimization", it) }
                    SettingsDivider()
                    SettingsToggleRow(model.t("loggingEnabled"), isOn = s.optBoolean("logging_enabled", true)) { model.set("logging_enabled", it) }
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("mtuOptimizer"))
                SettingsCard {
                    SettingsToggleRow(model.t("mtuOptimizeOnConnect"), isOn = s.optBoolean("mtu_optimize_on_connect", false)) {
                        model.set("mtu_optimize_on_connect", it)
                    }
                    SettingsDivider()
                    Mix(
                        "${model.t("mtuLastResult")}: ${s.optInt("mtu_last_result", 0)}",
                        size = 12, color = C.muted, modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
                    )
                    SettingsDivider()
                    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Mix(model.t("tunMtuProbe"), size = 12, color = C.muted)
                        SheetActionButton(
                            if (running) "${model.t("runMtuOptimize")}…" else model.t("runMtuOptimize"),
                            primary = true, icon = Icons.Filled.MonitorHeart,
                        ) { runOptimizer() }
                    }
                }
            }
        }
    }
}
