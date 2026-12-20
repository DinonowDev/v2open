package app.v2open.ui

import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.draw.scale
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection

import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBackIos
import androidx.compose.material.icons.automirrored.filled.FormatListBulleted
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.v2open.core.Model
import app.v2open.core.Toast
import app.v2open.core.ToastTone

/** `QuietPressStyle`: no ripple, fade to 0.72 while pressed. */
@Composable
fun Modifier.quietClick(enabled: Boolean = true, onClick: () -> Unit): Modifier {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    // D-pad / keyboard focus (Android TV, a keyboard on a phone): touch never focuses a clickable,
    // so the ring only shows when moving with keys.
    val focused by source.collectIsFocusedAsState()
    return this
        .alpha(if (pressed) 0.72f else 1f)
        .then(if (focused) Modifier.border(2.dp, C.cyan, RoundedCornerShape(10.dp)) else Modifier)
        .clickable(interactionSource = source, indication = null, enabled = enabled, onClick = onClick)
}

/** Flips a right-pointing glyph (chevron) so it points to the reading direction's end in RTL. */
@Composable
fun Modifier.rtlMirror(): Modifier =
    if (LocalLayoutDirection.current == LayoutDirection.Rtl) this.scale(scaleX = -1f, scaleY = 1f) else this

@Composable
fun Glyph(icon: ImageVector, size: Dp, tint: Color, modifier: Modifier = Modifier, description: String? = null) =
    Icon(icon, contentDescription = description, tint = tint, modifier = modifier.size(size))

@Composable
fun SoftSwitch(isOn: Boolean, onChange: (Boolean) -> Unit) {
    val offset by animateDpAsState(if (isOn) 18.dp else 0.dp, tween(160), label = "knob")
    val fill by animateColorAsState(if (isOn) C.green else C.switchOff, tween(160), label = "fill")
    Box(
        Modifier
            .size(40.dp, 22.dp)
            .clip(CircleShape)
            .background(fill)
            .quietClick { onChange(!isOn) }
    ) {
        Box(
            Modifier
                .padding(2.dp)
                .offset(x = offset)
                .size(18.dp)
                .shadow(1.dp, CircleShape)
                .background(Color.White, CircleShape)
        )
    }
}

@Composable
fun SheetActionButton(
    title: String,
    modifier: Modifier = Modifier,
    primary: Boolean = false,
    danger: Boolean = false,
    icon: ImageVector? = null,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(16.dp)
    val label = when {
        primary -> C.onAccent
        danger -> C.danger
        else -> C.text
    }
    val base = modifier
        .fillMaxWidth()
        .height(46.dp)
        .then(if (primary) Modifier.shadow(10.dp, shape, ambientColor = C.cyan, spotColor = C.cyan.copy(alpha = 0.28f)) else Modifier)
        .clip(shape)
    val filled = when {
        primary -> base.background(Brush.linearGradient(listOf(C.cyan, C.accent)))
        danger -> base.background(C.danger.copy(alpha = 0.14f)).border(1.dp, C.danger.copy(alpha = 0.35f), shape)
        else -> base.background(C.cardElevated).border(1.dp, C.line, shape)
    }
    Row(
        filled.quietClick(onClick = onClick).padding(horizontal = 14.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            Glyph(icon, 16.dp, label)
            Spacer(Modifier.width(8.dp))
        }
        Mix(title, size = 15, weight = if (primary) FontWeight.Bold else FontWeight.SemiBold, color = label, maxLines = 1)
    }
}

/** Header used by the four tabs (`PageHeader`). */
@Composable
fun PageHeader(title: String, subtitle: String? = null, caption: String? = null, trailing: @Composable RowScope.() -> Unit = {}) {
    Column(Modifier.fillMaxWidth().padding(top = PageLayout.top)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Mix(title, size = PageLayout.titleSize, weight = FontWeight.Bold, maxLines = 1, modifier = Modifier.weight(1f))
            Spacer(Modifier.width(8.dp))
            trailing()
        }
        if (!subtitle.isNullOrEmpty()) {
            Mix(subtitle, size = PageLayout.subtitleSize, color = C.muted, modifier = Modifier.padding(top = PageLayout.titleToSubtitle))
        }
        if (!caption.isNullOrEmpty()) {
            Mix(caption, size = PageLayout.captionSize, color = C.muted, modifier = Modifier.padding(top = PageLayout.subtitleToCaption))
        }
    }
}

/** Title row of pushed pages (`BackTitle`). */
@Composable
fun BackTitle(model: Model, title: String) {
    Row(
        Modifier.fillMaxWidth().padding(start = PageLayout.horizontal, end = PageLayout.horizontal, top = PageLayout.top, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier.size(32.dp).clip(CircleShape).background(C.cyan.copy(alpha = 0.14f)).quietClick { model.pop() },
            contentAlignment = Alignment.Center,
        ) { Glyph(Icons.AutoMirrored.Filled.ArrowBackIos, 14.dp, C.cyan, Modifier.offset(x = 2.dp)) }
        Spacer(Modifier.width(12.dp))
        Mix(title, size = PageLayout.titleSize, weight = FontWeight.Bold, maxLines = 1)
    }
}

/**
 * Floating capsule tab bar (`TabStrip`). With [power] (Settings → Fixed connect button) a round
 * power button sits at the bar's trailing end, as tall as the bar, as on the Mac.
 */
@Composable
fun TabStrip(model: Model, modifier: Modifier = Modifier, power: Boolean = false) {
    val active = if (model.stack.isEmpty()) model.page else null
    val shape = RoundedCornerShape(percent = 50)
    // The Mac tab strip keeps Home on the left in RTL languages too.
    CompositionLocalProvider(androidx.compose.ui.platform.LocalLayoutDirection provides androidx.compose.ui.unit.LayoutDirection.Ltr) {
    // A backdrop under the floating bar: page text scrolling past must not show in the gap
    // between the capsule and the screen edge (Android has no blur to hide it).
    Box(
        modifier.fillMaxWidth().background(
            Brush.verticalGradient(0f to Color.Transparent, 0.4f to C.bgGradientBottom, 1f to C.bgGradientBottom),
        ),
    ) {
    Row(
        Modifier
            .padding(start = 16.dp, end = 16.dp, bottom = 12.dp, top = 4.dp)
            .height(IntrinsicSize.Min),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
    Row(
        Modifier
            .weight(1f)
            .shadow(16.dp, shape, ambientColor = Color.Black, spotColor = Color.Black.copy(alpha = if (LocalLight.current) 0.10f else 0.28f))
            .clip(shape)
            .background(C.material)
            .border(1.dp, C.hairline, shape)
            .padding(6.dp),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        val tabs = listOf(
            Triple("home", Icons.Filled.Home, model.t("home")),
            Triple("configs", Icons.AutoMirrored.Filled.FormatListBulleted, model.t("configs")),
            Triple("speedtest", Icons.Filled.Speed, model.t("speedTab")),
            Triple("settings", Icons.Filled.Settings, model.t("settings")),
        )
        for ((id, icon, title) in tabs) {
            val on = active == id
            val tint = if (on) C.accent else C.text.copy(alpha = 0.62f)
            Column(
                Modifier.weight(1f).quietClick { model.go(id) }.padding(vertical = 8.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(3.dp),
            ) {
                Glyph(icon, 19.dp, tint)
                Mix(title, size = 10, weight = FontWeight.SemiBold, color = tint, maxLines = 1)
            }
        }
    }
    AnimatedVisibility(
        visible = power,
        modifier = Modifier.fillMaxHeight(),
        enter = scaleIn(initialScale = 0.6f) + fadeIn(),
        exit = scaleOut(targetScale = 0.6f) + fadeOut(),
    ) {
        PowerConnectButton(
            model, model.runtimeConnected, model.showConnecting,
            tabBar = true, modifier = Modifier.fillMaxHeight().aspectRatio(1f),
        ) { model.toggleConnection() }
    }
    }
    }
    }
}

/** Large round power control with three halo rings (`PowerConnectButton`). */
@Composable
fun PowerConnectButton(
    model: Model,
    connected: Boolean,
    connecting: Boolean,
    compact: Boolean = false,
    dock: Boolean = false,
    /** Fixed connect button docked next to the tab bar: fills [modifier]'s size, no halo rings. */
    tabBar: Boolean = false,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val light = LocalLight.current
    val glyphColor = if (connected || !light) Color.White else C.text
    if (tabBar) {
        Box(
            modifier
                .shadow(
                    if (connected) 8.dp else 16.dp, CircleShape,
                    ambientColor = if (connected) C.lime else Color.Black,
                    spotColor = if (connected) C.lime else Color.Black.copy(alpha = if (light) 0.10f else 0.28f),
                )
                .clip(CircleShape)
                .background(Brush.radialGradient(if (connected) listOf(C.accent, C.accentDeep) else listOf(C.powerOffTop, C.powerOffBottom)))
                .border(1.dp, (if (connected) C.lime else C.overlay).copy(alpha = if (connected) 0.25f else 0.08f), CircleShape)
                // Tappable while connecting too: the tap cancels the attempt.
                .quietClick(onClick = onClick)
                .then(if (connecting) Modifier.semantics { contentDescription = model.t("cancel") } else Modifier),
            contentAlignment = Alignment.Center,
        ) {
            if (connecting) CircularProgressIndicator(color = glyphColor, strokeWidth = 2.dp, modifier = Modifier.size(18.dp))
            else Glyph(Icons.Filled.PowerSettingsNew, 26.dp, glyphColor, description = model.t(if (connected) "disconnect" else "connect"))
        }
        return
    }
    val diameter = when {
        dock -> 34.dp
        compact -> 58.dp
        else -> when (model.settings.optString("connect_button_size", "medium")) {
            "small" -> 86.dp
            "large" -> 132.dp
            else -> 108.dp
        }
    }
    val step = if (dock) 0.dp else if (compact) 14.dp else 16.dp
    val rings = if (dock) 0 else 3
    val glyph = if (connected || !light) Color.White else C.text
    Column(
        // Tappable while connecting too: the tap cancels the attempt (the Mac disables it instead,
        // since its `connect` holds the core until it ends).
        Modifier.quietClick(onClick = onClick)
            .then(if (connecting) Modifier.semantics(mergeDescendants = true) { contentDescription = model.t("cancel") } else Modifier),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(if (compact || dock) 0.dp else 10.dp),
    ) {
        Box(contentAlignment = Alignment.Center, modifier = Modifier.size(diameter + step * 3)) {
            for (ring in 0 until rings) {
                Box(
                    Modifier
                        .size(diameter + step * (ring + 1))
                        .border(1.dp, (if (connected) C.lime else C.muted).copy(alpha = 0.22f - ring * 0.06f), CircleShape)
                )
            }
            Box(
                Modifier
                    .size(diameter)
                    .then(if (connected) Modifier.shadow(if (dock) 4.dp else if (compact) 8.dp else 22.dp, CircleShape, ambientColor = C.lime, spotColor = C.lime) else Modifier)
                    .clip(CircleShape)
                    .background(
                        Brush.radialGradient(
                            if (connected) listOf(C.accent, C.accentDeep) else listOf(C.powerOffTop, C.powerOffBottom),
                        )
                    )
                    .border(1.dp, (if (connected) C.lime else C.overlay).copy(alpha = if (connected) 0.25f else 0.08f), CircleShape),
                contentAlignment = Alignment.Center,
            ) {
                if (connecting) CircularProgressIndicator(color = glyph, strokeWidth = 2.dp, modifier = Modifier.size(if (dock) 14.dp else if (compact) 18.dp else 28.dp))
                else Glyph(Icons.Filled.PowerSettingsNew, if (dock) 16.dp else if (compact) 26.dp else 38.dp, glyph)
            }
        }
        if (!compact && !dock) {
            Mix(
                when {
                    connecting -> model.t("connecting")
                    connected -> model.t("disconnect")
                    else -> model.t("connect")
                },
                size = 15, weight = FontWeight.SemiBold, color = if (connected) C.lime else C.muted,
            )
            if (connecting) Mix(model.t("tapToCancel"), size = 12, color = C.muted)
        }
    }
}

@Composable
fun AppToastView(item: Toast, modifier: Modifier = Modifier) {
    val accent = when (item.tone) {
        ToastTone.Success -> C.green
        ToastTone.Warning -> C.warning
        ToastTone.Error -> C.danger
        ToastTone.Info -> C.cyan
    }
    val icon = when (item.tone) {
        ToastTone.Success -> Icons.Filled.CheckCircle
        ToastTone.Warning -> Icons.Filled.Warning
        ToastTone.Error -> Icons.Filled.Cancel
        ToastTone.Info -> Icons.Filled.Info
    }
    val shape = RoundedCornerShape(14.dp)
    Row(
        modifier
            .fillMaxWidth()
            .shadow(14.dp, shape, spotColor = Color.Black.copy(alpha = if (LocalLight.current) 0.12f else 0.4f))
            .clip(shape)
            .background(C.cardElevated.copy(alpha = 0.96f))
            .border(1.dp, accent.copy(alpha = 0.55f), shape)
            .padding(horizontal = 14.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Glyph(icon, 18.dp, accent)
        Mix(item.text, size = 14, weight = FontWeight.SemiBold, maxLines = 3, modifier = Modifier.weight(1f))
        if (item.action != null && item.actionLabel != null) {
            Mix(
                item.actionLabel, size = 14, weight = FontWeight.Bold, color = C.cyan, maxLines = 1,
                modifier = Modifier.clip(RoundedCornerShape(8.dp)).quietClick(onClick = item.action).padding(horizontal = 6.dp, vertical = 4.dp),
            )
        }
    }
}

/** `SettingsCard`: elevated card with shine gradient and hairline border. */
@Composable
fun SettingsCard(content: @Composable ColumnScope.() -> Unit) {
    val shape = RoundedCornerShape(16.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(C.cardElevated)
            .background(Brush.verticalGradient(listOf(C.shine, Color.Transparent)))
            .border(BorderStroke(1.dp, Brush.linearGradient(listOf(C.hairline, C.line))), shape),
        content = content,
    )
}

@Composable
fun SettingsSectionLabel(text: String) =
    Mix(text, size = 12, weight = FontWeight.SemiBold, color = C.muted, modifier = Modifier.padding(start = 4.dp))

@Composable
fun SettingsDivider(inset: Dp = 14.dp) =
    Box(Modifier.padding(start = inset).fillMaxWidth().height(1.dp).background(C.line))

@Composable
fun SettingsToggleRow(title: String, hint: String? = null, isOn: Boolean, onChange: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Mix(title, size = 15, weight = FontWeight.Medium)
            if (!hint.isNullOrEmpty()) Mix(hint, size = 12, color = C.muted)
        }
        Spacer(Modifier.width(12.dp))
        SoftSwitch(isOn, onChange)
    }
}

@Composable
fun SettingsNavRow(icon: ImageVector, title: String, value: String = "", tint: Color = C.cyan, chevron: Boolean = true, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().quietClick(onClick = onClick).padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(32.dp).clip(RoundedCornerShape(10.dp)).background(tint.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
            Glyph(icon, 16.dp, tint)
        }
        Mix(title, size = 15, weight = FontWeight.SemiBold, maxLines = 1, modifier = Modifier.weight(1f))
        if (value.isNotEmpty()) Mix(value, size = 13, color = C.muted, maxLines = 1)
        if (chevron) Glyph(Icons.AutoMirrored.Filled.KeyboardArrowRight, 16.dp, C.muted.copy(alpha = 0.7f))
    }
}

/** `SettingsSelectRow` + `SoftSelect`: label above a field-styled dropdown. */
@Composable
fun SettingsSelectRow(
    title: String,
    icon: ImageVector?,
    value: String,
    options: List<Pair<String, String>>,
    inset: Boolean = true,
    onSelect: (String) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(14.dp)
    val chosen = options.firstOrNull { it.first == value }?.second ?: value
    Column(Modifier.fillMaxWidth().then(if (inset) Modifier.padding(horizontal = 14.dp, vertical = 12.dp) else Modifier), verticalArrangement = Arrangement.spacedBy(7.dp)) {
        if (title.isNotEmpty()) Mix(title, size = 12, weight = FontWeight.SemiBold, color = if (open) C.cyan else C.muted)
        Box {
            Row(
                Modifier
                    .fillMaxWidth()
                    .clip(shape)
                    .background(if (open) C.fieldFillFocus else C.fieldFill)
                    .border(if (open) 1.5.dp else 1.dp, if (open) C.fieldStrokeFocus else C.fieldStroke, shape)
                    .quietClick { open = true }
                    .padding(horizontal = 14.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                if (icon != null) Glyph(icon, 16.dp, if (open) C.cyan else C.muted)
                Mix(chosen, size = 15, weight = FontWeight.Medium, modifier = Modifier.weight(1f), maxLines = 1)
                Glyph(Icons.Filled.KeyboardArrowDown, 16.dp, C.muted)
            }
            MaterialTheme(colorScheme = MaterialTheme.colorScheme.copy(surface = C.cardElevated, surfaceContainer = C.cardElevated)) {
                DropdownMenu(expanded = open, onDismissRequest = { open = false }, modifier = Modifier.background(C.cardElevated).widthIn(min = 240.dp)) {
                    for ((key, label) in options) {
                        val on = key == value
                        Row(
                            Modifier
                                .padding(horizontal = 8.dp, vertical = 1.dp)
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(if (on) C.cyan.copy(alpha = 0.12f) else Color.Transparent)
                                .quietClick { onSelect(key); open = false }
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Mix(label, size = 14, weight = if (on) FontWeight.SemiBold else FontWeight.Normal, color = if (on) C.cyan else C.text, modifier = Modifier.weight(1f))
                            if (on) Glyph(Icons.Filled.Check, 14.dp, C.cyan)
                        }
                    }
                }
            }
        }
    }
}
