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
import androidx.compose.material.icons.filled.ArrowOutward
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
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

private const val REPO = "https://github.com/DinonowDev/v2open"

/** Port of `AboutView`: identity, versions and developer card. Updates, signing and engines are Mac-only. */
@Composable
fun AboutScreen(model: Model) {
    val context = LocalContext.current
    val info = remember {
        val pkg = context.packageManager.getPackageInfo(context.packageName, 0)
        val build = if (Build.VERSION.SDK_INT >= 28) pkg.longVersionCode else @Suppress("DEPRECATION") pkg.versionCode.toLong()
        Triple(pkg.versionName ?: "—", build, runCatching { Libbox.version() }.getOrDefault("—"))
    }
    val (version, build, singBox) = info
    val icon = remember { context.packageManager.getApplicationIcon(context.packageName).toBitmap(192, 192).asImageBitmap() }
    val android = "Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})"
    val report = listOf("V2Open v$version ($build)", "sing-box $singBox", android, REPO).joinToString("\n")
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
                    Image(icon, null, Modifier.size(76.dp).clip(RoundedCornerShape(18.dp)))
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
                    SheetActionButton(model.t("copyVersions"), icon = Icons.Filled.ContentCopy) { model.copy(report) }
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsSectionLabel(model.t("versions"))
                SettingsCard {
                    AboutRow(model.t("appVersion"), "$version ($build)")
                    SettingsDivider()
                    AboutRow("sing-box (libbox)", singBox)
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

/** Latin values ("© 2026 …", "1.4.0 (10)") keep their order inside a right-to-left row. */
private fun ltr(text: String) = if (text.any { it.code in 0x0600..0x06FF }) text else "\u2066$text\u2069"
