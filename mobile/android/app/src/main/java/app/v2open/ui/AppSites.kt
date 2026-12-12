package app.v2open.ui

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusEvent
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import app.v2open.core.Model
import org.json.JSONArray
import org.json.JSONObject
import kotlinx.coroutines.delay

/**
 * Port of the Mac's browser "site rules" (`TunnelAppList` + `AppsTunnelView.domainBlock`): a browser
 * in the App tunnel list gets a Sites button; each site goes through the VPN or direct, overriding
 * the app-wide include / exclude. Saved in `per_app_domains` keyed by package name; the core turns
 * them into sing-box `package_name` rules (`mobile_config`).
 */
data class SiteRule(val value: String, val match: String = "suffix", val action: String = "proxy") {
    val key: String get() = "$match:$value"
    fun json(): JSONObject = JSONObject().put("value", value).put("match", match).put("action", action)
}

object Browsers {
    /** Known browser packages, for apps whose launcher does not answer web links (or are not installed). */
    private val known = setOf(
        "com.android.chrome", "com.chrome.beta", "com.chrome.dev", "com.chrome.canary", "org.chromium.chrome",
        "org.mozilla.firefox", "org.mozilla.firefox_beta", "org.mozilla.fenix", "org.mozilla.focus", "org.mozilla.fennec_fdroid",
        "com.microsoft.emmx", "com.microsoft.emmx.beta", "com.brave.browser", "com.brave.browser_beta",
        "com.opera.browser", "com.opera.mini.native", "com.opera.gx", "com.vivaldi.browser", "com.sec.android.app.sbrowser",
        "com.duckduckgo.mobile.android", "com.kiwibrowser.browser", "com.yandex.browser", "org.torproject.torbrowser",
        "com.mi.globalbrowser", "com.UCMobile.intl", "com.ecosia.android", "mark.via.gp", "app.vanadium.browser",
        "org.bromite.bromite", "com.huawei.browser", "com.heytap.browser", "com.android.browser",
    )

    @Volatile private var cache: Set<String>? = null

    /** Apps that open web links (Android's own definition of a browser) plus the known list. */
    fun packages(context: Context): Set<String> = cache ?: run {
        val query = Intent(Intent.ACTION_VIEW, Uri.parse("https://example.com")).addCategory(Intent.CATEGORY_BROWSABLE)
        val flags = PackageManager.MATCH_ALL
        val handlers = runCatching {
            context.packageManager.queryIntentActivities(query, flags).map { it.activityInfo.packageName }
        }.getOrDefault(emptyList())
        (known + handlers).also { cache = it }
    }

    /** sing-box asks the VPN which app owns a connection; Android answers from 10 (API 29) on. */
    val supported: Boolean get() = Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q
}

/** Same as the core's `normalize_domain` and the Mac's `normalizeDomain`: only the host of what was typed or pasted. */
fun normalizeDomain(raw: String): String {
    var text = raw.trim().lowercase()
    text.indexOf("://").takeIf { it >= 0 }?.let { text = text.substring(it + 3) }
    text.indexOfFirst { it in "/?#" }.takeIf { it >= 0 }?.let { text = text.substring(0, it) }
    text.lastIndexOf('@').takeIf { it >= 0 }?.let { text = text.substring(it + 1) }
    val colon = text.lastIndexOf(':')
    if (colon >= 0) {
        val port = text.substring(colon + 1)
        if (port.all(Char::isDigit) && !text.substring(0, colon).contains(':')) text = text.substring(0, colon)
    }
    while (text.startsWith("*.")) text = text.substring(2)
    text = text.trimStart('.').trimEnd('.')
    return text
}

fun siteRulesFrom(settings: JSONObject, pkg: String): List<SiteRule> {
    val list = settings.optJSONObject("per_app_domains")?.optJSONArray(pkg) ?: return emptyList()
    return (0 until list.length()).mapNotNull { i ->
        val o = list.optJSONObject(i) ?: return@mapNotNull null
        val value = normalizeDomain(o.optString("value"))
        if (value.isEmpty()) return@mapNotNull null
        val match = o.optString("match", "suffix").takeIf { it in setOf("suffix", "domain", "keyword") } ?: "suffix"
        SiteRule(value, match, if (o.optString("action") == "direct") "direct" else "proxy")
    }
}

/** The whole `per_app_domains` value with one app's rules replaced (removed when empty), like `settingDomains`. */
fun withSiteRules(settings: JSONObject, pkg: String, rules: List<SiteRule>): JSONObject {
    val map = JSONObject(settings.optJSONObject("per_app_domains")?.toString() ?: "{}")
    map.remove(pkg)
    val unique = rules.filter { it.value.isNotEmpty() }.distinctBy { it.key }
    if (unique.isNotEmpty()) map.put(pkg, JSONArray(unique.map { it.json() }))
    return map
}

/** A new site takes the opposite of what the app-wide mode does to the browser. */
fun defaultSiteAction(mode: String) = if (mode == "include") "direct" else "proxy"

/** The "Sites · N" capsule on a browser row. */
@Composable
fun SitesChip(model: Model, count: Int, open: Boolean, onToggle: () -> Unit) {
    val tint = if (count > 0) C.cyan else C.text
    Row(
        Modifier.height(28.dp).clip(CircleShape)
            .background(if (count > 0) C.cyan.copy(alpha = 0.12f) else C.line.copy(alpha = C.line.alpha * 0.55f))
            .quietClick(onClick = onToggle).padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Glyph(Icons.Filled.Language, 12.dp, tint, description = model.t("appsDomains"))
        Mix(if (count > 0) "${model.t("appsDomainsShort")} · $count" else model.t("appsDomainsShort"), size = 12, weight = FontWeight.SemiBold, color = tint, maxLines = 1)
        Glyph(if (open) Icons.Filled.KeyboardArrowUp else Icons.Filled.KeyboardArrowDown, 12.dp, tint)
    }
}

/** The opened site list under a browser: hint, one card per site, then the add field. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun SitesBlock(model: Model, pkg: String, mode: String) {
    // Local copy saved on every change (quick taps must not act on the list from before the last save).
    var rules by remember(pkg) { mutableStateOf(siteRulesFrom(model.settings, pkg)) }
    val stored = model.settings.optJSONObject("per_app_domains")?.optJSONArray(pkg)?.toString()
    LaunchedEffect(stored) { siteRulesFrom(model.settings, pkg).let { if (it != rules) rules = it } }
    fun save(next: List<SiteRule>) {
        rules = next
        model.set("per_app_domains", withSiteRules(model.settings, pkg, next))
    }
    var draft by remember(pkg) { mutableStateOf("") }
    var draftAction by remember(pkg, mode) { mutableStateOf(defaultSiteAction(mode)) }
    fun add() {
        val value = normalizeDomain(draft)
        if (value.isEmpty()) return
        save(rules.filterNot { it.value == value && it.match == "suffix" } + SiteRule(value, action = draftAction))
        draft = ""
    }

    Column(Modifier.fillMaxWidth().padding(start = 14.dp, end = 14.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Mix(model.t("appsDomainsHint"), size = 12, color = C.muted)
        if (!Browsers.supported) Mix(model.t("appsDomainsNeedsAndroid10"), size = 12, color = C.warning)
        if (rules.isEmpty()) Mix(model.t("appsDomainsEmpty"), size = 12, color = C.muted)
        for (rule in rules) key(rule.key) {
            Column(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(C.fieldFill).padding(10.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Glyph(Icons.Filled.Language, 13.dp, C.muted)
                    // Domains read left to right in Persian and Arabic too.
                    Box(Modifier.weight(1f)) {
                        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                            Mix(rule.value, size = 14, weight = FontWeight.SemiBold, maxLines = 1, modifier = Modifier.fillMaxWidth())
                        }
                    }
                    Box(Modifier.size(36.dp).clip(CircleShape).quietClick { save(rules - rule) }, contentAlignment = Alignment.Center) {
                        Box(Modifier.size(26.dp).clip(CircleShape).background(C.line.copy(alpha = C.line.alpha * 0.55f)), contentAlignment = Alignment.Center) {
                            Glyph(Icons.Outlined.Delete, 14.dp, C.muted, description = model.t("delete"))
                        }
                    }
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    ActionSwitch(model, rule.action) { picked -> save(rules.map { if (it == rule) it.copy(action = picked) else it }) }
                    Spacer(Modifier.weight(1f))
                    MatchMenu(model, rule.match) { picked -> save(rules.map { if (it == rule) it.copy(match = picked) else it }) }
                }
            }
        }
        // Typing a site: scroll the field, the VPN/Direct switch and Add above the keyboard (the page's
        // viewport ends at the keyboard; retry while the keyboard is still opening).
        val addBox = remember { BringIntoViewRequester() }
        var typing by remember { mutableStateOf(false) }
        LaunchedEffect(typing) {
            if (typing) repeat(3) { delay(200); addBox.bringIntoView() }
        }
        Column(
            Modifier.fillMaxWidth().bringIntoViewRequester(addBox).onFocusEvent { typing = it.hasFocus }
                .clip(RoundedCornerShape(12.dp)).background(C.line.copy(alpha = C.line.alpha * 0.25f)).padding(10.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            V2Field("", draft, { draft = it }, icon = Icons.Filled.Language, placeholder = model.t("appsDomainPlaceholder"))
            Row(verticalAlignment = Alignment.CenterVertically) {
                ActionSwitch(model, draftAction) { draftAction = it }
                Spacer(Modifier.weight(1f))
                val ready = normalizeDomain(draft).isNotEmpty()
                Box(Modifier.alpha(if (ready) 1f else 0.5f)) {
                    SheetActionButton(model.t("appsDomainAdd"), Modifier.widthIn(min = 96.dp), primary = true, icon = Icons.Filled.Add) { add() }
                }
            }
        }
    }
}

/** VPN | Direct, both always visible so it is clear which one is on. */
@Composable
private fun ActionSwitch(model: Model, value: String, onPick: (String) -> Unit) {
    Row(
        Modifier.clip(CircleShape).background(C.line.copy(alpha = C.line.alpha * 0.55f)).padding(2.dp),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        SwitchOption(value == "proxy", model.t("appsDomainVPN"), Icons.Filled.Shield, C.cyan) { onPick("proxy") }
        SwitchOption(value == "direct", model.t("appsDomainDirect"), Icons.Filled.NorthEast, C.green) { onPick("direct") }
    }
}

@Composable
private fun SwitchOption(on: Boolean, title: String, icon: ImageVector, tint: Color, onClick: () -> Unit) {
    Row(
        Modifier.height(28.dp).clip(CircleShape).background(if (on) tint else Color.Transparent)
            .quietClick(onClick = onClick).padding(horizontal = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Glyph(icon, 11.dp, if (on) C.onAccent else C.muted)
        Mix(title, size = 12, weight = FontWeight.SemiBold, color = if (on) C.onAccent else C.muted, maxLines = 1)
    }
}

@Composable
private fun MatchMenu(model: Model, value: String, onPick: (String) -> Unit) {
    val options = listOf("suffix" to model.t("appsDomainSuffix"), "domain" to model.t("appsDomainExact"), "keyword" to model.t("appsDomainKeyword"))
    Box(Modifier.widthIn(max = 190.dp)) {
        SettingsSelectRow("", null, value, options, inset = false) { onPick(it) }
    }
}
