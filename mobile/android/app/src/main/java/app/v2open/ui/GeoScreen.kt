package app.v2open.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBackIos
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import app.v2open.core.Sheet
import app.v2open.core.ToastTone
import org.json.JSONObject
import java.util.Date
import java.util.Locale

private fun isRuleSet(asset: JSONObject) = asset.optString("kind") == "srs" || asset.optString("name").endsWith(".srs")

/** Port of `GeoAssetsView`: auto update, download sources, geo files and rule sets with Update / Delete. */
@Composable
fun GeoScreen(model: Model) {
    val s = model.settings
    var geoSource by remember { mutableStateOf(s.optString("geo_files_source", "v2fly/domain-list-community")) }
    var geoipSource by remember { mutableStateOf(s.optString("geoip_source", "v2fly/geoip")) }
    var interval by remember { mutableStateOf(s.optInt("geo_auto_interval_hours", 24).toString()) }
    var showRuleSets by remember { mutableStateOf(false) }
    val files = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let(model::importGeoUri) }
    val primary = model.geoAssets.filter { it.optBoolean("primary") || (!it.optBoolean("builtin", true) && !isRuleSet(it)) }
    val ruleSets = model.geoAssets.filter(::isRuleSet)

    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier.fillMaxWidth().padding(start = PageLayout.horizontal, end = PageLayout.horizontal, top = PageLayout.top, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Box(Modifier.size(32.dp).clip(CircleShape).background(C.cyan.copy(alpha = 0.14f)).quietClick { model.pop() }, contentAlignment = Alignment.Center) {
                Glyph(Icons.AutoMirrored.Filled.ArrowBackIos, 14.dp, C.cyan, Modifier.offset(x = 2.dp))
            }
            Spacer(Modifier.width(6.dp))
            Mix(model.t("geoAssets"), size = PageLayout.titleSize, weight = FontWeight.Bold, maxLines = 1, modifier = Modifier.weight(1f))
            Box(Modifier.size(32.dp).clip(CircleShape).background(C.cardElevated.copy(alpha = 0.9f)).quietClick { files.launch(arrayOf("*/*")) }, contentAlignment = Alignment.Center) {
                Glyph(Icons.Filled.Add, 16.dp, C.cyan)
            }
            Box(
                Modifier.size(32.dp).clip(CircleShape).background(C.cardElevated.copy(alpha = 0.9f)).quietClick {
                    model.sheet = Sheet.Custom("geo_menu") {
                        fun act(block: () -> Unit) { model.sheet = null; block() }
                        SheetHeader(model.t("geoAssets"), close = { model.sheet = null })
                        ActionGroup(
                            listOf(
                                { AddActionRow(Icons.Outlined.Folder, model.t("importFromFile"), tint = Color(0xFFF5B861), chevron = false) { act { files.launch(arrayOf("*/*")) } } },
                                { AddActionRow(Icons.Outlined.Link, model.t("importFromUrl"), tint = C.cyan, chevron = false) { model.sheet = Sheet.Custom("geo_url") { GeoUrlSheet(model) } } },
                                { AddActionRow(Icons.Filled.Refresh, model.t("updateAll"), tint = C.green, chevron = false) { act { model.updateGeo(null) } } },
                            ),
                        )
                        SheetActionButton(model.t("cancel"), Modifier.padding(top = 10.dp)) { model.sheet = null }
                    }
                },
                contentAlignment = Alignment.Center,
            ) {
                if (model.geoBusy == "all") CircularProgressIndicator(Modifier.size(14.dp), color = C.cyan, strokeWidth = 2.dp)
                else Glyph(Icons.Filled.MoreHoriz, 16.dp, C.cyan)
            }
        }
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).imePadding()
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("geoAutoUpdate"))
                SettingsCard {
                    SettingsToggleRow(model.t("geoAutoUpdate"), isOn = s.optBoolean("geo_auto_update", s.optBoolean("auto_update", false))) {
                        model.set("geo_auto_update", it)
                        model.set("auto_update", it)
                    }
                    SettingsDivider()
                    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        V2Field(model.t("geoAutoInterval"), interval, { interval = it }, icon = Icons.Filled.Schedule, placeholder = "24")
                        SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) {
                            val hours = interval.trim().toIntOrNull()
                            if (hours != null && hours > 0) {
                                model.set("geo_auto_interval_hours", hours)
                                model.showToast(model.t("saved"), ToastTone.Success)
                            }
                        }
                    }
                }
            }
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("geoFilesSource"))
                SettingsCard {
                    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        V2Field(model.t("geositeSource"), geoSource, { geoSource = it }, icon = Icons.Filled.Public, placeholder = "v2fly/domain-list-community")
                        V2Field(model.t("geoipSource"), geoipSource, { geoipSource = it }, icon = Icons.Outlined.Map, placeholder = "v2fly/geoip")
                        SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) {
                            model.set("geo_files_source", geoSource.trim())
                            model.set("geoip_source", geoipSource.trim())
                            model.showToast(model.t("saved"), ToastTone.Success)
                        }
                    }
                }
            }
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("assetsSection"))
                SettingsCard {
                    if (primary.isEmpty()) Box(Modifier.fillMaxWidth().padding(18.dp), contentAlignment = Alignment.Center) { Mix(model.t("empty"), size = 13, color = C.muted) }
                    primary.forEachIndexed { i, asset -> if (i > 0) SettingsDivider(); AssetRow(model, asset) }
                }
            }
            if (ruleSets.isNotEmpty()) Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.weight(1f)) { SettingsSectionLabel(model.t("ruleSetsSection")) }
                    ChipButton(model.t(if (showRuleSets) "hide" else "show"), filled = showRuleSets) { showRuleSets = !showRuleSets }
                }
                if (showRuleSets) SettingsCard {
                    ruleSets.forEachIndexed { i, asset -> if (i > 0) SettingsDivider(); AssetRow(model, asset) }
                }
            }
        }
    }
}

@Composable
private fun AssetRow(model: Model, asset: JSONObject) {
    val name = asset.optString("name")
    Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Mix(name, size = 15, weight = FontWeight.SemiBold, maxLines = 1)
            Mix(assetSubtitle(model, asset), size = 12, color = C.muted, maxLines = 1)
        }
        if (model.geoBusy == name) CircularProgressIndicator(Modifier.size(16.dp), color = C.cyan, strokeWidth = 2.dp)
        else ChipButton(model.t("updateAsset")) { model.updateGeo(name) }
        if (!asset.optBoolean("builtin", true)) Box(Modifier.size(28.dp).quietClick {
            model.call("delete_geo_asset", JSONObject().put("name", name))
        }, contentAlignment = Alignment.Center) { Glyph(Icons.Outlined.Delete, 16.dp, C.danger) }
    }
}

private fun assetSubtitle(model: Model, asset: JSONObject): String {
    if (!asset.optBoolean("exists")) return model.t("missingAsset")
    val size = asset.optLong("size")
    val sizeText = when {
        size >= 1_000_000 -> String.format(Locale.US, "%.1f MB", size / 1_000_000.0)
        size >= 1000 -> String.format(Locale.US, "%.0f KB", size / 1000.0)
        else -> "$size B"
    }
    val updated = asset.optLong("updated_at")
    if (updated <= 0) return sizeText
    // Like the Mac's fa_IR formatter: Persian (solar Hijri) calendar in Persian, Gregorian otherwise.
    val locale = if (model.language == "fa") android.icu.util.ULocale("fa_IR@calendar=persian") else android.icu.util.ULocale.US
    return "$sizeText · " + android.icu.text.DateFormat.getDateTimeInstance(android.icu.text.DateFormat.MEDIUM, android.icu.text.DateFormat.SHORT, locale).format(Date(updated * 1000))
}

@Composable
private fun GeoUrlSheet(model: Model) {
    var name by remember { mutableStateOf("") }
    var url by remember { mutableStateOf("") }
    SheetHeader(model.t("importFromUrl"), close = { model.sheet = null })
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        V2Field(model.t("assetName"), name, { name = it }, icon = Icons.Outlined.Description, placeholder = "custom.dat")
        V2Field(model.t("assetUrl"), url, { url = it }, icon = Icons.Outlined.Link, placeholder = "https://")
        SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) {
            model.call("add_geo_asset", JSONObject().put("name", name.trim()).put("url", url.trim()), ok = model.t("imported")) { model.sheet = null }
        }
    }
}
