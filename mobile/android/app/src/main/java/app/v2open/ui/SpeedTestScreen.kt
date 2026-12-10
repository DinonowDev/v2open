package app.v2open.ui

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.v2open.core.Model

/** Placeholder: the speed test comes in phase 5 (mobile/android/ROADMAP.md). */
@Composable
fun SpeedTestScreen(model: Model) {
    Column(Modifier.fillMaxSize().padding(horizontal = PageLayout.horizontal)) {
        PageHeader(model.t("speedTab"))
        Spacer(Modifier.height(PageLayout.headerToContent))
        Mix(model.t("mobileComingSoon"), size = 14, color = C.muted)
    }
}
