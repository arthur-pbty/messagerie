package fr.arthurp.messagerie.ui

import android.provider.Settings
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.Lining
import kotlinx.coroutines.delay

private const val STEP_MILLISECONDS = 40L
private const val WIDTH = Lining.COLUMNS * Lining.SIZE
private const val HEIGHT = Lining.ROWS * Lining.SIZE

/** Des arcs autour de deux coins opposés, qui se raccordent d'un carreau à l'autre. */
private fun drawn(tiles: List<Boolean>) = Path().apply {
    val size = Lining.SIZE
    tiles.forEachIndexed { index, turned ->
        val x = (index / Lining.ROWS) * size
        val y = (index % Lining.ROWS) * size
        for (r in listOf(size / 3, 2 * size / 3)) {
            val left = if (turned) Offset(x, y) else Offset(x + size, y)
            val right = if (turned) Offset(x + size, y + size) else Offset(x, y + size)
            arcTo(Rect(left, r), if (turned) 0f else 90f, 90f, forceMoveTo = true)
            arcTo(Rect(right, r), if (turned) 180f else 270f, 90f, forceMoveTo = true)
        }
    }
}

private fun DrawScope.pattern(path: Path, lines: Color, stroke: Float) {
    val width = size.width / density
    val height = size.height / density
    // Un dessin entier au milieu : le rabat est le même sur tous les écrans.
    val first = ((width / 2) % WIDTH) - WIDTH
    scale(density, Offset.Zero) {
        var x = first
        while (x < width) {
            var y = 0f
            while (y < height) {
                translate(x, y) { drawPath(path, lines, style = Stroke(stroke)) }
                y += HEIGHT
            }
            x += WIDTH
        }
    }
}

private fun flap(width: Float, fold: Float, tip: Float) = Path().apply {
    lineTo(width, 0f)
    lineTo(width, fold)
    lineTo(width / 2, tip)
    lineTo(0f, fold)
    close()
}

/**
 * Le rabat de l'enveloppe, en haut de chaque écran, jusque sous l'heure du téléphone. Les
 * carreaux tournent pendant l'attente, puis se rangent dans le dessin de l'ID.
 */
@Composable
fun Envelope(id: String, height: Dp, mixing: Boolean) {
    val resolver = LocalContext.current.contentResolver
    val still = remember {
        Settings.Global.getFloat(resolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
    }
    var shown by remember { mutableStateOf(Lining.tiles(Lining.EXAMPLE_ID)) }
    LaunchedEffect(id, mixing) {
        val target = Lining.tiles(id)
        if (still) {
            shown = target
            return@LaunchedEffect
        }
        while (true) {
            val movable = target.indices.filter { mixing || shown[it] != target[it] }
            val chosen = movable.randomOrNull() ?: break
            shown = shown.mapIndexed { index, turned -> if (index == chosen) !turned else turned }
            delay(STEP_MILLISECONDS)
        }
    }

    val path = remember(shown) { drawn(shown) }
    val body by animateDpAsState(height, tween(if (still) 0 else 350), label = "rabat")
    val bar = with(LocalDensity.current) { WindowInsets.statusBars.getTop(this).toDp() }
    val colors = colors
    Canvas(Modifier.fillMaxWidth().height(bar + body)) {
        val fold = (bar + body * 0.42f).toPx()
        val glue = (if (body < 80.dp) 5.6.dp else 9.6.dp).toPx()
        drawPath(flap(size.width, fold, size.height), colors.gum)
        clipPath(flap(size.width, fold - glue, size.height - glue)) {
            drawRect(colors.lining)
            pattern(path, colors.liningLines, 1.7f)
        }
    }
}

/** La doublure de l'enveloppe d'un ami, sur toute la surface. */
@Composable
fun Lined(id: String, modifier: Modifier = Modifier) {
    val path = remember(id) { drawn(Lining.tiles(id)) }
    val lines = colors.liningLines
    Canvas(modifier.clipToBounds()) { pattern(path, lines, 1.7f) }
}

/** Le rabat de l'enveloppe d'un ami, en petit : on n'en voit qu'un coin. */
@Composable
fun Portrait(id: String, modifier: Modifier = Modifier) {
    val path = remember(id) { drawn(Lining.tiles(id)) }
    val colors = colors
    Canvas(modifier.size(64.dp, 42.7.dp)) {
        clipPath(flap(size.width, size.height * 0.55f, size.height)) {
            drawRect(colors.lining, size = Size(size.width, size.height))
            scale(size.width / 120f, Offset.Zero) {
                drawPath(path, colors.liningLines, style = Stroke(2.6f))
            }
        }
    }
}
