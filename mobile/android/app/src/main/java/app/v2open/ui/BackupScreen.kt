package app.v2open.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import app.v2open.core.Sheet
import org.json.JSONObject

/**
 * Port of `BackupSettingsView`: .v2box package options, local backups (create, restore, rename,
 * export, delete) and file import. The Mac's iCloud card has no Android counterpart and is left out.
 */
@Composable
fun BackupScreen(model: Model) {
    var password by rememberSaveable { mutableStateOf("") }
    var note by rememberSaveable { mutableStateOf("") }
    var allowedIds by rememberSaveable { mutableStateOf("") }
    var expiresAt by rememberSaveable { mutableStateOf("") }
    var allowForeign by rememberSaveable { mutableStateOf(false) }
    var exportId by remember { mutableStateOf("") }

    val exportPackage = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val args = JSONObject().put("password", password).put("note", note).put("allowed_ids", allowedIds)
        expiresAt.trim().toLongOrNull()?.let { args.put("expires_at", it) }
        model.exportTo(uri, "export_package", args, "V2Open.v2box")
    }
    val exportBackup = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri != null && exportId.isNotEmpty()) model.exportTo(uri, "export_backup", JSONObject().put("id", exportId), "V2Open-backup.json")
    }
    val importPackage = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) model.importFrom(uri, "import_package", JSONObject().put("password", password).put("allow_foreign", allowForeign))
    }
    val importBackup = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) model.importFrom(uri, "import_backup")
    }

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("backup"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).imePadding()
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            SettingsCard {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        V2Field(model.t("filePassword"), password, { password = it }, icon = Icons.Filled.Key, secure = true, placeholder = "••••••••")
                        Mix(model.t("passwordOptional") + " " + model.t("v2boxPasswordHint"), size = 11, color = C.muted)
                    }
                    V2Field(model.t("shareNote"), note, { note = it }, icon = Icons.Filled.FormatQuote, latin = false, placeholder = "")
                    V2Field(model.t("allowedIds"), allowedIds, { allowedIds = it }, icon = Icons.Outlined.AccountCircle, placeholder = "id1,id2")
                    V2Field(model.t("expiresAt"), expiresAt, { expiresAt = it }, icon = Icons.Outlined.CalendarMonth, placeholder = "unix")
                }
                SettingsDivider()
                SettingsToggleRow(model.t("allowForeignDevice"), isOn = allowForeign) { allowForeign = it }
            }
            SettingsCard {
                SettingsNavRow(Icons.Outlined.Backup, model.t("backupNow"), chevron = false) { model.call("backup", ok = model.t("saved")) }
                SettingsDivider(inset = 58.dp)
                SettingsNavRow(Icons.Outlined.Upload, model.t("exportPackage"), chevron = false) { exportPackage.launch("V2Open.v2box") }
                SettingsDivider(inset = 58.dp)
                SettingsNavRow(Icons.Outlined.Download, model.t("importPackage"), chevron = false) { importPackage.launch(arrayOf("*/*")) }
                SettingsDivider(inset = 58.dp)
                SettingsNavRow(Icons.Outlined.MoveToInbox, model.t("importBackup"), chevron = false) { importBackup.launch(arrayOf("*/*")) }
            }
            val backups = model.backups
            SettingsCard {
                if (backups.isEmpty()) {
                    Box(Modifier.fillMaxWidth().padding(18.dp), contentAlignment = Alignment.Center) {
                        Mix(model.t("empty"), size = 13, color = C.muted)
                    }
                } else {
                    backups.forEachIndexed { index, item ->
                        if (index > 0) SettingsDivider(inset = 14.dp)
                        BackupRow(model, item) { id -> exportId = id; exportBackup.launch("V2Open-backup.json") }
                    }
                }
            }
        }
    }
}

/** A backup's name is the unix time it was made unless renamed; show that as a date. */
private fun backupTitle(model: Model, name: String): String =
    name.toLongOrNull()?.takeIf { it > 1_000_000_000L }?.let { formatDateTime(model.language, it) } ?: name

@Composable
private fun BackupRow(model: Model, item: JSONObject, export: (String) -> Unit) {
    val id = item.optString("id")
    val name = item.optString("name").ifEmpty { id }
    Column(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Mix(backupTitle(model, name), size = 15, weight = FontWeight.SemiBold, maxLines = 1)
        Mix(id, size = 11, color = C.muted, maxLines = 1)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ChipButton(model.t("restore")) {
                model.sheet = Sheet.Confirm(model.t("restore"), model.t("confirmRestore"), confirm = model.t("restore"), icon = Icons.Filled.Restore) {
                    model.call("restore", JSONObject().put("id", id), ok = model.t("imported"))
                }
            }
            ChipButton(model.t("renameBackup")) { renameSheet(model, id, name) }
            ChipButton(model.t("exportBackup")) { export(id) }
            ChipButton(model.t("deleteBackup")) {
                model.sheet = Sheet.Confirm(model.t("deleteBackup"), model.t("confirmDeleteBackup"), confirm = model.t("deleteBackup")) {
                    model.call("delete_backup", JSONObject().put("id", id))
                }
            }
        }
    }
}

private fun renameSheet(model: Model, id: String, initial: String) {
    model.sheet = Sheet.Custom("rename_backup") {
        var name by remember { mutableStateOf(initial) }
        fun save() {
            val trimmed = name.trim()
            if (trimmed.isEmpty()) return
            model.sheet = null
            model.call("rename_backup", JSONObject().put("id", id).put("name", trimmed), ok = model.t("saved"))
        }
        SheetHeader(model.t("renameBackup"), close = { model.sheet = null })
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            SheetTextField(name, { name = it }, model.t("name")) { save() }
            SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check) { save() }
        }
    }
}
