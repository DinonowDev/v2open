package app.v2open.ui

import android.content.Intent
import android.net.Uri
import android.os.Build
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.core.graphics.drawable.toBitmap
import app.v2open.core.Model
import io.nekohasekai.libbox.Libbox
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val REPO = "https://github.com/DinonowDev/v2open"

/** Port of `AboutView`: identity, update check, versions, developer, URL schemes and legal pages. Signing and engine updates are Mac-only. */
@Composable
fun AboutScreen(model: Model) {
    val context = LocalContext.current
    val info = remember {
        val pkg = context.packageManager.getPackageInfo(context.packageName, 0)
        val build = if (Build.VERSION.SDK_INT >= 28) pkg.longVersionCode else @Suppress("DEPRECATION") pkg.versionCode.toLong()
        Triple(pkg.versionName ?: "—", build, runCatching { Libbox.version() }.getOrDefault("—"))
    }
    val (version, build, singBox) = info
    // `libxray.so version` (the Xray the core runs in front of sing-box), read once off the main thread.
    val xray by produceState("…") { value = withContext(Dispatchers.IO) { xrayVersion(context) } }
    val icon by produceState<androidx.compose.ui.graphics.ImageBitmap?>(null) {
        value = withContext(Dispatchers.IO) { context.packageManager.getApplicationIcon(context.packageName).toBitmap(192, 192).asImageBitmap() }
    }
    val android = "Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})"
    val report = listOf("V2Open v$version ($build)", "sing-box $singBox", "Xray $xray", android, REPO).joinToString("\n")
    fun open(url: String) = context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))

    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t("about"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            SettingsCard {
                Column(
                    Modifier.fillMaxWidth().padding(18.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    icon?.let { Image(it, null, Modifier.size(76.dp).clip(RoundedCornerShape(18.dp))) } ?: Spacer(Modifier.size(76.dp))
                    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Mix(model.t("app"), size = 22, weight = FontWeight.Bold)
                        Mix(model.t("aboutTaglineMobile"), size = 12, color = C.muted, align = TextAlign.Center)
                    }
                    // Version badge reads left to right in every language.
                    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                        val pill = RoundedCornerShape(50)
                        Row(
                            Modifier.height(24.dp).clip(pill).background(C.text.copy(alpha = 0.06f)).border(1.dp, C.line, pill)
                                .quietClick { model.copy("V2Open v$version ($build)") }.padding(horizontal = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                        ) {
                            Mix("v$version", size = 12, weight = FontWeight.Bold)
                            Mix("($build)", size = 11, weight = FontWeight.Medium, color = C.muted)
                            Glyph(Icons.Filled.ContentCopy, 10.dp, C.muted.copy(alpha = 0.7f))
                        }
                    }
                    // Stacked: side by side the Persian and Russian labels do not fit a phone's width.
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        SheetActionButton(
                            model.t(if (model.updateChecking) "checkingUpdates" else "checkForUpdates"), Modifier.fillMaxWidth(), icon = Icons.Filled.Refresh,
                        ) { model.checkForUpdates(interactive = true) }
                        SheetActionButton(model.t("copyVersions"), Modifier.fillMaxWidth(), icon = Icons.Filled.ContentCopy) { model.copy(report) }
                    }
                    if (model.updateStatus.isNotEmpty() && model.updateRelease == null) {
                        Mix(model.updateStatus, size = 12, color = if (model.updateStatus == model.t("upToDate")) C.green else C.danger, align = TextAlign.Center)
                    }
                    model.updateRelease?.notes?.takeIf { it.isNotBlank() }?.let { notes ->
                        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Mix(model.t("releaseNotes"), size = 12, weight = FontWeight.SemiBold, color = C.muted)
                            Mix(notes, size = 12, color = C.muted, maxLines = 8)
                        }
                    }
                }
            }
            UpdateBanner(model)

            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("versions"))
                SettingsCard {
                    AboutRow(model.t("appVersion"), "$version ($build)")
                    SettingsDivider()
                    AboutRow("sing-box (libbox)", singBox)
                    SettingsDivider()
                    AboutRow("Xray", xray)
                    SettingsDivider()
                    AboutRow("Android", android)
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("developer"))
                SettingsCard {
                    AboutRow(model.t("developedBy"), "Amirhossein Rezaei")
                    SettingsDivider()
                    AboutLink("GitHub", "github.com/DinonowDev") { open("https://github.com/DinonowDev") }
                    SettingsDivider()
                    AboutLink(model.t("sourceRepo"), "github.com/DinonowDev/v2open") { open(REPO) }
                    SettingsDivider()
                    AboutRow(model.t("copyright"), "© 2026 Amirhossein Rezaei")
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("urlSchemes"))
                SettingsCard {
                    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        Mix(model.t("urlSchemesHint"), size = 12, color = C.muted)
                        // Same chips as the Mac; a tap copies the scheme. Latin, so always left to right.
                        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                for (scheme in ABOUT_SCHEMES) {
                                    Mix(
                                        scheme, size = 12, weight = FontWeight.SemiBold, color = C.cyan, maxLines = 1,
                                        modifier = Modifier.clip(RoundedCornerShape(50)).background(C.cyan.copy(alpha = 0.12f))
                                            .quietClick { model.copy(scheme) }.padding(horizontal = 10.dp, vertical = 6.dp),
                                    )
                                }
                            }
                        }
                    }
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("legal"))
                SettingsCard {
                    SettingsNavRow(Icons.Filled.Description, model.t("termsOfUse")) { model.push("terms") }
                    SettingsDivider(58.dp)
                    SettingsNavRow(Icons.Filled.PanTool, model.t("privacyPolicy")) { model.push("privacy") }
                }
            }
        }
    }
}

@Composable
private fun AboutRow(title: String, value: String) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Mix(title, size = 13, color = C.muted, modifier = Modifier.weight(1f))
        Mix(ltr(value.ifEmpty { "—" }), size = 13, weight = FontWeight.SemiBold, maxLines = 1)
    }
}

@Composable
private fun AboutLink(title: String, label: String, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().quietClick(onClick = onClick).padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Mix(title, size = 13, color = C.muted, modifier = Modifier.weight(1f))
        Mix(label, size = 13, weight = FontWeight.SemiBold, color = C.cyan, maxLines = 1)
        Glyph(Icons.Filled.ArrowOutward, 11.dp, C.cyan)
    }
}

/** The Mac About's scheme chips (`AboutSchemeItem.all`); the manifest opens all of `ImportLinks.schemes`. */
private val ABOUT_SCHEMES = listOf(
    "v2open://", "vless://", "vmess://", "trojan://", "ss://", "ssr://", "hy2://", "hysteria://",
    "wireguard://", "v2box://", "hiddify://", "sub://", "clash://", "clashx://",
)

/** First line of `libxray.so version`, e.g. "Xray 25.10.15 (…)" → "25.10.15". */
private fun xrayVersion(context: android.content.Context): String = runCatching {
    val bin = java.io.File(context.applicationInfo.nativeLibraryDir, "libxray.so")
    if (!bin.canExecute()) return@runCatching "—"
    val process = ProcessBuilder(bin.path, "version").redirectErrorStream(true).start()
    val line = process.inputStream.bufferedReader().use { it.readLine().orEmpty() }
    process.waitFor()
    line.split(' ').getOrNull(1)?.takeIf { it.isNotEmpty() } ?: line.ifEmpty { "—" }
}.getOrDefault("—")

/** Latin values ("© 2026 …", "1.4.0 (10)") keep their order inside a right-to-left row. */
private fun ltr(text: String) = if (text.any { it.code in 0x0600..0x06FF }) text else "\u2066$text\u2069"
