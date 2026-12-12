package app.v2open.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Download
import androidx.compose.material.icons.filled.OpenInBrowser
import androidx.compose.material.icons.filled.Schedule
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.filled.SystemUpdate
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.v2open.core.Model

/** The Mac `UpdateBanner` on Home and About: a newer release, "Not now" hides it for that version. */
@Composable
fun UpdateBanner(model: Model, modifier: Modifier = Modifier) {
    val release = model.updateRelease ?: return
    if (model.updateSnoozed || model.updateDismissed == release.version.display) return
    val shape = RoundedCornerShape(16.dp)
    Column(
        modifier.fillMaxWidth().clip(shape).background(C.cyan.copy(alpha = 0.10f)).border(1.dp, C.cyan.copy(alpha = 0.35f), shape).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Glyph(Icons.Filled.SystemUpdate, 16.dp, C.cyan)
            Mix(model.t("updateAvailable"), size = 14, weight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
            Mix(model.t("later"), size = 12, color = C.muted, modifier = Modifier.clip(RoundedCornerShape(8.dp)).quietClick { model.remindUpdateLater() }.padding(6.dp))
        }
        Mix(model.t("updateReady", mapOf("version" to "\u2066${release.version.display}\u2069")), size = 12, color = C.muted)
        val progress = model.updateProgress
        if (model.updateError.isNotEmpty()) Mix(model.updateError, size = 12, color = C.danger)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            SheetActionButton(
                when {
                    progress != null -> model.t("downloadingUpdate", mapOf("percent" to "${(progress * 100).toInt()}%"))
                    release.apk != null -> model.t("downloadAndInstall")
                    else -> model.t("viewRelease")
                },
                Modifier.weight(1f),
                primary = true,
                icon = if (release.apk != null) Icons.Filled.Download else Icons.Filled.OpenInBrowser,
            ) { model.installUpdate() }
            if (release.apk != null && release.page.isNotEmpty()) {
                SheetActionButton(model.t("viewRelease"), Modifier.weight(1f), icon = Icons.Filled.OpenInBrowser) { model.openReleasePage() }
            }
        }
    }
}

/** The launch prompt (Mac `UpdatePromptSheet`): install now, remind me later, or skip this version. */
@Composable
fun UpdatePromptSheet(model: Model) {
    val release = model.updateRelease ?: return
    SheetHeader(
        model.t("updateAvailable"),
        model.t("updateReady", mapOf("version" to "\u2066${release.version.display}\u2069")),
        close = { model.remindUpdateLater() },
    )
    Mix(model.t("updatePromptHint"), size = 13, color = C.muted, modifier = Modifier.padding(bottom = 12.dp))
    if (model.updateError.isNotEmpty()) Mix(model.updateError, size = 12, color = C.danger, modifier = Modifier.padding(bottom = 8.dp))
    val progress = model.updateProgress
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SheetActionButton(
            when {
                progress != null -> model.t("downloadingUpdate", mapOf("percent" to "${(progress * 100).toInt()}%"))
                release.apk != null -> model.t("downloadAndInstall")
                else -> model.t("viewRelease")
            },
            primary = true,
            icon = if (release.apk != null) Icons.Filled.Download else Icons.Filled.OpenInBrowser,
        ) { model.installUpdate() }
        SheetActionButton(model.t("remindLater"), icon = Icons.Filled.Schedule) { model.remindUpdateLater() }
        SheetActionButton(model.t("skipThisVersion"), icon = Icons.Filled.SkipNext) { model.dismissUpdate() }
    }
}
