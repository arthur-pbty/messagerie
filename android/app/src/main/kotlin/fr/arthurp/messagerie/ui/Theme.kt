package fr.arthurp.messagerie.ui

import android.view.WindowManager
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import fr.arthurp.messagerie.R

/** Du papier, de l'encre bleue, un surligneur et un stylo rouge. Les couleurs du site. */
class Colors(
    val paper: Color,
    val ink: Color,
    val inkSoft: Color,
    val line: Color,
    val action: Color,
    val onAction: Color,
    val lining: Color,
    val liningLines: Color,
    val gum: Color,
    val marker: Color,
    val red: Color,
) {
    val onLining = Color.White
    val onMarker = Color(0xFF161E5C)
}

private val Day = Colors(
    paper = Color(0xFFFFFFFF),
    ink = Color(0xFF161E5C),
    inkSoft = Color(0xFF505991),
    line = Color(0xFF7B85B8),
    action = Color(0xFF2236A8),
    onAction = Color(0xFFFFFFFF),
    lining = Color(0xFF2236A8),
    liningLines = Color(0xFF8FA0EE),
    gum = Color(0xFFDDE4FB),
    marker = Color(0xFFFFF07A),
    red = Color(0xFFB4231A),
)

private val Night = Colors(
    paper = Color(0xFF10174A),
    ink = Color(0xFFE8ECFF),
    inkSoft = Color(0xFFB0B9EC),
    line = Color(0xFF7480C4),
    action = Color(0xFFDBE2FF),
    onAction = Color(0xFF10174A),
    lining = Color(0xFF3449CC),
    liningLines = Color(0xFF93A4F4),
    gum = Color(0xFF263074),
    marker = Color(0xFFF5E465),
    red = Color(0xFFFFA79D),
)

val LocalColors = staticCompositionLocalOf { Day }
val colors: Colors @Composable get() = LocalColors.current

/** La couleur du texte, là où il est. */
val LocalInk = compositionLocalOf { Day.ink }

val Corner = 4.dp

/** Dessinée pour que les caractères ne se confondent pas : on recopie des codes. */
@OptIn(ExperimentalTextApi::class)
private val Atkinson = FontFamily(
    listOf(400, 600, 650, 700, 750).map {
        val weight = FontWeight(it)
        Font(R.font.atkinson, weight, variationSettings = FontVariation.Settings(FontVariation.weight(it)))
    },
)

object Type {
    val Strong = FontWeight(650)
    val body = TextStyle(fontFamily = Atkinson, fontSize = 17.sp, lineHeight = 1.5.em)
    val soft = body.copy(fontSize = 16.sp)
    val small = body.copy(fontSize = 14.5.sp, fontFeatureSettings = "tnum")
    val strong = body.copy(fontWeight = Strong)
    val section = body.copy(fontSize = 19.sp, fontWeight = FontWeight(700), lineHeight = 1.3.em)
    val bar = body.copy(fontSize = 21.5.sp, fontWeight = FontWeight(750), lineHeight = 1.25.em)
    val title = body.copy(
        fontSize = 31.sp,
        fontWeight = FontWeight(750),
        lineHeight = 1.12.em,
        letterSpacing = (-0.01).em,
        lineBreak = LineBreak.Heading,
    )
    val code = body.copy(fontSize = 26.sp, fontWeight = FontWeight(600), letterSpacing = 0.06.em, lineHeight = 1.3.em)
}

@Composable
fun Theme(content: @Composable () -> Unit) {
    val now = if (isSystemInDarkTheme()) Night else Day
    CompositionLocalProvider(
        LocalColors provides now,
        LocalInk provides now.ink,
        LocalIndication provides Pressed,
        LocalTextSelectionColors provides TextSelectionColors(now.action, now.action.copy(alpha = 0.3f)),
        content = content,
    )
}

@Composable
fun Words(
    text: String,
    modifier: Modifier = Modifier,
    style: TextStyle = Type.body,
    color: Color = LocalInk.current,
    maxLines: Int = Int.MAX_VALUE,
) = Words(AnnotatedString(text), modifier, style, color, maxLines)

@Composable
fun Words(
    text: AnnotatedString,
    modifier: Modifier = Modifier,
    style: TextStyle = Type.body,
    color: Color = LocalInk.current,
    maxLines: Int = Int.MAX_VALUE,
) = BasicText(
    text = text,
    modifier = modifier,
    style = style.copy(color = color),
    maxLines = maxLines,
    overflow = TextOverflow.Ellipsis,
)

/** Combien d'écrans secrets sont là : pendant un passage, il peut y en avoir deux. */
private var secrets = 0

/** Cet écran montre un mot de passe ou un code : ni capture, ni aperçu dans les apps récentes. */
@Composable
fun Secret() {
    val window = LocalActivity.current?.window ?: return
    DisposableEffect(window) {
        if (secrets++ == 0) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        onDispose { if (--secrets == 0) window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE) }
    }
}
