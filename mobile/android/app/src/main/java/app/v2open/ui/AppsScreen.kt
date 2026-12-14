package app.v2open.ui

import android.content.Context
import android.content.pm.ApplicationInfo
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.Circle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.graphics.drawable.toBitmap
import app.v2open.core.Model
import app.v2open.core.Sheet
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray

/** An installed app the VPN can include or leave out. */
data class PhoneApp(val label: String, val pkg: String, val system: Boolean, val browser: Boolean = false)

/**
 * Installed apps, sorted by name. The list is kept for a minute (apps installed meanwhile show up
 * on the next visit); icons are drawn only for rows on screen, through a small LRU cache. Building
 * every icon up front held 300+ bitmaps (10–20 MB) for the life of the process.
 */
object PhoneApps {
    @Volatile private var cache: Pair<Long, List<PhoneApp>>? = null
    private const val LIST_TTL_MS = 60_000L
    private val icons = android.util.LruCache<String, ImageBitmap>(96)

    suspend fun load(context: Context): List<PhoneApp> {
        cache?.let { (at, list) -> if (System.currentTimeMillis() - at < LIST_TTL_MS) return list }
        return withContext(Dispatchers.IO) {
            val pm = context.packageManager
            val browsers = Browsers.packages(context)
            pm.getInstalledApplications(0)
                .filter { it.packageName != context.packageName }
                .map { info ->
                    PhoneApp(
                        label = pm.getApplicationLabel(info).toString(),
                        pkg = info.packageName,
                        system = info.flags and (ApplicationInfo.FLAG_SYSTEM or ApplicationInfo.FLAG_UPDATED_SYSTEM_APP) == ApplicationInfo.FLAG_SYSTEM,
                        browser = info.packageName in browsers,
                    )
                }
                .sortedBy { it.label.lowercase() }
                .also { cache = System.currentTimeMillis() to it }
        }
    }

    /** The app's icon at 40 dp, from the cache or loaded on the IO dispatcher; null when it has none. */
    suspend fun icon(context: Context, pkg: String): ImageBitmap? {
        icons.get(pkg)?.let { return it }
        return withContext(Dispatchers.IO) {
            val size = (40 * context.resources.displayMetrics.density).toInt()
            runCatching { context.packageManager.getApplicationIcon(pkg).toBitmap(size, size).asImageBitmap() }.getOrNull()
                ?.also { icons.put(pkg, it) }
        }
    }
}

private fun Model.perAppPackages(): List<String> {
    val list = settings.optJSONArray("per_app_packages") ?: return emptyList()
    return (0 until list.length()).mapNotNull { list.optString(it).takeIf(String::isNotBlank) }
}

private fun Model.savePerAppPackages(packages: List<String>) = set("per_app_packages", JSONArray(packages.distinct()))

fun appsModeLabel(model: Model): String = when (model.settings.optString("per_app_mode", "off")) {
    "include" -> model.t("appsOnly")
    "exclude" -> model.t("appsExcept")
    else -> model.t("appsAll")
}

/**
 * Port of `AppsTunnelView`. On Android the list holds package names (`per_app_packages`) and the VPN
 * itself includes or leaves out those apps; the Mac's process-name list is kept apart.
 */
@Composable
fun AppsScreen(model: Model) {
    val context = LocalContext.current
    var catalog by remember { mutableStateOf<List<PhoneApp>?>(null) }
    LaunchedEffect(Unit) { catalog = PhoneApps.load(context) }
    val mode = model.settings.optString("per_app_mode", "off")
    // Kept here and saved on every change (the Mac's @State list): reading the settings back on each
    // tap would act on the list from before the last save, so a quick second tap undid the first.
    val picks = remember { mutableStateListOf<String>().apply { addAll(model.perAppPackages()) } }
    val saved = model.settings.optJSONArray("per_app_packages")?.toString()
    LaunchedEffect(saved) {
        val stored = model.perAppPackages()
        if (stored != picks.toList()) { picks.clear(); picks.addAll(stored) }
    }
    val selected = picks.toList()
    val expanded = remember { mutableStateListOf<String>() }

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("apps"))
        Column(
            // imePadding before verticalScroll: the viewport ends at the keyboard, so a focused site
            // field (SitesBlock) can be scrolled above it.
            Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState())
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Mix(model.t("appsHintMobile"), size = 13, color = C.muted, modifier = Modifier.padding(start = 4.dp))
            SettingsCard {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    SettingsSelectRow(
                        model.t("mode"), Icons.Filled.Layers, mode,
                        listOf("off" to model.t("appsAll"), "include" to model.t("appsOnly"), "exclude" to model.t("appsExcept")),
                        inset = false,
                    ) { model.set("per_app_mode", it) }
                    Mix(
                        model.t(when (mode) { "include" -> "appsOnlyHint"; "exclude" -> "appsExceptHint"; else -> "appsAllHint" }),
                        size = 12, color = C.muted,
                    )
                    // What the mode does on Android (the Mac shows its own `appsTunnelNote` here).
                    if (mode != "off") Mix(model.t("appsTunnelNoteMobile"), size = 12, color = C.muted.copy(alpha = 0.85f))
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("appsSelected"))
                Box(Modifier.alpha(if (mode == "off") 0.55f else 1f)) {
                    SettingsCard {
                        val list = catalog
                        when {
                            list == null && selected.isEmpty() -> Row(
                                Modifier.fillMaxWidth().padding(14.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                CircularProgressIndicator(Modifier.size(16.dp), color = C.cyan, strokeWidth = 2.dp)
                                Mix(model.t("appsLoading"), size = 13, color = C.muted)
                            }
                            selected.isEmpty() -> Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                                Mix(model.t("appsNone"), size = 13, color = C.muted)
                                ChooseButton(model, list, picks)
                            }
                            else -> Column {
                                selected.forEachIndexed { index, pkg ->
                                    if (index > 0) SettingsDivider(54.dp)
                                    val app = list?.firstOrNull { it.pkg == pkg }
                                    val browser = app?.browser ?: false // the catalog (loaded off the main thread) knows
                                    SelectedRow(
                                        model, app, pkg,
                                        sites = if (browser) siteRulesFrom(model.settings, pkg).size else null,
                                        open = pkg in expanded,
                                        onSites = { if (pkg in expanded) expanded.remove(pkg) else expanded.add(pkg) },
                                    ) {
                                        picks.remove(pkg)
                                        model.savePerAppPackages(picks.toList())
                                    }
                                    if (browser && pkg in expanded) SitesBlock(model, pkg, mode)
                                }
                                SettingsDivider()
                                Box(Modifier.padding(horizontal = 14.dp, vertical = 12.dp)) { ChooseButton(model, list, picks) }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ChooseButton(model: Model, catalog: List<PhoneApp>?, picks: MutableList<String>) {
    Box(Modifier.alpha(if (catalog == null) 0.55f else 1f)) {
        SheetActionButton(model.t("appsChoose"), primary = true, icon = Icons.Filled.LibraryAdd) {
            if (catalog != null) model.sheet = Sheet.Custom("apps_pick") { AppPickerSheet(model, catalog, picks) }
        }
    }
}

@Composable
private fun AppIcon(pkg: String?, size: Dp) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val icon by produceState<ImageBitmap?>(null, pkg) { value = pkg?.let { PhoneApps.icon(context, it) } }
    if (icon != null) {
        Image(icon!!, null, Modifier.size(size).clip(RoundedCornerShape(size / 4)))
    } else {
        Box(Modifier.size(size).clip(RoundedCornerShape(size / 4)).background(C.line), contentAlignment = Alignment.Center) {
            Glyph(Icons.Filled.Android, size / 2, C.muted)
        }
    }
}

@Composable
private fun SelectedRow(model: Model, app: PhoneApp?, pkg: String, sites: Int?, open: Boolean, onSites: () -> Unit, onRemove: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        AppIcon(app?.pkg ?: pkg, 32.dp)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Mix(app?.label ?: pkg, size = 14, weight = FontWeight.SemiBold, maxLines = 1)
            if (app != null) Mix(pkg, size = 11, color = C.muted, maxLines = 1)
        }
        if (sites != null) SitesChip(model, sites, open, onSites)
        // 40dp touch area around the Mac's 26pt circle. `copy(alpha =)` replaces the alpha, so the
        // Mac's `C.line.opacity(0.55)` is line.alpha * 0.55 (a solid 55% grey hid the X before).
        Box(
            Modifier.size(40.dp).clip(CircleShape).quietClick(onClick = onRemove),
            contentAlignment = Alignment.Center,
        ) {
            Box(
                Modifier.size(26.dp).clip(CircleShape).background(C.line.copy(alpha = C.line.alpha * 0.55f)),
                contentAlignment = Alignment.Center,
            ) { Glyph(Icons.Rounded.Close, 16.dp, C.muted, description = model.t("delete")) }
        }
    }
}

/**
 * The picker's rows: apps picked when the sheet opened first (by name), then the rest; system apps
 * only with [showSystem] or when they were picked. Taps while the sheet is open do not reorder or
 * hide rows, so the next tap lands on the app under the finger.
 */
internal fun pickerApps(catalog: List<PhoneApp>, openPicks: Set<String>, query: String, showSystem: Boolean): List<PhoneApp> {
    val base = catalog.filter { showSystem || !it.system || it.pkg in openPicks }
    val q = query.trim()
    return if (q.isEmpty()) base.sortedBy { it.pkg !in openPicks }
    else base.filter { it.label.contains(q, ignoreCase = true) || it.pkg.contains(q, ignoreCase = true) }
}

/** Port of `AppPickerSheet`: search, picked apps first, tap to toggle. System apps are behind a switch. */
@Composable
private fun ColumnScope.AppPickerSheet(model: Model, catalog: List<PhoneApp>, picks: MutableList<String>) {
    var query by remember { mutableStateOf("") }
    var showSystem by remember { mutableStateOf(false) }
    val picked = picks.toSet()
    // Order fixed when the sheet opens: rows must not move under the finger while picking.
    val openPicks = remember { picks.toSet() }
    val filtered = remember(query, showSystem, catalog) { pickerApps(catalog, openPicks, query, showSystem) }
    Row(Modifier.fillMaxWidth().padding(bottom = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Mix(model.t("appsChoose"), size = 20, weight = FontWeight.Bold, maxLines = 1, modifier = Modifier.weight(1f))
        SheetActionButton(model.t("save"), Modifier.width(118.dp), primary = true, icon = Icons.Filled.Check) { model.sheet = null }
    }
    V2Field("", query, { query = it }, icon = Icons.Filled.Search, placeholder = model.t("search"))
    Row(Modifier.fillMaxWidth().padding(top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Mix(model.t("appsInstalled"), size = 12, color = C.muted, modifier = Modifier.weight(1f))
        Mix(model.t("appsSystem"), size = 12, color = C.muted)
        Spacer(Modifier.width(8.dp))
        SoftSwitch(showSystem) { showSystem = it }
    }
    if (filtered.isEmpty()) {
        Mix(model.t("appsNone"), size = 13, color = C.muted, modifier = Modifier.padding(vertical = 24.dp).align(Alignment.CenterHorizontally))
    } else {
        LazyColumn(Modifier.fillMaxWidth().heightIn(max = 460.dp).padding(top = 6.dp)) {
            items(filtered, key = { it.pkg }) { app ->
                val on = app.pkg in picked
                Row(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp))
                        .background(if (on) C.cyan.copy(alpha = 0.08f) else androidx.compose.ui.graphics.Color.Transparent)
                        .quietClick {
                            if (on) picks.remove(app.pkg) else picks.add(app.pkg)
                            model.savePerAppPackages(picks.toList())
                        }
                        .padding(horizontal = 6.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    AppIcon(app.pkg, 30.dp)
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Mix(app.label, size = 14, weight = if (on) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1)
                        Mix(app.pkg, size = 11, color = C.muted, maxLines = 1)
                    }
                    Glyph(if (on) Icons.Filled.CheckCircle else Icons.Outlined.Circle, 20.dp, if (on) C.cyan else C.muted.copy(alpha = 0.7f))
                }
            }
        }
    }
}
