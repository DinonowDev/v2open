package app.v2open.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.v2open.core.Model

/** Port of `RootView`: gradient background, four tabs, floating tab strip and toasts. */
@Composable
fun Root(model: Model) {
    val light = model.themeLight
    CompositionLocalProvider(
        LocalLight provides light,
        LocalGlassy provides model.glassy,
        LocalLayoutDirection provides if (model.rtl) LayoutDirection.Rtl else LayoutDirection.Ltr,
    ) {
        BackHandler(enabled = model.sheet != null || model.stack.isNotEmpty() || model.page != "home") {
            when {
                model.sheet != null -> model.sheet = null
                model.stack.isNotEmpty() -> model.pop()
                else -> model.go("home")
            }
        }
        Box(
            Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(C.bgGradientTop, C.bgGradientBottom))),
        ) {
            Box(Modifier.fillMaxSize().systemBarsPadding()) {
                when (model.stack.lastOrNull() ?: model.page) {
                    "about" -> AboutScreen(model)
                    "editor" -> EditorScreen(model)
                    "configs" -> ConfigsScreen(model)
                    "speedtest" -> SpeedTestScreen(model)
                    "settings" -> SettingsScreen(model)
                    else -> HomeScreen(model)
                }
                TabStrip(model, Modifier.align(Alignment.BottomCenter))
            }
            // Sheets cover the tab bar and reach the screen edge, like the Mac overlays.
            ConfigsSheets(model)
            Box(Modifier.fillMaxSize().systemBarsPadding()) {
                // With a sheet open the toast moves to the top so it never covers the sheet.
                val top = model.sheet != null
                AnimatedVisibility(
                    visible = model.toast != null,
                    modifier = Modifier.align(if (top) Alignment.TopCenter else Alignment.BottomCenter)
                        .padding(start = 18.dp, end = 18.dp, top = 12.dp, bottom = 90.dp),
                    enter = slideInVertically { if (top) -it else it } + fadeIn(),
                    exit = slideOutVertically { if (top) -it else it } + fadeOut(),
                ) {
                    model.toast?.let { AppToastView(it) }
                }
            }
        }
    }
}
