package fr.arthurp.messagerie.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/** Toujours foncé sur blanc : beaucoup de téléphones ne lisent pas l'inverse. */
@Composable
fun QrCode(squares: List<List<Boolean>>, label: String, modifier: Modifier) {
    Canvas(
        modifier.widthIn(max = 288.dp).fillMaxWidth().aspectRatio(1f).background(Color.White)
            .semantics { contentDescription = label },
    ) {
        // Le blanc demandé autour, sans quoi un téléphone ne le reconnaît pas.
        val margin = 4
        val side = (size.width / (squares.size + 2 * margin)).toInt().toFloat()
        val start = (size.width - side * squares.size) / 2
        squares.forEachIndexed { y, row ->
            row.forEachIndexed { x, black ->
                if (black) {
                    drawRect(Color(0xFF161E5C), Offset(start + x * side, start + y * side), Size(side, side))
                }
            }
        }
    }
}
