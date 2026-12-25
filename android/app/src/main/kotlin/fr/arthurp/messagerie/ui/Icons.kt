package fr.arthurp.messagerie.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** Un dessin fait de traits. Chacun va d'un point à un autre, de 0 à 1. */
enum class Icon(vararg val lines: List<Pair<Float, Float>>) {
    Plus(listOf(0.5f to 0.16f, 0.5f to 0.84f), listOf(0.16f to 0.5f, 0.84f to 0.5f)),
    Cross(listOf(0.22f to 0.22f, 0.78f to 0.78f), listOf(0.78f to 0.22f, 0.22f to 0.78f)),
}

@Composable
fun Drawing(icon: Icon, color: Color, size: Dp = 22.dp) = Canvas(Modifier.size(size)) {
    for (line in icon.lines) {
        for ((start, end) in line.zipWithNext()) {
            val (x1, y1) = start
            val (x2, y2) = end
            val from = Offset(x1 * this.size.width, y1 * this.size.height)
            drawLine(color, from, Offset(x2 * this.size.width, y2 * this.size.height), 2.4.dp.toPx(), StrokeCap.Round)
        }
    }
}

/** Un bouton sans mots. `name` se lit à voix haute. */
@Composable
fun IconButton(icon: Icon, name: String, onClick: () -> Unit, modifier: Modifier = Modifier) = Box(
    modifier.size(48.dp).clickable(role = Role.Button, onClick = onClick).semantics { contentDescription = name },
    contentAlignment = Alignment.Center,
) { Drawing(icon, colors.action) }
