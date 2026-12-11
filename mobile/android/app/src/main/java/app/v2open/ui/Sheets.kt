package app.v2open.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBackIos
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Close
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp

/** `SheetBackdrop` + `SheetCard`: dimmed backdrop, card sliding up from the bottom with a grab handle. */
@Composable
fun SheetHost(visible: Boolean, onDismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val light = LocalLight.current
    AnimatedVisibility(visible, enter = fadeIn(), exit = fadeOut()) {
        Box(
            Modifier.fillMaxSize().background(Color.Black.copy(alpha = if (light) 0.28f else 0.55f))
                .clickable(remember { MutableInteractionSource() }, indication = null, onClick = onDismiss),
        )
    }
    Box(Modifier.fillMaxSize().navigationBarsPadding().imePadding(), contentAlignment = Alignment.BottomCenter) {
        AnimatedVisibility(visible, enter = slideInVertically { it } + fadeIn(), exit = slideOutVertically { it } + fadeOut()) {
            val shape = RoundedCornerShape(24.dp)
            Column(
                Modifier.padding(start = 14.dp, end = 14.dp, bottom = 12.dp).fillMaxWidth()
                    .shadow(24.dp, shape, spotColor = Color.Black.copy(alpha = if (light) 0.12f else 0.42f))
                    .clip(shape)
                    .background(C.cardElevated)
                    .background(Brush.verticalGradient(0f to C.shine, 0.5f to Color.Transparent))
                    .border(1.dp, Brush.linearGradient(listOf(C.hairline, C.line)), shape)
                    // Swallow taps so they do not reach the backdrop.
                    .clickable(remember { MutableInteractionSource() }, indication = null) {}
                    .padding(start = 16.dp, end = 16.dp, bottom = 14.dp),
            ) {
                Box(
                    Modifier.padding(top = 10.dp, bottom = 14.dp).align(Alignment.CenterHorizontally)
                        .size(36.dp, 4.dp).clip(CircleShape).background(C.overlay.copy(alpha = 0.22f)),
                )
                content()
            }
        }
    }
}

@Composable
fun SheetHeader(title: String, subtitle: String? = null, back: (() -> Unit)? = null, close: (() -> Unit)? = null) {
    Row(Modifier.fillMaxWidth().padding(bottom = 14.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        if (back != null) {
            Box(
                Modifier.size(32.dp).clip(CircleShape).background(C.cyan.copy(alpha = 0.14f)).quietClick(onClick = back),
                contentAlignment = Alignment.Center,
            ) { Glyph(Icons.AutoMirrored.Filled.ArrowBackIos, 14.dp, C.cyan, Modifier.padding(start = 3.dp)) }
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Mix(title, size = 20, weight = FontWeight.Bold, maxLines = 2)
            if (!subtitle.isNullOrEmpty()) Mix(subtitle, size = 13, color = C.muted)
        }
        if (close != null) {
            Box(
                Modifier.size(32.dp).clip(CircleShape).background(C.overlay.copy(alpha = 0.06f)).quietClick(onClick = close),
                contentAlignment = Alignment.Center,
            ) { Glyph(Icons.Filled.Close, 13.dp, C.muted) }
        }
    }
}

/** `AddQuickTile`: the two big tiles at the top of the Add sheet. */
@Composable
fun AddQuickTile(icon: ImageVector, title: String, hint: String, tint: Color, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val shape = RoundedCornerShape(16.dp)
    Column(
        modifier.heightIn(min = 114.dp).clip(shape).background(C.cardElevated).border(1.dp, tint.copy(alpha = 0.22f), shape)
            .quietClick(onClick = onClick).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(40.dp).clip(RoundedCornerShape(12.dp)).background(tint.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
            Glyph(icon, 19.dp, tint)
        }
        Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Mix(title, size = 14, weight = FontWeight.SemiBold, maxLines = 1)
            Mix(hint, size = 11, color = C.muted, maxLines = 2)
        }
    }
}

/** `AddActionRow`, also used for the rows of menu sheets (chevron off). */
@Composable
fun AddActionRow(icon: ImageVector, title: String, hint: String? = null, tint: Color, chevron: Boolean = true, danger: Boolean = false, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().quietClick(onClick = onClick).padding(horizontal = 12.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(40.dp).clip(RoundedCornerShape(12.dp)).background(tint.copy(alpha = 0.16f)), contentAlignment = Alignment.Center) {
            Glyph(icon, 17.dp, tint)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Mix(title, size = 15, weight = FontWeight.SemiBold, color = if (danger) C.danger else C.text, maxLines = 1)
            if (!hint.isNullOrEmpty()) Mix(hint, size = 12, color = C.muted, maxLines = 1)
        }
        if (chevron) Glyph(Icons.AutoMirrored.Filled.KeyboardArrowRight, 16.dp, C.muted.copy(alpha = 0.7f))
    }
}

/** Rounded group of [AddActionRow]s with inset dividers. */
@Composable
fun ActionGroup(rows: List<@Composable () -> Unit>) {
    val shape = RoundedCornerShape(16.dp)
    Column(Modifier.fillMaxWidth().clip(shape).background(C.cardElevated).border(1.dp, C.line, shape)) {
        rows.forEachIndexed { i, row ->
            if (i > 0) Box(Modifier.padding(start = 64.dp).fillMaxWidth().height(1.dp).background(C.line))
            row()
        }
    }
}

/** Text field of sheets (rename, update URL, file password): `fieldFill` capsule like the Mac inputs. */
@Composable
fun SheetTextField(
    value: String,
    onChange: (String) -> Unit,
    placeholder: String,
    password: Boolean = false,
    keyboard: KeyboardType = KeyboardType.Text,
    autoFocus: Boolean = true,
    onDone: () -> Unit,
) {
    val focus = remember { FocusRequester() }
    var focused by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(14.dp)
    val latin = value.isEmpty() || value.none { it in '؀'..'ۿ' }
    if (autoFocus) LaunchedEffect(Unit) { focus.requestFocus() }
    Box(
        Modifier.fillMaxWidth().height(46.dp).clip(shape).background(if (focused) C.fieldFillFocus else C.fieldFill)
            .border(if (focused) 1.2.dp else 1.dp, if (focused) C.fieldStrokeFocus else C.fieldStroke, shape)
            .padding(horizontal = 14.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        if (value.isEmpty()) {
            if (placeholder.any { it in '\u0600'..'\u06FF' }) Mix(placeholder, size = 14, weight = FontWeight.Medium, color = C.muted.copy(alpha = 0.78f), maxLines = 1)
            else BasicText(placeholder, style = interStyle(14, FontWeight.Medium, C.muted.copy(alpha = 0.78f)), maxLines = 1)
        }
        BasicTextField(
            value, onChange,
            singleLine = true,
            textStyle = if (latin) interStyle(15, FontWeight.Medium, C.text) else vazirStyle(15, FontWeight.Medium, C.text),
            cursorBrush = SolidColor(C.cyan),
            visualTransformation = if (password) PasswordVisualTransformation() else VisualTransformation.None,
            keyboardOptions = KeyboardOptions(keyboardType = if (password) KeyboardType.Password else keyboard, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { onDone() }),
            modifier = Modifier.fillMaxWidth().focusRequester(focus).onFocusChanged { focused = it.isFocused },
        )
    }
}
