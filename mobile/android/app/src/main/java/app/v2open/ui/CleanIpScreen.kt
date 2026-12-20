package app.v2open.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import app.v2open.core.ToastTone
import app.v2open.core.objects
import kotlinx.coroutines.launch
import org.json.JSONObject

/** Port of `CleanIPView`: scan CDN edge IPs (`scan_clean_ips`) and put one into the selected config (`clean_ip_apply`). */
@Composable
fun CleanIpScreen(model: Model) {
    var count by remember { mutableStateOf("100") }
    var port by remember { mutableStateOf("443") }
    var ranges by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var results by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var summary by remember { mutableStateOf("") }
    val scope = rememberCoroutineScope()

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("cleanIpTitle"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Mix(model.t("cleanIpHint"), size = 13, color = C.muted)
            SettingsCard {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Box(Modifier.weight(1f)) { V2Field(model.t("cleanIpCount"), count, { count = it.filter(Char::isDigit) }, Icons.Filled.Numbers, placeholder = "100", number = true) }
                        Box(Modifier.weight(1f)) { V2Field(model.t("cleanIpPort"), port, { port = it.filter(Char::isDigit) }, Icons.Filled.Hub, placeholder = "443", number = true) }
                    }
                    V2Field(model.t("cleanIpRanges"), ranges, { ranges = it }, Icons.Filled.Lan, placeholder = "104.16.0.0/13", lines = 3)
                    Mix(model.t("cleanIpRangesHint"), size = 11, color = C.muted)
                }
            }
            SheetActionButton(
                if (busy) model.t("testing") else model.t("cleanIpScan"),
                Modifier.alpha(if (busy) 0.55f else 1f),
                primary = true,
                icon = Icons.Filled.Radar,
            ) {
                if (busy) return@SheetActionButton
                busy = true
                summary = ""
                val args = JSONObject().put("count", count.toIntOrNull() ?: 100).put("port", port.toIntOrNull() ?: 443)
                if (ranges.isNotBlank()) args.put("ranges", ranges.trim())
                scope.launch {
                    val response = model.rpcNow("scan_clean_ips", args)
                    busy = false
                    val data = response.optJSONObject("data")
                    if (!response.optBoolean("ok") || data == null) {
                        model.showToast(response.optString("error").ifEmpty { model.t("failed") }, ToastTone.Error)
                        return@launch
                    }
                    results = data.optJSONArray("results").objects()
                    summary = model.t("cleanIpSummary").replace("{ok}", data.optInt("ok").toString()).replace("{tested}", data.optInt("tested").toString())
                }
            }
            if (summary.isNotEmpty()) Mix(summary, size = 12, color = C.muted)
            if (results.isNotEmpty()) {
                SettingsSectionLabel(model.t("cleanIpResults"))
                SettingsCard {
                    results.forEachIndexed { index, item ->
                        if (index > 0) SettingsDivider()
                        CleanIpRow(model, item)
                    }
                }
            }
        }
    }
}

@Composable
private fun CleanIpRow(model: Model, item: JSONObject) {
    val ip = item.optString("ip")
    val ms = item.optInt("ms")
    val colo = item.optString("colo")
    val selected = model.selectedProfile
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Mix(ip, size = 14, weight = FontWeight.SemiBold)
            Mix(if (colo.isEmpty()) "$ms ms" else "$ms ms · $colo", size = 12, color = PingMark.color(ms))
        }
        RowIcon(Icons.Filled.ContentCopy, description = model.t("copyIp")) { model.copy(ip, model.t("copied")) }
        RowIcon(Icons.Filled.Check, description = model.t("cleanIpUse")) {
            val id = selected?.optString("id").orEmpty()
            if (id.isEmpty()) model.showToast(model.t("none"), ToastTone.Warning)
            else model.applyAndToast("clean_ip_apply", JSONObject().put("id", id).put("ip", ip), model.t("cleanIpApplied"))
        }
    }
}
