package app.v2open.ui

import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.sp
import app.v2open.R

/** The same two families the macOS app ships (assets/fonts): Inter for Latin, Vazir for Persian/Arabic. */
val Inter = FontFamily(
    Font(R.font.inter_regular, FontWeight.Normal),
    Font(R.font.inter_medium, FontWeight.Medium),
    Font(R.font.inter_semibold, FontWeight.SemiBold),
    Font(R.font.inter_bold, FontWeight.Bold),
)
val Vazir = FontFamily(
    Font(R.font.vazir_regular, FontWeight.Normal),
    Font(R.font.vazir_medium, FontWeight.Medium),
    Font(R.font.vazir_medium, FontWeight.SemiBold),
    Font(R.font.vazir_bold, FontWeight.Bold),
)

private val mixedPattern = Regex("[\\u0600-\\u06FF\\u0750-\\u077F]+|[^\\u0600-\\u06FF\\u0750-\\u077F]+")

/** Port of `mixed(_:size:weight:)`: each run of Arabic-script text gets Vazir, everything else Inter. */
fun mixed(text: String): AnnotatedString = buildAnnotatedString {
    for (match in mixedPattern.findAll(text)) {
        val run = match.value
        val persian = run.any { it.code in 0x0600..0x06FF }
        pushStyle(SpanStyle(fontFamily = if (persian) Vazir else Inter))
        append(run)
        pop()
    }
}

/** Port of the SwiftUI `Mix` view. */
@Composable
fun Mix(
    text: String,
    size: Int = 16,
    weight: FontWeight = FontWeight.Normal,
    color: Color? = null,
    modifier: Modifier = Modifier,
    maxLines: Int = Int.MAX_VALUE,
    align: TextAlign? = null,
) {
    BasicText(
        // The regex split is cached: pages recompose on every state poll.
        text = remember(text) { mixed(text) },
        modifier = modifier,
        style = TextStyle(
            color = color ?: C.text,
            fontSize = size.sp,
            fontWeight = weight,
            fontFamily = Inter,
            textAlign = align ?: TextAlign.Unspecified,
        ),
        maxLines = maxLines,
        overflow = TextOverflow.Ellipsis,
        softWrap = maxLines > 1,
    )
}

/** Inter with tabular digits, for numbers (`.monospacedDigit()`). Always left-to-right so "0 B" never flips to "B 0". */
/** Monospace text (matcher chips), like the Mac's `.monospaced` design. */
fun monoStyle(size: Int, weight: FontWeight, color: Color) = TextStyle(fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace, fontSize = size.sp, fontWeight = weight, color = color)

fun interStyle(size: Int, weight: FontWeight, color: Color) = TextStyle(
    textDirection = TextDirection.Ltr,
    fontFamily = Inter,
    fontSize = size.sp,
    fontWeight = weight,
    color = color,
    fontFeatureSettings = "tnum",
)

/** Vazir text style for fields whose text is Persian/Arabic. */
fun vazirStyle(size: Int, weight: FontWeight, color: Color) = TextStyle(
    fontFamily = Vazir,
    fontSize = size.sp,
    fontWeight = weight,
    color = color,
)
