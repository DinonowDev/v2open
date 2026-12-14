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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.v2open.core.CloudFolder
import app.v2open.core.Model
import app.v2open.core.Sheet
import app.v2open.core.ToastTone
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The Mac's `AdvancedSettingsView`, with what applies on Android: On Demand, Fake DNS, the kill
 * switch (Android's own Always-on VPN + "Block connections without VPN"), Mux, XHTTP and Xray, and
 * a cloud folder in place of iCloud ([CloudFolder]). LAN / proxy sharing and the Apple tunnel
 * flags are left out: the core turns local listeners off on mobile, and the rest are macOS
 * Network Extension options.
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
                // The grant check is a binder call: off the main thread.
                val cloud by produceState(false, model.foreground) { value = withContext(Dispatchers.IO) { CloudFolder.folder(context) != null } }
                StatusTile(Icons.Filled.Cloud, model.t("cloudFolderTitle"), if (cloud) model.t("enabled") else model.t("diagNone"), if (cloud) C.speedUp else C.muted)
            }

            Section(model.t("onDemandTitle")) {
                Mix(model.t("onDemandDesc"), size = 12, color = C.muted, modifier = Modifier.padding(start = 14.dp, end = 14.dp, top = 12.dp, bottom = 2.dp))
                SettingsToggleRow(model.t("demand"), model.t("onDemandEmpty"), demandOn) { model.set("on_demand", it) }
                SettingsDivider()
                SettingsNavRow(Icons.Filled.ListAlt, model.t("onDemandRules"), value = if (rules == 0) model.t("diagNone") else "$rules") { model.push("on_demand") }
            }

            CloudSection(model)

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

/** The Mac's iCloud card, on a folder the user picks (Google Drive, Dropbox, the phone…). */
@Composable
private fun CloudSection(model: Model) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var tick by remember { mutableIntStateOf(0) }
    val folderState = produceState<android.net.Uri?>(null, tick, model.foreground) { value = withContext(Dispatchers.IO) { CloudFolder.folder(context) } }
    val folder = folderState.value
    var folderName by remember { mutableStateOf("") }
    var items by remember { mutableStateOf(emptyList<CloudFolder.Item>()) }
    var auto by remember { mutableStateOf(CloudFolder.autoSync(context)) }
    var busy by remember { mutableStateOf(false) }
    // Reloads when the app comes back too: auto sync writes V2Open-latest.json while it is away.
    LaunchedEffect(folder, tick, model.foreground) {
        if (folder == null) { items = emptyList(); folderName = ""; return@LaunchedEffect }
        val (name, list) = withContext(Dispatchers.IO) {
            CloudFolder.folderName(context, folder) to runCatching { CloudFolder.list(context, folder) }.getOrDefault(emptyList())
        }
        folderName = name
        items = list
    }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { tree ->
        if (tree != null) {
            runCatching { CloudFolder.choose(context, tree) }
                .onSuccess { tick++ }
                .onFailure { model.showToast(model.t("failed"), ToastTone.Error) }
        }
    }
    fun run(work: suspend () -> Unit) {
        if (busy) return
        busy = true
        scope.launch { try { work() } finally { busy = false; tick++ } }
    }

    Section(model.t("cloudFolderTitle")) {
        Mix(model.t("cloudFolderDesc"), size = 12, color = C.muted, modifier = Modifier.padding(start = 14.dp, end = 14.dp, top = 12.dp, bottom = 2.dp))
        SettingsNavRow(
            Icons.Filled.Folder,
            if (folder == null) model.t("cloudChooseFolder") else folderName.ifEmpty { model.t("cloudFolderTitle") },
            value = if (folder == null) "" else model.t("cloudChangeFolder"),
        ) { pick.launch(null) }
        if (folder != null) {
            SettingsDivider()
            SettingsToggleRow(model.t("icloudAutoSync"), model.t("cloudAutoSyncHint") + " " + model.t("cloudPlainHint"), auto) {
                auto = it
                CloudFolder.setAutoSync(context, it)
            }
            SettingsDivider()
            SettingsNavRow(Icons.Filled.CloudUpload, model.t("icloudManualBackup"), chevron = false) {
                run {
                    val ok = withContext(Dispatchers.IO) { CloudFolder.backupNow(context, folder) }
                    model.showToast(model.t(if (ok) "icloudBackupSuccess" else "failed"), if (ok) ToastTone.Success else ToastTone.Error)
                }
            }
            SettingsDivider()
            Mix(model.t("icloudBackups"), size = 12, weight = FontWeight.SemiBold, color = C.muted, modifier = Modifier.padding(start = 14.dp, end = 14.dp, top = 8.dp))
            if (items.isEmpty()) {
                Mix(model.t("noCloudBackups"), size = 12, color = C.muted, modifier = Modifier.padding(start = 14.dp, end = 14.dp, top = 6.dp, bottom = 12.dp))
            } else {
                items.take(6).forEach { item ->
                    SettingsDivider()
                    CloudRow(model, item,
                        restore = {
                            model.sheet = Sheet.Confirm(model.t("restore"), model.t("icloudRestoreConfirm"), confirm = model.t("restore"), icon = Icons.Filled.Restore) {
                                run {
                                    val error = withContext(Dispatchers.IO) { CloudFolder.restore(context, item.uri) }
                                    model.refresh()
                                    if (error == null) model.showToast(model.t("icloudRestoreSuccess"), ToastTone.Success)
                                    else model.showToast("${model.t("failed")}: $error", ToastTone.Error)
                                }
                            }
                        },
                        delete = {
                            model.sheet = Sheet.Confirm(model.t("deleteBackup"), model.t("icloudDeleteConfirm"), confirm = model.t("deleteBackup")) {
                                run {
                                    val ok = withContext(Dispatchers.IO) { CloudFolder.delete(context, item.uri) }
                                    model.showToast(model.t(if (ok) "icloudDeleteSuccess" else "failed"), if (ok) ToastTone.Success else ToastTone.Error)
                                }
                            }
                        },
                    )
                }
                Spacer(Modifier.height(6.dp))
            }
        }
    }
}

@Composable
private fun CloudRow(model: Model, item: CloudFolder.Item, restore: () -> Unit, delete: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(Modifier.size(32.dp).clip(RoundedCornerShape(10.dp)).background(C.cyan.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
            Glyph(if (item.latest) Icons.Filled.Sync else Icons.Filled.Cloud, 14.dp, C.cyan)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Mix(if (item.latest) model.t("icloudAutoSync") else item.name.removePrefix("V2Open-").removeSuffix(".json"), size = 13, weight = FontWeight.SemiBold, maxLines = 1)
            if (item.modified > 0) Mix(formatDateTime(model.language, item.modified / 1000), size = 11, color = C.muted, maxLines = 1)
        }
        ChipButton(model.t("restore"), onClick = restore)
        ChipButton(model.t("delete"), onClick = delete)
    }
}
