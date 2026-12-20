package app.v2open.ui

import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.draw.alpha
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
import app.v2open.core.SubscriptionUsage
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
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect

@Composable
fun ConfigsScreen(model: Model) {
    val profile = model.selectedProfile
    val dock = profile != null && !model.settings.optBoolean("fab_home_only")
    Box(Modifier.fillMaxSize()) {
        ConfigsList(model, if (dock) PageLayout.dockClearance else 0.dp)
        if (dock && profile != null) {
            Box(Modifier.align(Alignment.BottomCenter).padding(start = 14.dp, end = 14.dp, bottom = PageLayout.tabBarClearance)) {
                ConfigsDock(model, profile)
            }
        }
    }
}

/** Reads the runtime here, so its once-a-second change redraws only the dock, not the list. */
@Composable
private fun ConfigsDock(model: Model, profile: JSONObject) {
    SelectedConfigCard(model, profile, showPower = true)
}

@Composable
private fun ConfigsList(model: Model, extraBottom: androidx.compose.ui.unit.Dp) {
    val context = LocalContext.current
    val collapsed = remember { mutableStateListOf<String>() }
    var searching by rememberSaveable { mutableStateOf(false) }
    var query by rememberSaveable { mutableStateOf("") }
    val selectedId = model.settings.optString("selected_id")
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) model.sheet = Sheet.Scan else model.showToast(model.t("cameraDenied"), ToastTone.Warning)
    }
    // Recomputed only when the groups, the search or the sort change, not on every runtime poll.
    val allGroups = model.state.optJSONArray("groups")
    val sortBy = model.sortBy
    val groups = remember(allGroups, query, sortBy) { filteredGroups(model, query) }
    // Back closes search before it leaves the page, like Esc on the Mac: first the text, then the field.
    BackHandler(enabled = searching) { if (query.isNotEmpty()) query = "" else searching = false }
    // Spacing is added per block (not spacedBy), so a group's rows join into one card.
    val gap = Modifier.padding(top = PageLayout.sectionGap)
    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = PageLayout.horizontal, end = PageLayout.horizontal, bottom = PageLayout.bottom + PageLayout.tabBarClearance + extraBottom),
    ) {
        item {
            PageHeader(model.t("configs")) {
                val active = searching || query.isNotEmpty()
                // Closing the field keeps the filter (a dot says it is on), as on the Mac.
                Box {
                    Box(
                        Modifier.size(36.dp).clip(CircleShape)
                            .background(if (active) C.cyan.copy(alpha = 0.16f) else C.cardElevated)
                            .border(1.dp, if (active) C.cyan.copy(alpha = 0.4f) else C.line, CircleShape)
                            .quietClick { searching = !searching },
                        contentAlignment = Alignment.Center,
                    ) { Glyph(if (searching) Icons.Filled.Close else Icons.Filled.Search, 18.dp, if (active) C.cyan else C.text, description = model.t("search")) }
                    if (query.isNotEmpty() && !searching) {
                        Box(Modifier.align(Alignment.TopEnd).size(9.dp).clip(CircleShape).background(C.bgGradientTop).padding(1.5.dp).clip(CircleShape).background(C.cyan))
                    }
                }
            }
        }
        if (searching) {
            item { Box(gap) { ConfigSearchField(query, { query = it }, model.t("search")) } }
        }
        item {
            Box(gap) { ConfigActionBar(
                sortTitle = "${model.t("sort")} · ${sortLabel(model)}",
                onAdd = { model.sheet = Sheet.Add },
                onQR = {
                    if (ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) model.sheet = Sheet.Scan
                    else camera.launch(Manifest.permission.CAMERA)
                },
                onSort = { model.cycleSort() },
                onPing = { model.ping() },
                onUpdate = { model.updateGroup() },
            ) }
        }
        if (groups.isEmpty()) {
            item {
                Column(Modifier.fillMaxWidth().padding(top = PageLayout.sectionGap).padding(vertical = 36.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Glyph(Icons.Outlined.Inbox, 30.dp, C.muted.copy(alpha = 0.7f))
                    Mix(model.t("empty"), size = 13, color = C.muted)
                }
            }
        }
        // One lazy item per config (a group used to be a single item holding all its rows, so
        // opening the tab composed every config of every group at once).
        for (group in groups) {
            val gid = group.optString("id")
            val expanded = gid !in collapsed || query.isNotBlank()
            val profiles = group.optJSONArray("profiles").objects()
            val open = expanded && profiles.isNotEmpty()
            item(key = "g:$gid", contentType = "group") {
                Box(gap) {
                    GroupCard(model, group, profiles.size, expanded, if (open) CardPart.Top else CardPart.Whole) {
                        if (gid in collapsed) collapsed.remove(gid) else collapsed.add(gid)
                    }
                }
            }
            if (open) {
                val keys = rowKeys(gid, profiles)
                itemsIndexed(profiles, key = { index, _ -> keys[index] }, contentType = { _, _ -> "profile" }) { index, profile ->
                    Column(Modifier.cardPart(if (index == profiles.lastIndex) CardPart.Bottom else CardPart.Middle)) {
                        if (index > 0) Box(Modifier.fillMaxWidth().padding(start = 58.dp, end = 12.dp).height(1.dp).background(C.line.copy(alpha = C.line.alpha * 0.85f)))
                        ProfileRow(model, profile, profile.optString("id") == selectedId)
                    }
                }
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
        // Shallow copy: a toString/parse round trip of every group was the slowest part of opening this page.
        JSONObject().also { copy -> group.keys().forEach { k -> copy.put(k, group.opt(k)) } }.put("profiles", JSONArray(profiles))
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
    val keyboard = LocalSoftwareKeyboardController.current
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
                keyboardActions = KeyboardActions(onSearch = { keyboard?.hide() }),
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
internal fun RowIcon(icon: ImageVector, active: Boolean = false, description: String? = null, busy: Boolean = false, onClick: () -> Unit) {
    val shape = RoundedCornerShape(8.dp)
    Box(
        Modifier.size(28.dp).clip(shape).background(C.overlay.copy(alpha = if (active) 0.08f else 0.04f))
            .border(1.dp, C.line.copy(alpha = C.line.alpha * 0.9f), shape).alpha(if (busy) 0.45f else 1f)
            .quietClick(enabled = !busy, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { Glyph(icon, 15.dp, if (active) C.cyan else C.muted, description = description) }
}

/** The Mac's `groupSubtitle`: kind, then days left or expired, then the last update. */
private fun groupSubtitle(model: Model, group: JSONObject): String {
    if (group.optString("url").isBlank()) return model.t("custom")
    val parts = mutableListOf(model.t("remoteGroup"))
    val expire = group.optLong("expire")
    // The usage card already shows the days left.
    if (expire > 0 && SubscriptionUsage.from(group) == null) {
        val left = expire - System.currentTimeMillis() / 1000
        parts += if (left <= 0) model.t("expired") else "${left / 86_400} ${model.t("daysLeft")}"
    }
    val updated = group.optLong("updated_at")
    if (updated > 0) parts += shortDateTime(updated)
    return parts.joinToString(" · ")
}

@Composable
private fun GroupCard(model: Model, group: JSONObject, count: Int, expanded: Boolean, part: CardPart, onToggle: () -> Unit) {
    val name = group.optString("name").ifEmpty { model.t("local") }
    val subtitle = groupSubtitle(model, group)
    Column(Modifier.cardPart(part)) {
        Row(
            Modifier.fillMaxWidth().quietClick(onClick = onToggle).padding(horizontal = 14.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            val rtl = androidx.compose.ui.platform.LocalLayoutDirection.current == androidx.compose.ui.unit.LayoutDirection.Rtl
            Glyph(Icons.AutoMirrored.Filled.KeyboardArrowRight, 16.dp, C.cyan, Modifier.rotate(if (expanded) (if (rtl) -90f else 90f) else 0f))
            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Mix(name, size = 15, weight = FontWeight.Bold, maxLines = 1, modifier = Modifier.weight(1f, fill = false))
                    if (group.optBoolean("pinned")) Glyph(Icons.Filled.PushPin, 11.dp, C.cyan)
                    BasicText(
                        "$count",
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
        SubscriptionUsage.from(group)?.let { usage ->
            SubscriptionUsageCard(model, usage, Modifier.padding(start = 12.dp, end = 12.dp, bottom = 10.dp))
        }
        val gid = group.optString("id")
        val uri = LocalUriHandler.current
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(start = 12.dp, end = 12.dp, bottom = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            val ids = remember(group) { group.optJSONArray("profiles").objects().map { it.optString("id") } }
            RowIcon(Icons.Filled.Sensors, description = model.t("pingAll"), busy = ids.isNotEmpty() && ids.all { it in model.pingingIds }) { model.ping(groupId = gid) }
            RowIcon(Icons.Filled.Sync, description = model.t("update")) { model.updateGroup(gid) }
            group.optString("web_page").takeIf { it.startsWith("http") }?.let { web -> RowIcon(Icons.Outlined.AccountCircle, description = model.t("openWebPage")) { runCatching { uri.openUri(web) } } }
            group.optString("support_url").takeIf { it.startsWith("http") }?.let { sup -> RowIcon(Icons.Outlined.SupportAgent, description = model.t("openSupport")) { runCatching { uri.openUri(sup) } } }
            RowIcon(Icons.Outlined.Edit, description = model.t("renameGroup")) { model.sheet = Sheet.Input("rename", group.optString("name"), group) }
            RowIcon(if (group.optBoolean("pinned")) Icons.Filled.PushPin else Icons.Outlined.PushPin, active = group.optBoolean("pinned"), description = model.t(if (group.optBoolean("pinned")) "unpinGroup" else "pinGroup")) { model.pinGroup(group) }
            RowIcon(Icons.Outlined.Link, description = model.t("setGroupUrl")) { model.sheet = Sheet.Input("group_url", group.optString("url"), group) }
            RowIcon(Icons.Outlined.ContentCopy, description = model.t("copyAllLinks")) { model.copyGroupLinks(gid) }
            RowIcon(Icons.Outlined.IosShare, description = model.t("shareGroup")) { model.openGroupShare(gid) }
            RowIcon(Icons.Outlined.Delete, description = model.t("delete")) { model.clearGroup(group) }
        }
        if (expanded) {
            Box(Modifier.fillMaxWidth().height(1.dp).background(C.line))
            // The rows follow as their own lazy items (see ConfigsList).
            if (count == 0) Mix(model.t("empty"), size = 13, color = C.muted, modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp))
        }
    }
}

/** Which slice of a group card a lazy item draws: the card is split so each config is its own item. */
internal enum class CardPart { Whole, Top, Middle, Bottom }

/**
 * Background and 1dp outline of one slice of the rounded group card. Each slice draws the whole
 * rounded rectangle stretched past its open edges and clipped to itself, so the slices meet
 * without seams or lines between them.
 */
@Composable
private fun Modifier.cardPart(part: CardPart): Modifier {
    val fill = if (LocalGlassy.current) C.text.copy(alpha = 0.06f) else C.card
    val line = C.line
    return this.fillMaxWidth().drawWithCache {
        val radius = 16.dp.toPx()
        val stroke = 1.dp.toPx()
        val extend = radius * 2
        val top = if (part == CardPart.Whole || part == CardPart.Top) 0f else -extend
        val bottom = if (part == CardPart.Whole || part == CardPart.Bottom) size.height else size.height + extend
        val corner = androidx.compose.ui.geometry.CornerRadius(radius)
        onDrawBehind {
            clipRect {
                drawRoundRect(fill, topLeft = Offset(0f, top), size = Size(size.width, bottom - top), cornerRadius = corner)
                drawRoundRect(
                    line, topLeft = Offset(stroke / 2, top + stroke / 2), size = Size(size.width - stroke, bottom - top - stroke),
                    cornerRadius = androidx.compose.ui.geometry.CornerRadius(radius - stroke / 2), style = Stroke(stroke),
                )
            }
        }
    }
}

/** Lazy keys for a group's rows; a config id seen twice (old imports) gets its index so keys stay unique. */
internal fun rowKeys(groupId: String, profiles: List<JSONObject>): List<String> {
    val seen = HashSet<String>()
    return profiles.mapIndexed { index, p ->
        val id = p.optString("id")
        if (id.isNotEmpty() && seen.add(id)) "p:$groupId:$id" else "p:$groupId:#$index"
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ProfileRow(model: Model, profile: JSONObject, selected: Boolean) {
    val ping = profile.optInt("ping", -1)
    val port = profile.optInt("port")
    val created = profile.optLong("created_at")
    val pid = profile.optString("id")
    val busy = pid in model.pingingIds
    val down = profile.optLong("download_bps")
    val up = profile.optLong("upload_bps")
    val rowShape = RoundedCornerShape(10.dp)
    Row(
        Modifier.fillMaxWidth().padding(4.dp).clip(rowShape)
            .background(if (selected) C.cyan.copy(alpha = 0.1f) else Color.Transparent)
            .border(1.dp, if (selected) C.cyan.copy(alpha = 0.28f) else Color.Transparent, rowShape)
            .padding(start = 8.dp, top = 7.dp, bottom = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.padding(end = 10.dp).width(3.dp).height(36.dp).clip(RoundedCornerShape(2.dp)).background(if (selected) C.cyan else Color.Transparent))
        Row(
            // Long press opens the config menu (the Mac's right-click menu).
            Modifier.weight(1f).combinedClickable(
                interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() },
                indication = null,
                onLongClick = { model.sheet = Sheet.ProfileMenu(profile) },
                onClick = { model.select(pid) },
            ),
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
                // Share of pings / connects that worked lately (core `profile.reliability`), as on the Mac.
                if (!profile.isNull("reliability") && profile.has("reliability")) Mix("${model.t("reliability")} ${profile.optInt("reliability")}%", size = 10, color = C.muted.copy(alpha = 0.85f), maxLines = 1)
                // Download / upload from a throughput ping, the numbers the Download / Upload sorts use.
                if (down > 0 || up > 0) Mix("\u2066↓ ${formatBps(down)}  ↑ ${formatBps(up)}\u2069", size = 10, color = C.muted.copy(alpha = 0.85f), maxLines = 1)
            }
            if (busy) CircularProgressIndicator(Modifier.size(14.dp), color = C.cyan, strokeWidth = 1.5.dp)
            else Mix(PingMark.label(ping, model.t("pingTimeout")), size = 11, weight = FontWeight.Bold, color = PingMark.color(ping), maxLines = 1)
        }
        Row(Modifier.padding(start = 8.dp, end = 10.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            RowIcon(Icons.Filled.Sensors, description = model.t("pingLabel"), busy = busy) { model.ping(id = pid) }
            RowIcon(Icons.Filled.MoreHoriz, description = model.t("moreActions")) { model.sheet = Sheet.ProfileMenu(profile) }
        }
    }
}
