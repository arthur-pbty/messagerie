package fr.arthurp.messagerie.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties

/** Une question posée au milieu de l'écran. */
@Composable
fun Window(title: String, onClose: () -> Unit, content: @Composable ColumnScope.() -> Unit) = Dialog(onClose) {
    val shape = RoundedCornerShape(Corner)
    Column(
        Modifier.widthIn(max = 400.dp).background(colors.paper, shape).border(2.dp, colors.action, shape)
            .verticalScroll(rememberScrollState()).padding(24.dp),
    ) {
        Words(title, Modifier.semantics { heading() }, Type.section)
        content()
    }
}

/** Un menu qui monte du bas de l'écran, près du pouce. */
@Composable
fun Sheet(onClose: () -> Unit, content: @Composable ColumnScope.() -> Unit) = Dialog(
    onClose,
    DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
) {
    // À côté, le doigt ferme. Un lecteur d'écran a le geste « Retour ».
    val screen = WindowInsets.safeDrawing
    Box(
        Modifier.fillMaxSize().pointerInput(onClose) { detectTapGestures { onClose() } }
            .windowInsetsPadding(screen.only(WindowInsetsSides.Top)),
        Alignment.BottomCenter,
    ) {
        Column(
            Modifier.widthIn(max = 472.dp).fillMaxWidth().pointerInput(Unit) { detectTapGestures {} }
                .background(colors.paper)
                .windowInsetsPadding(screen.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom))
                .verticalScroll(rememberScrollState()).padding(20.dp, 16.dp),
            content = content,
        )
    }
}

/** Une ligne d'un menu. */
@Composable
fun Choice(text: String, onClick: () -> Unit, color: Color = colors.action) = Box(
    Modifier.fillMaxWidth().heightIn(min = 52.dp).clickable(role = Role.Button, onClick = onClick).padding(vertical = 10.dp),
    Alignment.CenterStart,
) { Words(text, style = Type.strong, color = color) }
