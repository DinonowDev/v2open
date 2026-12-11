package app.v2open.ui

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ArrowOutward
import androidx.compose.material.icons.filled.Description
import androidx.compose.material.icons.filled.PanTool
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.v2open.core.Model

/** Port of the Mac `LegalView`, worded for Android. Persian text for fa, English otherwise, like the Mac. */
@Composable
fun LegalScreen(model: Model, terms: Boolean) {
    val doc = if (terms) LegalDoc.terms(model.language == "fa") else LegalDoc.privacy(model.language == "fa")
    val context = LocalContext.current
    Column(Modifier.fillMaxSize()) {
        BackTitle(model, model.t(if (terms) "termsOfUse" else "privacyPolicy"))
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                .padding(horizontal = PageLayout.horizontal)
                .padding(top = 8.dp, bottom = PageLayout.bottom + PageLayout.tabBarClearance),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            SettingsCard {
                Row(Modifier.padding(16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Box(Modifier.size(36.dp).clip(RoundedCornerShape(12.dp)).background(C.cyan.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
                        Glyph(if (terms) Icons.Filled.Description else Icons.Filled.PanTool, 16.dp, C.cyan)
                    }
                    Mix(doc.intro, size = 14, weight = FontWeight.Medium, modifier = Modifier.weight(1f))
                }
            }
            SettingsCard {
                doc.clauses.forEachIndexed { index, (title, body) ->
                    if (index > 0) SettingsDivider(16.dp)
                    Row(Modifier.fillMaxWidth().padding(16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Box(Modifier.size(24.dp).clip(RoundedCornerShape(50)).background(C.cyan.copy(alpha = 0.14f)), contentAlignment = Alignment.Center) {
                            Mix("${index + 1}", size = 11, weight = FontWeight.Bold, color = C.cyan)
                        }
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Mix(title, size = 14, weight = FontWeight.SemiBold)
                            Mix(body, size = 13, color = C.muted)
                        }
                    }
                }
            }
            SettingsCard {
                Row(
                    Modifier.fillMaxWidth().quietClick {
                        runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(LegalDoc.SOURCE)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                    }.padding(horizontal = 14.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Mix(doc.sourceTitle, size = 13, color = C.muted, modifier = Modifier.weight(1f))
                    Mix("github.com/DinonowDev/v2open", size = 13, weight = FontWeight.SemiBold, color = C.cyan, maxLines = 1)
                    Glyph(Icons.Filled.ArrowOutward, 11.dp, C.cyan)
                }
            }
        }
    }
}

internal data class LegalDoc(val intro: String, val clauses: List<Pair<String, String>>, val sourceTitle: String) {
    companion object {
        const val SOURCE = "https://github.com/DinonowDev/v2open"

        fun terms(fa: Boolean) = LegalDoc(
            if (fa) "V2Open یک کلاینت محلی VPN/پروکسی برای اندروید است که امیرحسین رضایی آن را توسعه داده. با استفاده از اپ با این شرایط موافقت می‌کنید."
            else "V2Open is a local VPN/proxy client for Android developed by Amirhossein Rezaei. By using the app you agree to these terms.",
            listOf(
                (if (fa) "مسئولیت کانفیگ‌ها با شماست" else "Your configs, your laws") to
                    (if (fa) "مسئولیت کانفیگ‌هایی که وارد می‌کنید و رعایت قوانین کشورتان با شماست."
                    else "You are responsible for the configs you import and for complying with the laws of your country."),
                (if (fa) "هسته‌ها روی همین دستگاه اجرا می‌شوند" else "Cores run on this device") to
                    (if (fa) "اپ هسته‌های sing-box و Xray را روی دستگاه شما اجرا می‌کند. باید حق استفاده از سرورهایی که به آن‌ها وصل می‌شوید را داشته باشید."
                    else "The app runs cores (sing-box / Xray) on your device. You must have the right to use any servers you connect to."),
                (if (fa) "سرویس VPN نمی‌فروشد" else "Not a VPN service") to
                    (if (fa) "V2Open سرویس VPN نمی‌فروشد و سرورهای کانفیگ شما را اداره نمی‌کند."
                    else "V2Open does not sell VPN service. It does not operate the servers in your configs."),
                (if (fa) "بدون تضمین ارائه می‌شود" else "Provided as-is") to
                    (if (fa) "نرم‌افزار «همان‌طور که هست» ارائه می‌شود و تضمینی ندارد. نویسنده مسئول قطعی، فیلتر یا از دست رفتن داده نیست."
                    else "The software is provided as-is, without warranty. The author is not liable for downtime, blocks, or data loss."),
                (if (fa) "سوءاستفاده ممنوع است" else "No abuse") to
                    (if (fa) "از اپ برای حمله، پنهان کردن جرم یا نقض حقوق دیگران استفاده نکنید."
                    else "Do not use the app to attack systems, hide crime, or violate others’ rights."),
            ),
            if (fa) "منبع و به‌روزرسانی" else "Source and updates",
        )

        fun privacy(fa: Boolean) = LegalDoc(
            if (fa) "V2Open طوری ساخته شده که کتابخانه روی همین دستگاه بماند."
            else "V2Open is built to keep your library on this device.",
            listOf(
                (if (fa) "داده روی همین دستگاه می‌ماند" else "Data stays on this device") to
                    (if (fa) "کانفیگ‌ها، مسیرها، DNS و پشتیبان‌ها در حافظه خصوصی اپ می‌مانند مگر خودتان خروجی بگیرید."
                    else "Configs, routes, DNS items and backups stay in the app's private storage unless you export them."),
                (if (fa) "بدون حساب کاربری" else "No accounts") to
                    (if (fa) "اپ حساب کاربری ندارد و کانفیگ شما را برای توسعه‌دهنده نمی‌فرستد."
                    else "The app does not run an account system and does not send your configs to the developer."),
                (if (fa) "بررسی نسخه جدید از GitHub" else "Update check on GitHub") to
                    (if (fa) "بررسی نسخه جدید فقط آخرین ریلیز را از api.github.com می‌خواند و در تنظیمات خاموش می‌شود."
                    else "The update check only reads the latest release from api.github.com and can be turned off in Settings."),
                (if (fa) "تست‌ها از دستگاه شما می‌روند" else "Tests leave from your device") to
                    (if (fa) "تست سرعت و Smart Connect به میزبان‌هایی که تنظیم کرده‌اید (یا generate_204 عمومی) پینگ می‌زنند. این درخواست‌ها از دستگاه شما می‌روند، نه به ما."
                    else "Speed tests and Smart Connect ping the hosts you configure (or public generate_204 endpoints). Those requests go from your device to those hosts, not to us."),
                (if (fa) "لاگ‌ها محلی می‌مانند" else "Logs stay local") to
                    (if (fa) "لاگ کرش و دیباگ محلی می‌ماند مگر خودتان کپی کنید."
                    else "Crash or debug logs stay local unless you copy them yourself."),
            ),
            if (fa) "پرسش‌ها روی GitHub" else "Questions on GitHub",
        )
    }
}
