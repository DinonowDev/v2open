package app.v2open.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import app.v2open.core.SubscriptionUsage
import java.util.Date

/** Port of `SubscriptionUsageView`: a ring for data left, a ring for days left. */
@Composable
fun SubscriptionUsageCard(model: Model, usage: SubscriptionUsage, modifier: Modifier = Modifier) {
    val t: (String) -> String = { model.t(it) }
    val tint = usageColor(usage.level, C.cyan)
    val light = LocalLight.current
    val shape = RoundedCornerShape(12.dp)
    val dataTitle = usage.dataHeadline(t)
    val dataDetail = usage.dataDetail(t)
    val timeTitle = usage.timeHeadline(t)
    val timeDetail = if (!usage.noExpiry && usage.expire > 0) formatDate(model.language, usage.expire) else ""
    Row(
        modifier
            .fillMaxWidth()
            .background(tint.copy(alpha = if (light) 0.08f else 0.10f), shape)
            .border(1.dp, tint.copy(alpha = 0.22f), shape)
            .padding(horizontal = 12.dp, vertical = 10.dp)
            .clearAndSetSemantics { contentDescription = listOf(dataTitle, dataDetail, timeTitle, timeDetail).filter { it.isNotEmpty() }.joinToString(", ") },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Half(
            ratio = usage.remainingRatio,
            color = usageColor(usage.dataLevel, C.cyan),
            label = if (usage.unlimited) "∞" else "${usage.remainingPercent}%",
            title = dataTitle,
            detail = dataDetail,
        )
        Box(Modifier.width(1.dp).height(34.dp).background(C.line))
        Half(
            ratio = usage.timeRatio,
            color = usageColor(usage.timeLevel, C.speedUp),
            label = usage.timeBadge,
            title = timeTitle,
            detail = timeDetail,
        )
    }
}

@Composable
private fun RowScope.Half(ratio: Double, color: Color, label: String, title: String, detail: String) {
    Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(9.dp)) {
        UsageRing(ratio, color, label)
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Mix(title, size = 13, weight = FontWeight.SemiBold, maxLines = 1)
            if (detail.isNotEmpty()) Mix(detail, size = 11, color = C.muted, maxLines = 1)
        }
    }
}

/** Small progress ring with a centred label; always drawn left-to-right, as on the Mac. */
@Composable
fun UsageRing(ratio: Double, color: Color, label: String, size: Dp = 40.dp) {
    val track = C.line
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
        Box(Modifier.size(size), contentAlignment = Alignment.Center) {
            Canvas(Modifier.fillMaxSize().padding(2.dp)) {
                val stroke = Stroke(width = 4.dp.toPx(), cap = StrokeCap.Round)
                drawArc(track, 0f, 360f, useCenter = false, style = Stroke(width = 4.dp.toPx()))
                drawArc(color, -90f, 360f * ratio.coerceIn(0.001, 1.0).toFloat(), useCenter = false, style = stroke)
            }
            BasicText(
                label,
                style = interStyle(if (label.length > 3) 10 else 11, FontWeight.Bold, C.text),
                maxLines = 1,
                overflow = TextOverflow.Clip,
                modifier = Modifier.padding(4.dp),
            )
        }
    }
}

@Composable
private fun usageColor(level: SubscriptionUsage.Level, ok: Color): Color = when (level) {
    SubscriptionUsage.Level.Ok -> ok
    SubscriptionUsage.Level.Warn -> C.pingWarn
    SubscriptionUsage.Level.Critical -> C.pingBad
}

/** Expiry date like the Mac: medium date, Persian (solar Hijri) calendar in Persian. */
fun formatDate(language: String, epochSeconds: Long): String {
    val locale = if (language == "fa") android.icu.util.ULocale("fa_IR@calendar=persian") else android.icu.util.ULocale.forLanguageTag(language)
    return android.icu.text.DateFormat.getDateInstance(android.icu.text.DateFormat.MEDIUM, locale).format(Date(epochSeconds * 1000))
}
