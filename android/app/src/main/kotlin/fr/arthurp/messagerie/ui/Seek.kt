package fr.arthurp.messagerie.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.coerceIn
import androidx.compose.ui.unit.dp
import kotlin.math.max

/** Le doigt choisit une place entre 0 et `max`. `told` la dit à voix haute. */
fun Modifier.seekable(label: String, told: String, value: Float, max: Float, onChange: (Float) -> Unit): Modifier =
    // À part : sinon, il se lirait avec le message qui le contient.
    semantics(mergeDescendants = true) {
        contentDescription = label
        stateDescription = told
        progressBarRangeInfo = ProgressBarRangeInfo(value.coerceIn(0f, max), 0f..max)
        setProgress {
            onChange(it.coerceIn(0f, max))
            true
        }
    }.composed {
        val change by rememberUpdatedState(onChange)
        val reached = { x: Float, width: Int -> change((x / width).coerceIn(0f, 1f) * max) }
        pointerInput(max) { detectTapGestures { reached(it.x, size.width) } }
            .pointerInput(max) {
                detectHorizontalDragGestures { move, _ ->
                    move.consume()
                    reached(move.position.x, size.width)
                }
            }
    }

/** Une ligne à parcourir du doigt. */
@Composable
fun Seek(label: String, told: String, value: Float, max: Float, color: Color, modifier: Modifier, onChange: (Float) -> Unit) =
    Canvas(modifier.height(48.dp).seekable(label, told, value, max, onChange)) {
        val radius = 9.dp.toPx()
        val at = radius + (size.width - 2 * radius) * if (max > 0) (value / max).coerceIn(0f, 1f) else 0f
        val middle = size.height / 2
        drawLine(color.copy(alpha = 0.45f), Offset(at, middle), Offset(size.width, middle), 4.dp.toPx())
        drawLine(color, Offset(0f, middle), Offset(at, middle), 4.dp.toPx())
        drawCircle(color, radius, Offset(at, middle))
    }
