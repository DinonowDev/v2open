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

/** Port of `FragmentFinderView`: try TLS fragment candidates on the selected config (`find_fragment`) and apply the best (`fragment_apply`). */
@Composable
fun FragmentFinderScreen(model: Model) {
    var busy by remember { mutableStateOf(false) }
    var report by remember { mutableStateOf<JSONObject?>(null) }
    val scope = rememberCoroutineScope()
    val selected = model.selectedProfile
    val s = model.settings
    val current = if (s.optBoolean("fragment_enabled")) "${s.optString("fragment_length")} · ${s.optString("fragment_interval")} ms" else model.t("fragmentOff")

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("fragmentFinder"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Mix(model.t("fragmentFinderHint"), size = 13, color = C.muted)
            SettingsCard {
                SettingsNavRow(Icons.Filled.Dns, model.t("selectedConfig"), value = selected?.optString("remark") ?: model.t("none"), chevron = false) {}
                SettingsDivider()
                SettingsNavRow(Icons.Filled.ContentCut, model.t("fragmentCurrent"), value = current, chevron = false) {}
            }
            SheetActionButton(
                if (busy) model.t("testing") else model.t("fragmentFind"),
                Modifier.alpha(if (busy || selected == null) 0.55f else 1f),
                primary = true,
                icon = Icons.Filled.AutoFixHigh,
            ) {
                val id = selected?.optString("id").orEmpty()
                if (busy || id.isEmpty()) return@SheetActionButton
                busy = true
                report = null
                scope.launch {
                    val response = model.rpcNow("find_fragment", JSONObject().put("id", id))
                    busy = false
                    val data = response.optJSONObject("data")
                    if (!response.optBoolean("ok") || data == null) {
                        model.showToast(response.optString("error").ifEmpty { model.t("failed") }, ToastTone.Error)
                        return@launch
                    }
                    report = data
                }
            }
            report?.let { FragmentReport(model, it) }
        }
    }
}

@Composable
private fun FragmentReport(model: Model, report: JSONObject) {
    val baseline = report.optJSONObject("baseline") ?: JSONObject()
    val needed = report.optBoolean("needed", true)
    val best = report.optJSONObject("best")
    Mix(if (needed) model.t("fragmentNeeded") else model.t("fragmentNotNeeded"), size = 13, weight = FontWeight.SemiBold, color = if (needed) C.pingWarn else C.green)
    SettingsCard {
        CandidateRow(model.t("fragmentPlain"), baseline, highlight = false)
        report.optJSONArray("results").objects().forEach { item ->
            SettingsDivider()
            val same = best != null && best.optString("packets") == item.optString("packets") &&
                best.optString("length") == item.optString("length") && best.optString("interval") == item.optString("interval")
            CandidateRow("${item.optString("packets")} · ${item.optString("length")} · ${item.optString("interval")} ms", item, highlight = same)
        }
    }
    if (best != null) {
        SheetActionButton(model.t("fragmentApply"), primary = true, icon = Icons.Filled.Check) {
            val args = JSONObject().put("packets", best.optString("packets")).put("length", best.optString("length")).put("interval", best.optString("interval"))
            model.applyAndToast("fragment_apply", args, model.t("fragmentApplied"))
        }
    } else {
        Mix(model.t("fragmentNone"), size = 13, color = C.muted)
    }
}

@Composable
private fun CandidateRow(title: String, item: JSONObject, highlight: Boolean) {
    val ok = item.optInt("ok")
    val tries = item.optInt("tries")
    val ms = if (item.isNull("ms")) 0 else item.optInt("ms")
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Glyph(if (ok > 0) Icons.Filled.CheckCircle else Icons.Filled.Cancel, 18.dp, if (ok > 0) C.green else C.muted)
        Box(Modifier.weight(1f)) { Mix(title, size = 13, weight = if (highlight) FontWeight.Bold else FontWeight.Normal, color = if (highlight) C.cyan else C.text, maxLines = 1) }
        Mix(if (ms > 0) "$ok/$tries · $ms ms" else "$ok/$tries", size = 12, color = C.muted)
    }
}
