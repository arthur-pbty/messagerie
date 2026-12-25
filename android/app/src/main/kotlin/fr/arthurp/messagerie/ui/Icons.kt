package fr.arthurp.messagerie.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.engine.File

private const val HANDSET =
    "M3.4 2h2.2l1.3 3-1.6 1.2a8.2 8.2 0 0 0 4.5 4.5L11 9.1l3 1.3v2.2A1.4 1.4 0 0 1 12.6 14 10.6 10.6 0 0 1 2 3.4 1.4 1.4 0 0 1 3.4 2z"

/**
 * Un dessin fait de traits. Chacun passe par des points, de 0 à 1 ; ou bien `path`, sur un
 * carré de 16, comme sur le site.
 */
enum class Icon(
    vararg val lines: List<Pair<Float, Float>>,
    val filled: Boolean = false,
    val path: String? = null,
    val turned: Float = 0f,
) {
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
    Phone(path = HANDSET),

    /** Le combiné est reposé. */
    HangUp(path = HANDSET, turned = 135f),
    Video(path = "M1.5 4.3h8.4v7.4H1.5zM9.9 7.2l4.6-2.5v6.6L9.9 8.8"),
    Turn(path = "M3 6.6a5.2 5.2 0 0 1 9.7-1M13 9.4a5.2 5.2 0 0 1-9.7 1M12.9 2.4v3.2H9.7M3.1 13.6v-3.2h3.2"),
    Speaker(path = "M2 6h2.6L8.4 3v10L4.6 10H2zM10.6 6a3 3 0 0 1 0 4M12.4 4a5.8 5.8 0 0 1 0 8"),
    Chat(path = "M2 3h12v8H7.5L4.5 13.6V11H2z"),
}

@Composable
fun Drawing(icon: Icon, color: Color, size: Dp = 22.dp, crossed: Boolean = false) {
    val drawn = remember(icon) { icon.path?.let { PathParser().parsePathString(it).toPath() } }
    Canvas(Modifier.size(size)) {
        val side = this.size.width
        if (drawn != null) rotate(icon.turned) {
            scale(side / 16, Offset.Zero) {
                drawPath(drawn, color, style = Stroke(1.4f, cap = StrokeCap.Round, join = StrokeJoin.Round))
            }
        }
        lines(icon, color)
        if (crossed) drawLine(color, Offset(side * 0.12f, side * 0.12f), Offset(side * 0.88f, side * 0.88f), side * 0.0875f, StrokeCap.Round)
    }
}

private fun DrawScope.lines(icon: Icon, color: Color) {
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
fun IconButton(icon: Icon, name: String, onClick: () -> Unit, color: Color = colors.action, enabled: Boolean = true) = Box(
    Modifier.size(48.dp).alpha(if (enabled) 1f else 0.45f)
        .clickable(enabled = enabled, role = Role.Button, onClick = onClick).semantics { contentDescription = name },
    contentAlignment = Alignment.Center,
) { Drawing(icon, color) }
