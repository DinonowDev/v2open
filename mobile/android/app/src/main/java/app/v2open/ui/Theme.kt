package app.v2open.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** Extra bottom room while the fixed connect button (Settings → Appearance) shows; set by Root. */
val LocalFabClearance = compositionLocalOf { 0.dp }

/** Same measurements as `PageLayout` / `AppFrame` in macos-app/Sources/Design/Theme.swift. */
object PageLayout {
    val horizontal = 28.dp
    val top = 20.dp
    val bottom = 20.dp
    const val titleSize = 28
    const val subtitleSize = 14
    const val captionSize = 12
    val titleToSubtitle = 4.dp
    val subtitleToCaption = 2.dp
    val headerToContent = 14.dp
    val sectionGap = 12.dp
    /** Room under scrolling content for the tab bar, plus the fixed connect button when it shows. */
    val tabBarClearance: Dp @Composable @ReadOnlyComposable get() = 86.dp + LocalFabClearance.current
    /** Room for the Configs dock (selected config + power) above the tab bar. */
    val dockClearance = 92.dp
    /** Room for the fixed connect button (Settings → Appearance) above the tab bar. */
    val fabClearance = 104.dp
}

val LocalLight = staticCompositionLocalOf { false }

/** Settings → Glassy cards: config group cards turn frosted. Sheets stay opaque: without the Mac's blur the list behind would show through. */
val LocalGlassy = staticCompositionLocalOf { false }

private fun rgb(r: Double, g: Double, b: Double, a: Double = 1.0) =
    Color(r.toFloat(), g.toFloat(), b.toFloat(), a.toFloat())

/** Palette copied 1:1 from `enum C` in Theme.swift. Adaptive colors read [LocalLight]. */
object C {
    private class Pair(val light: Color, val dark: Color)
    private val bgP = Pair(rgb(0.945, 0.957, 0.973), rgb(0.059, 0.090, 0.165))
    private val bgTopP = Pair(rgb(0.973, 0.980, 0.992), rgb(0.059, 0.090, 0.165))
    private val bgBottomP = Pair(rgb(0.890, 0.918, 0.949), rgb(0.118, 0.161, 0.231))
    private val cardP = Pair(Color.White, rgb(0.09, 0.13, 0.20))
    private val cardElevatedP = Pair(Color.White, rgb(0.11, 0.16, 0.24))
    private val textP = Pair(rgb(0.090, 0.130, 0.200), Color.White)
    private val overlayP = Pair(Color.Black, Color.White)
    private val lineP = Pair(rgb(0.0, 0.0, 0.0, 0.08), rgb(1.0, 1.0, 1.0, 0.10))
    private val shineP = Pair(rgb(0.0, 0.0, 0.0, 0.04), rgb(1.0, 1.0, 1.0, 0.06))
    private val hairlineP = Pair(rgb(0.0, 0.0, 0.0, 0.10), rgb(1.0, 1.0, 1.0, 0.16))
    private val mutedP = Pair(rgb(0.38, 0.45, 0.54), rgb(0.58, 0.64, 0.72))
    private val trackP = Pair(rgb(0.82, 0.85, 0.90), rgb(0.902, 0.902, 0.918))
    private val fieldFillP = Pair(rgb(0.93, 0.945, 0.965), rgb(0.13, 0.13, 0.15))
    private val fieldFillFocusP = Pair(Color.White, rgb(0.16, 0.16, 0.19))
    private val fieldStrokeP = Pair(rgb(0.0, 0.0, 0.0, 0.10), rgb(0.26, 0.26, 0.28))
    private val switchOffP = Pair(rgb(0.78, 0.81, 0.86), rgb(0.22, 0.22, 0.24))
    private val powerOffTopP = Pair(rgb(0.82, 0.86, 0.92), rgb(0.14, 0.19, 0.28))
    private val powerOffBottomP = Pair(rgb(0.68, 0.74, 0.82), rgb(0.08, 0.11, 0.17))
    // Opaque on purpose: Android has no backdrop blur like the Mac material, so any
    // transparency lets scrolled text show through the floating tab bar.
    private val materialP = Pair(rgb(1.0, 1.0, 1.0), rgb(0.11, 0.16, 0.24))

    @Composable @ReadOnlyComposable
    private fun pick(p: Pair) = if (LocalLight.current) p.light else p.dark

    val bg @Composable @ReadOnlyComposable get() = pick(bgP)
    val bgGradientTop @Composable @ReadOnlyComposable get() = pick(bgTopP)
    val bgGradientBottom @Composable @ReadOnlyComposable get() = pick(bgBottomP)
    val card @Composable @ReadOnlyComposable get() = pick(cardP)
    val cardElevated @Composable @ReadOnlyComposable get() = pick(cardElevatedP)
    val text @Composable @ReadOnlyComposable get() = pick(textP)
    val overlay @Composable @ReadOnlyComposable get() = pick(overlayP)
    val line @Composable @ReadOnlyComposable get() = pick(lineP)
    val shine @Composable @ReadOnlyComposable get() = pick(shineP)
    val hairline @Composable @ReadOnlyComposable get() = pick(hairlineP)
    val muted @Composable @ReadOnlyComposable get() = pick(mutedP)
    val track @Composable @ReadOnlyComposable get() = pick(trackP)
    val fieldFill @Composable @ReadOnlyComposable get() = pick(fieldFillP)
    val fieldFillFocus @Composable @ReadOnlyComposable get() = pick(fieldFillFocusP)
    val fieldStroke @Composable @ReadOnlyComposable get() = pick(fieldStrokeP)
    val switchOff @Composable @ReadOnlyComposable get() = pick(switchOffP)
    val powerOffTop @Composable @ReadOnlyComposable get() = pick(powerOffTopP)
    val powerOffBottom @Composable @ReadOnlyComposable get() = pick(powerOffBottomP)
    /** Stand-in for SwiftUI `.ultraThinMaterial` (Compose has no backdrop blur on all API levels). */
    val material @Composable @ReadOnlyComposable get() = pick(materialP)

    val cyan = rgb(0.243, 0.878, 0.961)
    val accent = rgb(0.133, 0.827, 0.933)
    val accentDeep = rgb(0.024, 0.639, 0.769)
    val speedDown = accent
    val speedUp = rgb(0.655, 0.545, 0.980)
    val speedUpDeep = rgb(0.486, 0.337, 0.925)
    val green = rgb(0.204, 0.780, 0.349)
    val lime = accent
    val limeDeep = accentDeep
    val ping = rgb(0.169, 0.831, 0.478)
    val pingWarn = rgb(0.98, 0.75, 0.22)
    val pingBad = rgb(1.0, 0.36, 0.45)
    val pingDead = rgb(0.95, 0.40, 0.58)
    val danger = rgb(1.0, 0.36, 0.45)
    val warning = rgb(1.0, 0.62, 0.28)
    val onAccent = rgb(0.04, 0.08, 0.14)
    val fieldStrokeFocus = cyan.copy(alpha = 0.75f)
}

object PingMark {
    const val warnAfter = 200
    const val badAfter = 400

    @Composable @ReadOnlyComposable
    fun color(ping: Int): Color = when {
        ping == 0 -> C.pingDead
        ping > badAfter -> C.pingBad
        ping > warnAfter -> C.pingWarn
        ping > 0 -> C.ping
        else -> C.muted.copy(alpha = 0.55f)
    }

    fun label(ping: Int, timeout: String): String = when {
        ping > 0 -> "${ping}ms"
        ping == 0 -> timeout
        else -> "—"
    }
}
