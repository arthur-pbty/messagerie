package fr.arthurp.messagerie.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.engine.File

/** Un dessin fait de traits. Chacun passe par des points, de 0 à 1. */
enum class Icon(vararg val lines: List<Pair<Float, Float>>, val filled: Boolean = false) {
    Plus(listOf(0.5f to 0.16f, 0.5f to 0.84f), listOf(0.16f to 0.5f, 0.84f to 0.5f)),
    Cross(listOf(0.22f to 0.22f, 0.78f to 0.78f), listOf(0.78f to 0.22f, 0.22f to 0.78f)),
    Play(listOf(0.26f to 0.12f, 0.88f to 0.5f, 0.26f to 0.88f), filled = true),
    Pause(
        listOf(0.2f to 0.12f, 0.4f to 0.12f, 0.4f to 0.88f, 0.2f to 0.88f),
        listOf(0.6f to 0.12f, 0.8f to 0.12f, 0.8f to 0.88f, 0.6f to 0.88f),
        filled = true,
    ),
    Micro(
        listOf(
            0.36f to 0.2f, 0.42f to 0.1f, 0.58f to 0.1f, 0.64f to 0.2f, 0.64f to 0.46f, 0.58f to 0.56f,
            0.42f to 0.56f, 0.36f to 0.46f, 0.36f to 0.2f,
        ),
        listOf(
            0.2f to 0.46f, 0.24f to 0.62f, 0.36f to 0.73f, 0.5f to 0.76f, 0.64f to 0.73f, 0.76f to 0.62f, 0.8f to 0.46f,
        ),
        listOf(0.5f to 0.76f, 0.5f to 0.92f),
    ),
    Down(
        listOf(0.5f to 0.12f, 0.5f to 0.68f),
        listOf(0.28f to 0.46f, 0.5f to 0.68f, 0.72f to 0.46f),
        listOf(0.18f to 0.86f, 0.82f to 0.86f),
    ),
    File(
        listOf(0.16f to 0.06f, 0.6f to 0.06f, 0.84f to 0.3f, 0.84f to 0.94f, 0.16f to 0.94f, 0.16f to 0.06f),
        listOf(0.6f to 0.06f, 0.6f to 0.3f, 0.84f to 0.3f),
    ),
}

@Composable
fun Drawing(icon: Icon, color: Color, size: Dp = 22.dp) = Canvas(Modifier.size(size)) {
    for (line in icon.lines) {
        val path = Path()
        line.forEachIndexed { place, (x, y) ->
            if (place == 0) path.moveTo(x * this.size.width, y * this.size.height)
            else path.lineTo(x * this.size.width, y * this.size.height)
        }
        val stroke = Stroke(2.4.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round)
        drawPath(path, color, style = if (icon.filled) Fill else stroke)
    }
}

/** Un bouton sans mots. `name` se lit à voix haute. */
@Composable
fun IconButton(icon: Icon, name: String, onClick: () -> Unit, color: Color = colors.action) = Box(
    Modifier.size(48.dp).clickable(role = Role.Button, onClick = onClick).semantics { contentDescription = name },
    contentAlignment = Alignment.Center,
) { Drawing(icon, color) }
