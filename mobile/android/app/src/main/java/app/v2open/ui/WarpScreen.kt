package app.v2open.ui

import androidx.compose.ui.draw.alpha
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import app.v2open.core.ToastTone
import app.v2open.core.objects
import org.json.JSONObject

/** Port of `WarpView`: create a WARP (or WARP-on-WARP) profile, the WARP chain, and the WARP list. */
@Composable
fun WarpScreen(model: Model) {
    var name by remember { mutableStateOf("") }
    var license by remember { mutableStateOf("") }
    var wow by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }

    val warpProfiles = model.groups.flatMap { it.optJSONArray("profiles").objects() }
        .filter { (it.optJSONObject("data") ?: it).optString("protocol") == "warp" || it.optString("protocol") == "warp" }
    val chainOn = model.settings.optBoolean("warp_chain")
    val chainId = model.settings.optString("warp_chain_id")

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("warpTitle"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Mix(model.t("warpHint"), size = 13, color = C.muted)

            SettingsSectionLabel(model.t("warpCreate"))
            SettingsCard {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    V2Field(model.t("name"), name, { name = it }, Icons.Filled.TextFields, latin = false, placeholder = if (wow) "WARP-on-WARP" else "WARP")
                    V2Field(model.t("warpLicense"), license, { license = it }, Icons.Filled.Key, placeholder = "xxxxxxxx-xxxxxxxx-xxxxxxxx")
                }
                SettingsDivider()
                SettingsToggleRow(model.t("warpWow"), model.t("warpWowInfo"), wow) { wow = it }
            }
            SheetActionButton(if (busy) "…" else model.t("warpCreate"), Modifier.alpha(if (busy) 0.55f else 1f), primary = true, icon = Icons.Filled.Add) {
                if (busy) return@SheetActionButton
                busy = true
                model.warpCreate(name, license, wow) { ok ->
                    busy = false
                    if (ok) { name = ""; license = "" }
                }
            }

            SettingsSectionLabel(model.t("warpChain"))
            SettingsCard {
                SettingsToggleRow(model.t("warpChain"), model.t("warpChainInfo"), chainOn) { on ->
                    if (on && warpProfiles.isEmpty()) {
                        model.showToast(model.t("warpChainInvalid"), ToastTone.Warning)
                        return@SettingsToggleRow
                    }
                    if (on && chainId.isEmpty()) warpProfiles.firstOrNull()?.optString("id")?.let { model.set("warp_chain_id", it) }
                    model.set("warp_chain", on)
                }
                if (warpProfiles.isNotEmpty()) {
                    SettingsDivider()
                    SettingsSelectRow(
                        model.t("warpChainTarget"),
                        Icons.Filled.Link,
                        chainId,
                        warpProfiles.map { it.optString("id") to it.optString("remark", "WARP").ifEmpty { "WARP" } },
                    ) { model.set("warp_chain_id", it) }
                }
            }

            SettingsSectionLabel(model.t("warpTitle"))
            SettingsCard {
                if (warpProfiles.isEmpty()) {
                    Box(Modifier.fillMaxWidth().padding(18.dp), contentAlignment = Alignment.Center) {
                        Mix(model.t("warpNone"), size = 13, color = C.muted)
                    }
                } else {
                    warpProfiles.forEachIndexed { index, profile ->
                        if (index > 0) SettingsDivider(58.dp)
                        WarpRow(model, profile, chained = chainOn && chainId == profile.optString("id"))
                    }
                }
            }
        }
    }
}

@Composable
private fun WarpRow(model: Model, profile: JSONObject, chained: Boolean) {
    val data = profile.optJSONObject("data") ?: JSONObject()
    val registered = data.optString("private_key").isNotEmpty()
    val kind = data.optString("account_type")
    val detail = if (registered) model.t("warpRegistered") + if (kind.isEmpty()) "" else " · $kind" else model.t("warpNotRegistered")
    val wowLabel = if (data.optBoolean("warp_wow")) " · ${model.t("warpWow")}" else ""
    Row(
        Modifier.fillMaxWidth().quietClick { model.openEditor(profile) }.padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.width(32.dp), contentAlignment = Alignment.Center) { Glyph(Icons.Filled.Cloud, 20.dp, if (registered) C.cyan else C.muted) }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Mix(profile.optString("remark", "WARP").ifEmpty { "WARP" }, size = 15, weight = FontWeight.SemiBold)
            Mix(detail + wowLabel, size = 12, color = C.muted)
        }
        if (chained) Glyph(Icons.Filled.Link, 16.dp, C.cyan)
        Glyph(Icons.AutoMirrored.Filled.KeyboardArrowRight, 18.dp, C.muted.copy(alpha = 0.7f))
    }
}
