package app.v2open.ui

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.outlined.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.input.ImeAction
import androidx.core.content.ContextCompat
import app.v2open.core.Sheet
import app.v2open.core.ToastTone
import org.json.JSONArray
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import app.v2open.core.objects
import org.json.JSONObject

@Composable
fun ConfigsScreen(model: Model) {
    val context = LocalContext.current
    val collapsed = remember { mutableStateListOf<String>() }
    var searching by rememberSaveable { mutableStateOf(false) }
    var query by rememberSaveable { mutableStateOf("") }
    val selectedId = model.settings.optString("selected_id")
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) model.sheet = Sheet.Scan else model.showToast(model.t("cameraDenied"), ToastTone.Warning)
    }
    val groups = filteredGroups(model, query)
    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = PageLayout.horizontal, end = PageLayout.horizontal, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
        verticalArrangement = Arrangement.spacedBy(PageLayout.sectionGap),
    ) {
        item {
            PageHeader(model.t("configs")) {
                val active = searching || query.isNotEmpty()
                Box(
                    Modifier.size(36.dp).clip(CircleShape)
                        .background(if (active) C.cyan.copy(alpha = 0.16f) else C.cardElevated)
                        .border(1.dp, if (active) C.cyan.copy(alpha = 0.4f) else C.line, CircleShape)
                        .quietClick { searching = !searching; if (!searching) query = "" },
                    contentAlignment = Alignment.Center,
                ) { Glyph(if (searching) Icons.Filled.Close else Icons.Filled.Search, 18.dp, if (active) C.cyan else C.text) }
            }
        }
        if (searching) {
            item { ConfigSearchField(query, { query = it }, model.t("search")) }
        }
        item {
            ConfigActionBar(
                sortTitle = "${model.t("sort")} · ${sortLabel(model)}",
                onAdd = { model.sheet = Sheet.Add },
                onQR = {
                    if (ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) model.sheet = Sheet.Scan
                    else camera.launch(Manifest.permission.CAMERA)
                },
                onSort = { model.cycleSort() },
                onPing = { model.ping() },
                onUpdate = { model.updateGroup() },
            )
        }
        if (groups.isEmpty()) {
            item { Mix(model.t("empty"), size = 13, color = C.muted, modifier = Modifier.padding(14.dp)) }
        }
        items(groups, key = { it.optString("id") }) { group ->
            val gid = group.optString("id")
            GroupCard(model, group, expanded = gid !in collapsed || query.isNotBlank(), selectedId = selectedId) {
                if (gid in collapsed) collapsed.remove(gid) else collapsed.add(gid)
            }
        }
    }
}

/** Port of `filteredGroups` / `sortedProfiles` from the Mac Configs page. */
private fun filteredGroups(model: Model, query: String): List<JSONObject> {
    val q = query.trim().lowercase()
    return model.groups.mapNotNull { group ->
        var profiles = sortedProfiles(group.optJSONArray("profiles").objects(), model.sortBy)
        if (q.isNotEmpty()) {
            profiles = profiles.filter { p ->
                "${p.optString("remark")} ${p.optString("address")} ${p.optString("protocol")}".lowercase().contains(q)
            }
            val name = group.optString("name").ifEmpty { model.t("local") }.lowercase()
            if (profiles.isEmpty() && !name.contains(q)) return@mapNotNull null
        }
        JSONObject(group.toString()).put("profiles", JSONArray(profiles))
    }
}

private fun sortedProfiles(profiles: List<JSONObject>, sortBy: String): List<JSONObject> = when (sortBy) {
    "name" -> profiles.sortedWith(compareBy(String.CASE_INSENSITIVE_ORDER) { it.optString("remark") })
    "ping" -> profiles.sortedBy { it.optLong("ping").let { v -> if (v > 0) v else 99999L } }
    "download" -> profiles.sortedByDescending { it.optLong("download_bps") }
    "upload" -> profiles.sortedByDescending { it.optLong("upload_bps") }
    "time" -> profiles.sortedByDescending { it.optLong("created_at") }
    else -> profiles
}

private fun sortLabel(model: Model) = model.t(
    when (model.sortBy) {
        "name" -> "sortName"
        "ping" -> "sortPing"
        "download" -> "sortDownload"
        "upload" -> "sortUpload"
        "time" -> "sortTime"
        else -> "sortDefault"
    },
)

/** `ConfigSearchField`: capsule with a cyan magnifier badge and a clear button. */
@Composable
private fun ConfigSearchField(query: String, onChange: (String) -> Unit, placeholder: String) {
    val focus = remember { FocusRequester() }
    var focused by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { focus.requestFocus() }
    Row(
        Modifier.fillMaxWidth().height(40.dp).clip(CircleShape).background(if (focused) C.fieldFillFocus else C.fieldFill)
            .border(if (focused) 1.2.dp else 1.dp, if (focused) Brush.linearGradient(listOf(C.cyan.copy(alpha = 0.9f), C.accent.copy(alpha = 0.42f))) else Brush.linearGradient(listOf(C.hairline, C.overlay.copy(alpha = 0.05f))), CircleShape)
            .padding(start = 7.dp, end = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            Modifier.size(26.dp).clip(CircleShape).background(Brush.verticalGradient(listOf(C.cyan.copy(alpha = if (focused) 0.34f else 0.22f), C.cyan.copy(alpha = 0.1f)))),
            contentAlignment = Alignment.Center,
        ) { Glyph(Icons.Filled.Search, 14.dp, C.cyan) }
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
            if (query.isEmpty()) Mix(placeholder, size = 14, weight = FontWeight.Medium, color = C.muted.copy(alpha = 0.78f), maxLines = 1)
            val latin = query.none { it in '\u0600'..'\u06FF' }
            BasicTextField(
                query, onChange, singleLine = true,
                textStyle = if (latin) interStyle(14, FontWeight.Medium, C.text) else vazirStyle(14, FontWeight.Medium, C.text),
                cursorBrush = SolidColor(C.cyan),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                modifier = Modifier.fillMaxWidth().focusRequester(focus).onFocusChanged { focused = it.isFocused },
            )
        }
        if (query.isNotEmpty()) {
            Box(
                Modifier.size(18.dp).clip(CircleShape).background(C.overlay.copy(alpha = 0.14f)).quietClick { onChange("") },
                contentAlignment = Alignment.Center,
            ) { Glyph(Icons.Filled.Close, 10.dp, C.text.copy(alpha = 0.92f)) }
        }
    }
}

@Composable
private fun ConfigActionBar(sortTitle: String, onAdd: () -> Unit, onQR: () -> Unit, onSort: () -> Unit, onPing: () -> Unit, onUpdate: () -> Unit) {
    val shape = RoundedCornerShape(14.dp)
    Row(
        Modifier.fillMaxWidth().height(40.dp).clip(shape).background(C.cardElevated).border(1.dp, C.line, shape),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(40.dp).background(C.cyan).quietClick(onClick = onAdd), contentAlignment = Alignment.Center) {
            Glyph(Icons.Filled.Add, 20.dp, Color.White)
        }
        BarDivider()
        BarIcon(Icons.Filled.QrCodeScanner, onQR)
        BarDivider()
        Row(
            Modifier.weight(1f).fillMaxHeight().quietClick(onClick = onSort).padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
        ) {
            Glyph(Icons.Filled.SwapVert, 13.dp, C.muted)
            Mix(sortTitle, size = 12, weight = FontWeight.SemiBold, maxLines = 1)
            Glyph(Icons.Filled.KeyboardArrowDown, 13.dp, C.muted)
        }
        BarDivider()
        BarIcon(Icons.Filled.Sensors, onPing)
        BarDivider()
        BarIcon(Icons.Filled.Sync, onUpdate)
    }
}

@Composable
private fun BarIcon(icon: ImageVector, onClick: () -> Unit) =
    Box(Modifier.size(40.dp).quietClick(onClick = onClick), contentAlignment = Alignment.Center) { Glyph(icon, 17.dp, C.cyan) }

@Composable
private fun BarDivider() = Box(Modifier.width(1.dp).height(18.dp).background(C.line))

@Composable
private fun RowIcon(icon: ImageVector, active: Boolean = false, onClick: () -> Unit) {
    val shape = RoundedCornerShape(8.dp)
    Box(
        Modifier.size(28.dp).clip(shape).background(C.overlay.copy(alpha = if (active) 0.08f else 0.04f))
            .border(1.dp, C.line.copy(alpha = C.line.alpha * 0.9f), shape).quietClick(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { Glyph(icon, 15.dp, if (active) C.cyan else C.muted) }
}

@Composable
private fun GroupCard(model: Model, group: JSONObject, expanded: Boolean, selectedId: String, onToggle: () -> Unit) {
    val profiles = group.optJSONArray("profiles").objects()
    val name = group.optString("name").ifEmpty { model.t("local") }
    val subtitle = if (group.optString("url").isBlank()) model.t("custom") else model.t("remoteGroup")
    val shape = RoundedCornerShape(16.dp)
    Column(Modifier.fillMaxWidth().clip(shape).background(if (LocalGlassy.current) C.text.copy(alpha = 0.06f) else C.card).border(1.dp, C.line, shape)) {
        Row(
            Modifier.fillMaxWidth().quietClick(onClick = onToggle).padding(horizontal = 14.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Glyph(Icons.Filled.ChevronRight, 16.dp, C.cyan, Modifier.rotate(if (expanded) 90f else 0f))
            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Mix(name, size = 15, weight = FontWeight.Bold, maxLines = 1, modifier = Modifier.weight(1f, fill = false))
                    if (group.optBoolean("pinned")) Glyph(Icons.Filled.PushPin, 11.dp, C.cyan)
                    BasicText(
                        "${profiles.size}",
                        style = interStyle(11, FontWeight.Bold, C.cyan),
                        modifier = Modifier.clip(CircleShape).background(C.cyan.copy(alpha = 0.14f)).padding(horizontal = 7.dp, vertical = 3.dp),
                    )
                    val families = group.optJSONArray("families")
                    for (i in 0 until (families?.length() ?: 0)) {
                        BasicText(
                            familyLabel(families!!.optString(i)),
                            style = interStyle(10, FontWeight.SemiBold, C.muted),
                            modifier = Modifier.border(1.dp, C.line, CircleShape).padding(horizontal = 6.dp, vertical = 2.dp),
                        )
                    }
                }
                Mix(subtitle, size = 12, color = C.muted, maxLines = 1)
            }
        }
        val gid = group.optString("id")
        val uri = LocalUriHandler.current
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(start = 12.dp, end = 12.dp, bottom = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            RowIcon(Icons.Filled.Sensors) { model.ping(groupId = gid) }
            RowIcon(Icons.Filled.Sync) { model.updateGroup(gid) }
            group.optString("web_page").takeIf { it.startsWith("http") }?.let { web -> RowIcon(Icons.Outlined.AccountCircle) { runCatching { uri.openUri(web) } } }
            group.optString("support_url").takeIf { it.startsWith("http") }?.let { sup -> RowIcon(Icons.Outlined.SupportAgent) { runCatching { uri.openUri(sup) } } }
            RowIcon(Icons.Outlined.Edit) { model.sheet = Sheet.Input("rename", group.optString("name"), group) }
            RowIcon(if (group.optBoolean("pinned")) Icons.Filled.PushPin else Icons.Outlined.PushPin, active = group.optBoolean("pinned")) { model.pinGroup(group) }
            RowIcon(Icons.Outlined.Link) { model.sheet = Sheet.Input("group_url", group.optString("url"), group) }
            RowIcon(Icons.Outlined.ContentCopy) { model.copyGroupLinks(gid) }
            RowIcon(Icons.Outlined.IosShare) { model.openGroupShare(gid) }
            RowIcon(Icons.Outlined.Delete) { model.clearGroup(group) }
        }
        if (expanded) {
            Box(Modifier.fillMaxWidth().height(1.dp).background(C.line))
            if (profiles.isEmpty()) {
                Mix(model.t("empty"), size = 13, color = C.muted, modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp))
            } else {
                for (profile in profiles) ProfileRow(model, profile, profile.optString("id") == selectedId)
            }
        }
    }
}

@Composable
private fun ProfileRow(model: Model, profile: JSONObject, selected: Boolean) {
    val ping = profile.optInt("ping", -1)
    val port = profile.optInt("port")
    val created = profile.optLong("created_at")
    Row(
        Modifier.fillMaxWidth().padding(4.dp).clip(RoundedCornerShape(10.dp))
            .background(if (selected) C.cyan.copy(alpha = 0.1f) else Color.Transparent)
            .padding(start = 8.dp, top = 7.dp, bottom = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.padding(end = 10.dp).width(3.dp).height(36.dp).clip(RoundedCornerShape(2.dp)).background(if (selected) C.cyan else Color.Transparent))
        Row(
            Modifier.weight(1f).quietClick { model.select(profile.optString("id")) },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Box(
                Modifier.size(34.dp).clip(RoundedCornerShape(10.dp))
                    .background(if (selected) C.cyan.copy(alpha = 0.18f) else C.overlay.copy(alpha = 0.06f)),
                contentAlignment = Alignment.Center,
            ) { BasicText(protocolBadge(profile.optString("protocol")), style = interStyle(10, FontWeight.ExtraBold, if (selected) C.cyan else C.muted)) }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Mix(profile.optString("remark"), size = 12, weight = FontWeight.Medium, maxLines = 1)
                Mix("${profile.optString("address")}:${maxOf(port, 0)}", size = 11, color = C.muted, maxLines = 1)
                if (created > 0) Mix("${model.t("createdAt")} · ${shortDateTime(created)}", size = 10, color = C.muted.copy(alpha = 0.8f), maxLines = 1)
            }
            Mix(PingMark.label(ping, model.t("pingTimeout")), size = 11, weight = FontWeight.Bold, color = PingMark.color(ping), maxLines = 1)
        }
        Row(Modifier.padding(start = 8.dp, end = 10.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            RowIcon(Icons.Filled.Sensors) { model.ping(id = profile.optString("id")) }
            RowIcon(Icons.Filled.MoreHoriz) { model.sheet = Sheet.ProfileMenu(profile) }
        }
    }
}
