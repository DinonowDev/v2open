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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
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
        val pages = rememberSaveableStateHolder()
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
                // Each page keeps its scroll position while a sub-page is open on top of it; popped pages start fresh.
                val path = (listOf(model.page) + model.stack).joinToString("/")
                val known = remember { mutableSetOf<String>() }
                LaunchedEffect(path) {
                    known.filter { it.startsWith("$path/") }.forEach { pages.removeState(it); known.remove(it) }
                    known.add(path)
                }
                pages.SaveableStateProvider(path) {
                // Pages scroll their last rows above the fixed connect button (PageLayout.tabBarClearance).
                CompositionLocalProvider(LocalFabClearance provides if (model.showFixedPower) PageLayout.fabClearance else 0.dp) {
                when (model.stack.lastOrNull() ?: model.page) {
                    "about" -> AboutScreen(model)
                    "backup" -> BackupScreen(model)
                    "logs" -> LogsScreen(model)
                    "diagnostics" -> DiagnosticsScreen(model)
                    "more" -> ToolsScreen(model)
                    "network_settings" -> NetworkScreen(model)
                    "warp" -> WarpScreen(model)
                    "clash_status" -> ClashScreen(model)
                    "on_demand" -> OnDemandScreen(model)
                    "advanced" -> AdvancedScreen(model)
                    "terms" -> LegalScreen(model, terms = true)
                    "privacy" -> LegalScreen(model, terms = false)
                    "xray_advanced" -> XrayAdvancedScreen(model)
                    "apps" -> AppsScreen(model)
                    "editor" -> EditorScreen(model)
                    "routing" -> RoutingScreen(model)
                    "route_editor" -> RouteEditorScreen(model)
                    "geo_assets" -> GeoScreen(model)
                    "dns" -> DnsScreen(model)
                    "dns_items" -> DnsItemsScreen(model)
                    "configs" -> ConfigsScreen(model)
                    "speedtest" -> SpeedTestScreen(model)
                    "speed_settings" -> SpeedSettingsScreen(model)
                    "settings" -> SettingsScreen(model)
                    else -> HomeScreen(model)
                }
                }
                }
                TabStrip(model, Modifier.align(Alignment.BottomCenter))
                // Settings → Appearance → fixed connect button (everywhere, or Home only), as on the Mac.
                if (model.showFixedPower) {
                    val runtime = model.runtime
                    val connected = runtime.optBoolean("connected")
                    Box(Modifier.align(Alignment.BottomEnd).padding(end = 18.dp, bottom = 92.dp)) {
                        PowerConnectButton(model, connected, model.connecting || runtime.optString("phase") == "connecting", compact = true) { model.toggleConnection() }
                    }
                }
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
