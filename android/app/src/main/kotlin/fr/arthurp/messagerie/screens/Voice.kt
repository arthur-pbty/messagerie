package fr.arthurp.messagerie.screens

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleStartEffect
import fr.arthurp.messagerie.BARS
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Recorder
import fr.arthurp.messagerie.SHORTEST_VOICE
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.Shelved
import fr.arthurp.messagerie.engine.FileKind
import fr.arthurp.messagerie.engine.Outgoing
import fr.arthurp.messagerie.shown
import fr.arthurp.messagerie.ui.Icon
import fr.arthurp.messagerie.ui.IconButton
import fr.arthurp.messagerie.ui.LocalInk
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Problem
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.TextLink
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.colors
import fr.arthurp.messagerie.ui.seekable
import java.text.NumberFormat
import java.util.Locale
import kotlin.math.max
import kotlinx.coroutines.launch

private val SPEEDS = listOf(1f, 1.5f, 2f)

/** Le dessin d'un son. `done`, de 0 à 1 : ce qui a déjà été écouté. */
@Composable
fun Bars(bars: List<Int>, done: Float, color: Color, modifier: Modifier) = Canvas(modifier) {
    val step = size.width / BARS
    val width = step * 0.62f
    repeat(BARS) { place ->
        // Un silence reste un point.
        val tall = max(2.dp.toPx(), (bars.getOrNull(place) ?: 0) / 255f * size.height)
        val shade = if (place < done * BARS) 1f else 0.45f
        drawRect(color.copy(alpha = shade), Offset(place * step, (size.height - tall) / 2), Size(width, tall))
    }
}

/** Un message vocal. */
@Composable
fun Voice(
    session: Session,
    shelved: Shelved,
    outgoing: Outgoing?,
    aloud: String,
    onCancel: () -> Unit,
    onBroken: () -> Unit,
) {
    val file = shelved.file
    val voice = file.kind as FileKind.Voice
    val ink = LocalInk.current
    val length = max(1f, voice.seconds.toFloat())
    val sound = session.sound?.takeIf { it.id == file.id }
    val position = sound?.position ?: 0f
    val scope = rememberCoroutineScope()
    if (outgoing == null && file.size <= LARGEST_UNASKED) {
        LaunchedEffect(file.id, session.online) { shelved.load() }
    }
    if (sound != null) Ticking(sound)

    fun play(from: Float) {
        scope.launch {
            if (!shelved.load()) return@launch
            val contents = shelved.open() ?: return@launch
            session.play(file.id, contents, speech = true, onBroken)
            if (from > 0) session.sound?.seek(from)
        }
    }

    Column(Modifier.width(264.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            if (outgoing == null) {
                PlayButton(sound?.playing == true, ink) {
                    when {
                        sound == null -> play(0f)
                        sound.playing -> sound.pause()
                        else -> sound.play()
                    }
                }
            }
            val told = stringResource(R.string.sound_position, clock(position), clock(length))
            val label = stringResource(R.string.sound_seek)
            val reach = if (outgoing != null) Modifier else Modifier.seekable(label, told, position, length) {
                if (sound == null) play(it) else sound.seek(it)
            }
            Bars(voice.bars, if (position > 0) position / length else 1f, ink, Modifier.weight(1f).height(48.dp).then(reach).padding(vertical = 8.dp))
        }
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            val shown = clock(if (position > 0) position else voice.seconds.toFloat())
            Words(shown, Modifier.semantics { contentDescription = "$aloud, $shown" }, Type.small)
            if (outgoing != null) {
                if (outgoing.failure == null) Transfer(session.progress[file.id] ?: 0f, ink, onCancel)
            } else {
                val speed = NumberFormat.getInstance(Locale.FRENCH).format(session.speed)
                val said = stringResource(R.string.sound_speed, speed)
                TextLink(
                    "$speed×",
                    { session.hurry(SPEEDS[(SPEEDS.indexOf(session.speed) + 1) % SPEEDS.size]) },
                    Modifier.semantics { contentDescription = said },
                    ink,
                )
            }
        }
        shelved.failure?.let { Words(stringResource(downloadFailure(it)), style = Type.small) }
    }
}

/** L'enregistrement d'un message vocal, de l'ouverture du micro à l'envoi. */
@Composable
fun Recording(recorder: Recorder, onSend: () -> Unit, onCancel: () -> Unit, onLeave: () -> Unit) {
    val leave by rememberUpdatedState(onLeave)
    LaunchedEffect(recorder) { recorder.listen() }
    // La personne change d'écran ou d'app sans rien décider : Android couperait le micro.
    LifecycleStartEffect(recorder) { onStopOrDispose { if (!recorder.decided) leave() } }
    BackHandler(onBack = onCancel)
    // L'écran éteint, Android couperait le micro.
    val shown = LocalView.current
    DisposableEffect(recorder.full) {
        shown.keepScreenOn = !recorder.full
        onDispose { shown.keepScreenOn = false }
    }
    val said = stringResource(R.string.voice_recording)
    Column {
        if (recorder.full) Problem(stringResource(R.string.voice_stopped), Modifier.padding(bottom = 8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(Icon.Cross, stringResource(R.string.voice_cancel), onCancel)
            Bars(recorder.bars, 1f, if (recorder.full) colors.inkSoft else colors.red, Modifier.weight(1f).height(32.dp))
            Words(clock(recorder.seconds), Modifier.semantics { contentDescription = said }, Type.strong)
            PushButton(
                stringResource(R.string.send), onSend,
                look = Look.Primary, small = true, enabled = recorder.seconds >= SHORTEST_VOICE,
            )
        }
    }
}
