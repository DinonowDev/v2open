package app.v2open.ui

import android.Manifest
import android.content.ClipboardManager
import android.content.Context
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import app.v2open.core.Model
import app.v2open.core.Sheet
import app.v2open.core.ToastTone
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

private val fileTint = Color(0xFFF5B861)

/** Every bottom sheet of the Configs page, drawn above the tab bar. */
@Composable
fun ConfigsSheets(model: Model) {
    val sheet = model.sheet
    // Keep the last sheet while it slides out.
    var shown by remember { mutableStateOf(sheet) }
    if (sheet != null) shown = sheet
    val close = { model.sheet = null }
    SheetHost(visible = sheet != null, onDismiss = { model.closeSheet() }) {
        when (val s = shown) {
            Sheet.Add -> AddSheet(model)
            Sheet.Scan -> ScanSheet(model)
            is Sheet.ProfileMenu -> ProfileMenuSheet(model, s)
            is Sheet.GroupShare -> GroupShareSheet(model, s)
            is Sheet.Qr -> QrSheet(model, s)
            is Sheet.LockShare -> LockShareSheet(model, s)
            is Sheet.Input -> InputSheet(model, s)
            is Sheet.Confirm -> ConfirmSheet(model, s)
            is Sheet.Custom -> s.content(this)
            Sheet.Update -> UpdatePromptSheet(model)
            is Sheet.Note -> {
                SheetHeader(model.t("creatorMessage"), close = close)
                Mix(s.text, size = 14, modifier = Modifier.padding(bottom = 14.dp))
                SheetActionButton(model.t("save"), primary = true, icon = Icons.Filled.Check, onClick = close)
            }
            null -> {}
        }
    }
}

fun clipboardText(context: Context): String {
    val clip = (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).primaryClip
    return clip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(context)?.toString().orEmpty()
}

@Composable
private fun AddSheet(model: Model) {
    val context = LocalContext.current
    val files = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) model.importUri(uri)
    }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) model.sheet = Sheet.Scan else model.showToast(model.t("cameraDenied"), ToastTone.Warning)
    }
    SheetHeader(model.t("add"), model.t("addHint"), close = { model.sheet = null })
    Row(Modifier.padding(bottom = 12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        AddQuickTile(Icons.Outlined.ContentPaste, model.t("importClip"), model.t("clipHint"), C.cyan, Modifier.weight(1f)) {
            model.importText(clipboardText(context))
        }
        AddQuickTile(Icons.Filled.QrCodeScanner, model.t("qr"), model.t("qrHint"), C.speedUp, Modifier.weight(1f)) {
            if (ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) model.sheet = Sheet.Scan
            else camera.launch(Manifest.permission.CAMERA)
        }
    }
    ActionGroup(
        listOf(
            { AddActionRow(Icons.Outlined.Description, model.t("clashYaml"), model.t("clashYamlHint"), C.ping) { files.launch(arrayOf("*/*")) } },
            { AddActionRow(Icons.Filled.Tune, model.t("manual"), model.t("manualHint"), C.cyan) { model.openEditor() } },
            { AddActionRow(Icons.Filled.Cloud, model.t("warpTitle"), model.t("warpHint"), Color(0xFFF58C33)) { model.sheet = null; model.push("warp") } },
            { AddActionRow(Icons.Outlined.Folder, model.t("file"), model.t("fileHint"), fileTint) { files.launch(arrayOf("*/*")) } },
        ),
    )
    SheetActionButton(model.t("cancel"), Modifier.padding(top = 10.dp)) { model.sheet = null }
}

@Composable
private fun ColumnScope.ScanSheet(model: Model) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val photo = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            // Decoding a full-size photo takes a while; keep it off the main thread.
            val text = withContext(Dispatchers.Default) { QrCodec.decode(context, uri) }
            if (text.isNullOrBlank()) model.showToast(model.t("wrong"), ToastTone.Warning) else model.importText(text)
        }
    }
    SheetHeader(model.t("qr"), model.t("qrPoint"), back = { model.sheet = Sheet.Add }, close = { model.sheet = null })
    val shape = RoundedCornerShape(18.dp)
    Box(Modifier.fillMaxWidth().aspectRatio(1f).clip(shape).background(Color.Black).border(1.dp, C.line, shape)) {
        QrCameraView(Modifier.fillMaxSize()) { text -> model.importText(text) }
        // Viewfinder corners.
        Box(Modifier.align(Alignment.Center).fillMaxSize(0.62f).border(2.dp, C.cyan.copy(alpha = 0.85f), RoundedCornerShape(16.dp)))
    }
    Mix(model.t("qrPoint"), size = 12, color = C.muted, modifier = Modifier.padding(vertical = 10.dp).align(Alignment.CenterHorizontally))
    SheetActionButton(model.t("photosLibrary"), icon = Icons.Outlined.PhotoLibrary) {
        photo.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
    }
    SheetActionButton(model.t("cancel"), Modifier.padding(top = 8.dp)) { model.sheet = null }
}

@Composable
private fun ColumnScope.ProfileMenuSheet(model: Model, s: Sheet.ProfileMenu) {
    val p = s.profile
    val id = p.optString("id")
    val link = p.optString("link")
    fun act(block: () -> Unit) { model.sheet = null; block() }
    // File saves keep the sheet open until the picker returns (its launcher lives in this sheet).
    var fileName by remember(id) { mutableStateOf("") }
    var fileMethod by remember(id) { mutableStateOf("") }
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        model.sheet = null
        if (uri != null) model.exportTo(uri, fileMethod, JSONObject().put("id", id), fileName)
    }
    val source = p.optString("source_file")
    val openvpn = p.optString("protocol") == "openvpn"
    SheetHeader(p.optString("remark").ifEmpty { p.optString("address") }, "${p.optString("protocol").uppercase()} · ${p.optString("address")}:${p.optInt("port")}", close = { model.sheet = null })
    // Scrolls when OpenVPN export and the original file add rows on a short screen.
    Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) { ActionGroup(
        listOfNotNull<@Composable () -> Unit>(
            { AddActionRow(Icons.Filled.Sensors, model.t("pingLabel"), tint = C.ping, chevron = false) { act { model.ping(id = id) } } },
            { AddActionRow(Icons.Outlined.Link, model.t("copyLink"), tint = C.cyan, chevron = false) { act { model.copy(link) } } },
            { AddActionRow(Icons.Outlined.DataObject, model.t("copyJsonXray"), tint = C.speedUp, chevron = false) { act { model.copyProfileJson(id, "xray") } } },
            { AddActionRow(Icons.Outlined.DataObject, model.t("copyJsonSing"), tint = C.speedUp, chevron = false) { act { model.copyProfileJson(id, "singbox") } } },
            { AddActionRow(Icons.Filled.QrCode2, model.t("showQr"), tint = C.green, chevron = false) { model.sheet = Sheet.Qr(p.optString("remark"), link) } },
            { AddActionRow(Icons.Outlined.Image, model.t("shareQrImage"), tint = C.green, chevron = false) { act { model.shareQrImage(p.optString("remark"), link) } } },
            { AddActionRow(Icons.Outlined.Description, model.t("shareClash"), tint = C.speedUp, chevron = false) { act { model.copyClashYaml(p) } } },
            if (openvpn) ({
                AddActionRow(Icons.Outlined.FileDownload, model.t("exportOvpn"), tint = fileTint, chevron = false) {
                    // The core names the file (`# V2Open-Name:` / remark), as the Mac save panel does.
                    model.call("export_ovpn", JSONObject().put("id", id)) { reply ->
                        fileMethod = "export_ovpn"
                        fileName = reply.optJSONObject("data")?.optString("file_name").orEmpty().ifEmpty { "openvpn.ovpn" }
                        save.launch(fileName)
                    }
                }
            }) else null,
            if (source.isNotEmpty()) ({
                AddActionRow(Icons.Outlined.InsertDriveFile, "${model.t("exportOriginalFile")}: $source", tint = fileTint, chevron = false) {
                    fileMethod = "save_profile_file"
                    fileName = source
                    save.launch(source)
                }
            }) else null,
            { AddActionRow(Icons.Outlined.Edit, model.t("edit"), tint = C.cyan, chevron = false) { model.openEditor(p) } },
            { AddActionRow(Icons.Outlined.IosShare, model.t("share"), tint = fileTint, chevron = false) { act { model.share(link) } } },
            { AddActionRow(Icons.Outlined.Lock, model.t("lockShare"), tint = C.accent, chevron = false) { model.sheet = Sheet.LockShare(p) } },
        ),
    ) }
    Spacer(Modifier.height(10.dp))
    SheetActionButton(model.t("delete"), danger = true, icon = Icons.Outlined.Delete) { act { model.deleteProfile(id) } }
}

/** Lock part of the Mac `ProfileShareSheet`: `share_locked` to a `.v2box` file or to the clipboard. */
@Composable
private fun LockShareSheet(model: Model, s: Sheet.LockShare) {
    val p = s.profile
    val id = p.optString("id")
    var password by remember(id) { mutableStateOf("") }
    var note by remember(id) { mutableStateOf("") }
    var allowed by remember(id) { mutableStateOf("") }
    var expires by remember(id) { mutableStateOf("") }
    fun args(): JSONObject {
        val a = JSONObject().put("id", id).put("password", password).put("note", note).put("allowed_ids", allowed)
        expires.trim().toLongOrNull()?.let { a.put("expires_at", it) }
        return a
    }
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) { model.sheet = null; model.exportTo(uri, "share_locked", args(), "${p.optString("remark").ifEmpty { "config" }}.v2box") }
    }
    SheetHeader(model.t("lockShare"), p.optString("remark"), close = { model.sheet = null })
    Column(
        Modifier.heightIn(max = 520.dp).verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Mix(model.t("passwordOptional"), size = 11, color = C.muted)
        V2Field(model.t("filePassword"), password, { password = it }, icon = Icons.Filled.Key, secure = true, placeholder = "••••••••")
        V2Field(model.t("shareNote"), note, { note = it }, icon = Icons.Filled.FormatQuote, latin = false, placeholder = "")
        V2Field(model.t("allowedIds"), allowed, { allowed = it }, icon = Icons.Outlined.AccountCircle, placeholder = "id1,id2")
        V2Field(model.t("expiresAt"), expires, { expires = it }, icon = Icons.Outlined.CalendarMonth, placeholder = "unix")
        Spacer(Modifier.height(4.dp))
        SheetActionButton(model.t("lockShare"), primary = true, icon = Icons.Outlined.Lock) {
            save.launch("${p.optString("remark").ifEmpty { "config" }}.v2box")
        }
        SheetActionButton(model.t("lockCopy"), icon = Icons.Outlined.ContentCopy) {
            model.call("share_locked", args()) { response ->
                model.sheet = null
                model.copy(response.optJSONObject("data")?.optString("text").orEmpty().ifEmpty { p.optString("link") }, model.t("saved"))
            }
        }
        SheetActionButton(model.t("cancel")) { model.sheet = null }
    }
}

@Composable
private fun GroupShareSheet(model: Model, s: Sheet.GroupShare) {
    val url = s.share.optString("url")
    val count = s.share.optInt("count")
    val files = s.share.optJSONArray("files")
    fun act(block: () -> Unit) { model.sheet = null; block() }
    var fileName by remember(s.groupId) { mutableStateOf("") }
    var fileIndex by remember(s.groupId) { mutableStateOf(0) }
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        model.sheet = null
        if (uri != null) model.exportTo(uri, "save_group_file", JSONObject().put("id", s.groupId).put("index", fileIndex), fileName)
    }
    SheetHeader(model.t("shareGroup"), close = { model.sheet = null })
    val rows = buildList<@Composable () -> Unit> {
        if (url.isNotEmpty()) {
            add { AddActionRow(Icons.Outlined.Link, model.t("copySubscriptionLink"), tint = C.cyan, chevron = false) { act { model.copy(url) } } }
            add { AddActionRow(Icons.Filled.QrCode2, model.t("showQr"), tint = C.green, chevron = false) { model.sheet = Sheet.Qr(model.t("shareGroup"), url) } }
        }
        if (count > 0) {
            add { AddActionRow(Icons.Outlined.ContentCopy, "${model.t("copyAllLinks")} ($count)", tint = C.speedUp, chevron = false) { act { model.copyGroupLinks(s.groupId) } } }
            add { AddActionRow(Icons.Outlined.IosShare, model.t("share"), tint = fileTint, chevron = false) { act { model.shareGroupLinks(s.groupId) } } }
        }
        // Originals kept by `import` (Mac: "Export original file: name").
        for (i in 0 until (files?.length() ?: 0)) {
            val file = files!!.optJSONObject(i) ?: continue
            val name = file.optString("name").ifEmpty { "config" }
            val index = file.optInt("index", i)
            add {
                AddActionRow(Icons.Outlined.InsertDriveFile, "${model.t("exportOriginalFile")}: $name", tint = fileTint, chevron = false) {
                    fileName = name
                    fileIndex = index
                    save.launch(name)
                }
            }
        }
    }
    if (rows.isEmpty()) Mix(model.t("nothingToShare"), size = 13, color = C.muted, modifier = Modifier.padding(8.dp))
    else ActionGroup(rows)
    SheetActionButton(model.t("cancel"), Modifier.padding(top = 10.dp)) { model.sheet = null }
}

@Composable
private fun ColumnScope.QrSheet(model: Model, s: Sheet.Qr) {
    // Encoded off the main thread (a 640 px QR took a visible moment when the sheet opened).
    val image by produceState<androidx.compose.ui.graphics.ImageBitmap?>(null, s.link) {
        value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) { QrCodec.image(s.link) }
    }
    SheetHeader(s.title.ifEmpty { model.t("showQr") }, close = { model.sheet = null })
    if (image != null) {
        Image(
            image!!, contentDescription = model.t("showQr"), filterQuality = FilterQuality.None,
            modifier = Modifier.fillMaxWidth(0.78f).aspectRatio(1f).align(Alignment.CenterHorizontally)
                .clip(RoundedCornerShape(18.dp)).background(Color.White).padding(10.dp),
        )
    } else {
        Mix(model.t("nothingToShare"), size = 13, color = C.muted)
    }
    Spacer(Modifier.height(12.dp))
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        SheetActionButton(model.t("copyLink"), Modifier.weight(1f), icon = Icons.Outlined.Link) { model.copy(s.link) }
        SheetActionButton(model.t("share"), Modifier.weight(1f), icon = Icons.Outlined.IosShare) { model.share(s.link) }
    }
}

@Composable
private fun InputSheet(model: Model, s: Sheet.Input) {
    var value by remember(s) { mutableStateOf(s.initial) }
    val (title, subtitle, placeholder) = when (s.kind) {
        "rename" -> Triple(model.t("renameGroup"), model.t("groupRenameHint"), model.t("renameGroup"))
        "group_url" -> Triple(model.t("setGroupUrl"), model.t("groupUrl"), "https://")
        else -> Triple(model.t("filePassword"), s.payload?.fileName?.ifEmpty { null } ?: model.t("filePasswordHint"), model.t("filePassword"))
    }
    val submit = {
        when (s.kind) {
            "rename" -> s.target?.let { model.renameGroup(it, value) }
            "group_url" -> s.target?.let { model.setGroupUrl(it, value) }
            else -> s.payload?.let { if (value.isNotEmpty()) model.importPayload(it, value) }
        }
        Unit
    }
    SheetHeader(title, subtitle, close = { model.sheet = null })
    SheetTextField(
        value, { value = it }, placeholder,
        password = s.kind == "password",
        keyboard = if (s.kind == "group_url") KeyboardType.Uri else KeyboardType.Text,
        onDone = submit,
    )
    Spacer(Modifier.height(12.dp))
    SheetActionButton(
        if (s.kind == "password") model.t("unlockFile") else model.t("save"),
        primary = true,
        icon = if (s.kind == "password") Icons.Outlined.LockOpen else null,
        onClick = submit,
    )
    SheetActionButton(model.t("cancel"), Modifier.padding(top = 8.dp)) { model.sheet = null }
}

@Composable
private fun ConfirmSheet(model: Model, s: Sheet.Confirm) {
    SheetHeader(s.title, s.message)
    SheetActionButton(s.confirm ?: model.t("delete"), danger = true, icon = s.icon ?: Icons.Outlined.Delete) { model.sheet = null; s.action() }
    SheetActionButton(model.t("cancel"), Modifier.padding(top = 8.dp)) { model.sheet = null }
}
