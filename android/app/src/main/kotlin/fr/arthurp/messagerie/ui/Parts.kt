package fr.arthurp.messagerie.ui

import android.content.ClipData
import android.content.ClipDescription
import android.os.Build
import android.os.PersistableBundle
import androidx.annotation.StringRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.messageFor
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Un écran qui défile, pas plus large qu'une page. */
@Composable
fun Page(title: String, onBack: (() -> Unit)? = null, content: @Composable ColumnScope.() -> Unit) {
    Box(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
        contentAlignment = Alignment.TopCenter,
    ) {
        Column(Modifier.widthIn(max = 472.dp).fillMaxWidth().padding(20.dp, 4.dp, 20.dp, 40.dp)) {
            if (onBack != null) Back(onBack)
            Words(
                title,
                Modifier.padding(top = 12.dp, bottom = 16.dp).semantics { heading() },
                Type.title,
            )
            content()
        }
    }
}

@Composable
fun Back(onClick: () -> Unit) {
    val name = stringResource(R.string.back)
    val action = colors.action
    // Le trait s'aligne sur le texte de la page, pas le bord du bouton.
    Box(
        Modifier.offset(x = (-12).dp).size(48.dp).clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = name },
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.size(24.dp)) {
            val stroke = 2.4.dp.toPx()
            val tip = Offset(size.width * 0.12f, size.height / 2)
            drawLine(action, tip, Offset(size.width * 0.9f, tip.y), stroke, StrokeCap.Round)
            for (side in listOf(-1, 1)) {
                val end = Offset(size.width * 0.42f, tip.y + side * size.height * 0.3f)
                drawLine(action, tip, end, stroke, StrokeCap.Round)
            }
        }
    }
}

enum class Look { Plain, Primary, Danger }

@Composable
fun PushButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    look: Look = Look.Plain,
    small: Boolean = false,
    enabled: Boolean = true,
    icon: Icon? = null,
) {
    val main = if (look == Look.Danger) colors.red else colors.action
    val shape = RoundedCornerShape(Corner)
    val sized = if (small) modifier else modifier.fillMaxWidth()
    // Un petit bouton se touche aussi facilement qu'un grand.
    Box(
        sized.heightIn(min = 48.dp).clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
        propagateMinConstraints = !small,
    ) {
        Box(
            Modifier.alpha(if (enabled) 1f else 0.45f)
                .border(if (small) 1.5.dp else 2.dp, main, shape)
                .background(if (look == Look.Primary) main else colors.paper, shape)
                .padding(if (small) 13.dp else 20.dp, if (small) 6.dp else 12.dp),
            contentAlignment = Alignment.Center,
        ) {
            val ink = if (look == Look.Primary) colors.onAction else main
            Row(horizontalArrangement = Arrangement.spacedBy(9.dp), verticalAlignment = Alignment.CenterVertically) {
                icon?.let { Drawing(it, ink) }
                Words(text, style = Type.strong.copy(textAlign = TextAlign.Center), color = ink)
            }
        }
    }
}

@Composable
fun TextLink(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, color: Color = colors.action) {
    Box(
        modifier.heightIn(min = 48.dp).clickable(role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.CenterStart,
    ) {
        Words(text, style = Type.body.copy(textDecoration = TextDecoration.Underline), color = color)
    }
}

/** Des boutons l'un sous l'autre, en bas d'un écran. */
@Composable
fun Actions(content: @Composable ColumnScope.() -> Unit) =
    Column(Modifier.padding(top = 32.dp), Arrangement.spacedBy(12.dp), content = content)

@Composable
fun Section(@StringRes title: Int, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.padding(top = 32.dp)) {
        Words(stringResource(title), Modifier.semantics { heading() }, Type.section)
        content()
    }
}

@Composable
fun Soft(text: String, modifier: Modifier = Modifier) =
    Words(text, modifier, Type.soft, colors.inkSoft)

/** Lue à voix haute quand elle apparaît, pour qui utilise TalkBack. */
@Composable
fun Problem(text: String, modifier: Modifier = Modifier) = Words(
    text,
    modifier.semantics { liveRegion = LiveRegionMode.Assertive },
    Type.body.copy(fontWeight = Type.Strong),
    colors.red,
)

/** Pour ce qui ne vaut la peine d'être lu que si cela dure. */
@Composable
fun Late(content: @Composable () -> Unit) {
    var late by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        delay(1_000)
        late = true
    }
    if (late) content()
}

@Composable
fun CopyButton(content: String, text: String = stringResource(R.string.copy), secret: Boolean = false) {
    val clipboard = LocalClipboard.current
    val scope = rememberCoroutineScope()
    var copies by remember { mutableIntStateOf(0) }
    var copied by remember { mutableStateOf(false) }
    LaunchedEffect(copies) {
        if (copies == 0) return@LaunchedEffect
        copied = true
        delay(2_000)
        copied = false
    }
    PushButton(
        if (copied) stringResource(R.string.copied) else text,
        {
            scope.launch {
                clipboard.setClipEntry(ClipEntry(clip(content, secret)))
                copies++
            }
        },
        small = true,
    )
}

/** Un secret copié n'apparaît pas dans l'aperçu que montre Android. */
fun clip(content: String, secret: Boolean) = ClipData.newPlainText("", content).apply {
    if (secret && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        description.extras = PersistableBundle().apply {
            putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true)
        }
    }
}

/** Un bouton qui demande confirmation avant d'agir. */
@Composable
fun Confirm(
    /** Va au bout même si l'écran disparaît. */
    scope: CoroutineScope,
    button: String,
    title: String,
    text: String,
    cancel: String,
    action: String,
    look: Look = Look.Plain,
    small: Boolean = false,
    /** À vérifier d'abord. Rend `false` s'il n'y a rien à demander. */
    before: suspend () -> Boolean = { true },
    onConfirm: suspend () -> String?,
) {
    var asked by remember { mutableStateOf(false) }
    var checking by remember { mutableStateOf(false) }
    PushButton(button, {
        if (!checking) {
            checking = true
            scope.launch {
                asked = before()
                checking = false
            }
        }
    }, look = look, small = small)
    if (!asked) return
    var busy by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }
    Window(title, { if (!busy) asked = false }) {
        Words(text, Modifier.padding(top = 12.dp))
        failure?.let { Problem(stringResource(messageFor(it)), Modifier.padding(top = 12.dp)) }
        Actions {
            PushButton(cancel, { if (!busy) asked = false }, look = Look.Primary)
            PushButton(action, {
                if (!busy) {
                    busy = true
                    failure = null
                    scope.launch {
                        failure = onConfirm()
                        busy = false
                        if (failure == null) asked = false
                    }
                }
            }, look = look)
        }
    }
}

/** Le bandeau en haut d'un écran. */
@Composable
fun Banner(text: String, content: @Composable () -> Unit = {}) {
    Column(
        Modifier.padding(horizontal = 20.dp, vertical = 8.dp).widthIn(max = 432.dp).fillMaxWidth()
            .background(colors.gum, RoundedCornerShape(Corner)).padding(16.dp, 12.dp),
    ) {
        Words(text, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, Type.strong)
        content()
    }
}

/** Des mots passés au surligneur. */
@Composable
fun Marked(text: String, modifier: Modifier = Modifier) = Box(
    modifier.background(colors.marker).padding(7.dp, 2.dp),
) { Words(text, style = Type.code, color = colors.onMarker) }

@Composable
fun WithInk(color: Color, content: @Composable () -> Unit) =
    CompositionLocalProvider(LocalInk provides color, content = content)

/** Une case à cocher et sa phrase, qui se touchent ensemble. */
@Composable
fun Check(text: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    val colors = colors
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp)
            .toggleable(checked, role = Role.Checkbox, onValueChange = onChange).padding(vertical = 10.dp),
        Arrangement.spacedBy(12.dp),
    ) {
        Canvas(Modifier.padding(top = 1.dp).size(24.dp)) {
            val corner = CornerRadius(3.dp.toPx())
            if (checked) {
                drawRoundRect(colors.action, cornerRadius = corner)
                val points = listOf(0.24f to 0.52f, 0.43f to 0.71f, 0.77f to 0.3f)
                    .map { (x, y) -> Offset(x * size.width, y * size.height) }
                points.zipWithNext().forEach { (from, to) ->
                    drawLine(colors.onAction, from, to, 2.6.dp.toPx(), StrokeCap.Round)
                }
            } else {
                val stroke = 2.dp.toPx()
                drawRoundRect(
                    colors.line,
                    Offset(stroke / 2, stroke / 2),
                    Size(size.width - stroke, size.height - stroke),
                    corner,
                    Stroke(stroke),
                )
            }
        }
        Words(text)
    }
}
