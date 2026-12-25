package fr.arthurp.messagerie.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.durationOf

const val HOUR = 3_600u
const val DAY = 24u * HOUR

/** Choisir un temps en secondes, ou aucun. */
@Composable
fun Duration(none: String, choices: List<UInt>, value: UInt?, onChange: (UInt?) -> Unit) {
    val resources = LocalResources.current
    // Une autre app a pu en choisir une autre.
    val all = listOf(null) + if (value == null || value in choices) choices else listOf(value) + choices
    Column(Modifier.padding(top = 4.dp).selectableGroup()) {
        for (choice in all) {
            Row(
                Modifier.fillMaxWidth().heightIn(min = 48.dp)
                    .selectable(choice == value, role = Role.RadioButton) { onChange(choice) },
                Arrangement.spacedBy(12.dp),
                Alignment.CenterVertically,
            ) {
                Dot(choice == value)
                Words(choice?.let { resources.durationOf(it.toInt()) } ?: none)
            }
        }
    }
}

@Composable
private fun Dot(chosen: Boolean) {
    val colors = colors
    Canvas(Modifier.size(24.dp)) {
        val stroke = 2.dp.toPx()
        drawCircle(if (chosen) colors.action else colors.line, (size.minDimension - stroke) / 2, style = Stroke(stroke))
        if (chosen) drawCircle(colors.action, size.minDimension * 0.27f)
    }
}
