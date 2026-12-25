package fr.arthurp.messagerie.screens

import android.widget.ImageView
import androidx.compose.foundation.AndroidExternalSurface
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.coerceIn
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.compose.LifecycleStartEffect
import fr.arthurp.messagerie.Drawn
import fr.arthurp.messagerie.LARGEST_SIDE
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.Shelved
import fr.arthurp.messagerie.Sound
import fr.arthurp.messagerie.engine.File
import fr.arthurp.messagerie.engine.FileKind
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.shown
import fr.arthurp.messagerie.ui.Icon
import fr.arthurp.messagerie.ui.IconButton
import fr.arthurp.messagerie.ui.Late
import fr.arthurp.messagerie.ui.Seek
import fr.arthurp.messagerie.ui.TextLink
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import kotlinx.coroutines.delay

private const val MOST_ZOOM = 5f

/** Une photo ou une vidéo en grand, sur tout l'écran. */
@Composable
fun Viewer(session: Session, conversation: String, message: Message, file: File, onClose: () -> Unit) = Dialog(
    onClose,
    DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
) {
    val shelved = remember(file.id) { Shelved(session, conversation, message, file) }
    val (saving, save) = rememberSaving(shelved)
    val video = file.kind is FileKind.Video
    var broken by remember { mutableStateOf(false) }
    var here by remember { mutableStateOf(false) }
    var tries by remember { mutableIntStateOf(0) }
    LaunchedEffect(tries, session.online) { if (!here) here = shelved.load() }

    Column(Modifier.fillMaxSize().background(Over).windowInsetsPadding(WindowInsets.safeDrawing)) {
        Box(Modifier.weight(1f).fillMaxWidth(), Alignment.Center) {
            val failure = shelved.failure
            when {
                broken -> Words(
                    stringResource(if (video) R.string.broken_video else R.string.broken_image),
                    Modifier.padding(24.dp), color = Color.White,
                )
                here && video -> Film(session, shelved) { broken = true }
                here -> Zoomed(shelved, message.text) { broken = true }
                failure != null -> Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Words(stringResource(downloadFailure(failure)), Modifier.padding(24.dp), color = Color.White)
                    TextLink(stringResource(R.string.retry), { tries++ }, color = Color.White)
                }
                else -> Late { Words(percent(session.progress[file.id] ?: 0f), color = Color.White) }
            }
        }
        saving.told?.let { (told, _) ->
            Words(
                told,
                Modifier.padding(20.dp, 6.dp).semantics { liveRegion = LiveRegionMode.Polite },
                color = Color.White,
            )
        }
        Row(Modifier.fillMaxWidth().padding(20.dp, 4.dp), Arrangement.SpaceBetween) {
            TextLink(stringResource(R.string.file_save), save, color = Color.White)
            TextLink(stringResource(R.string.file_close), onClose, color = Color.White)
        }
    }
}

/** Deux doigts l'agrandissent, ou deux touches rapides. */
@Composable
private fun Zoomed(shelved: Shelved, caption: String, onBroken: () -> Unit) {
    var drawn by remember { mutableStateOf<Drawn?>(null) }
    LaunchedEffect(shelved) {
        val found = shelved.drawn(LARGEST_SIDE)
        if (found is Drawn.Broken || found is Drawn.Absent) onBroken() else drawn = found
    }
    var scale by remember { mutableFloatStateOf(1f) }
    var moved by remember { mutableStateOf(Offset.Zero) }
    var size by remember { mutableStateOf(IntSize.Zero) }
    fun zoom(to: Float, by: Offset) {
        scale = to.coerceIn(1f, MOST_ZOOM)
        // Le bord de l'écran ne quitte jamais l'image.
        val (x, y) = size.width * (scale - 1) / 2 to size.height * (scale - 1) / 2
        moved = Offset((moved.x + by.x).coerceIn(-x, x), (moved.y + by.y).coerceIn(-y, y))
    }
    val told = caption.ifEmpty { stringResource(R.string.message_image) }
    val whole = Modifier.fillMaxSize().clipToBounds().onSizeChanged { size = it }
        .pointerInput(Unit) { detectTapGestures(onDoubleTap = { zoom(if (scale > 1) 1f else 2.5f, Offset.Zero) }) }
        .pointerInput(Unit) { detectTransformGestures { _, by, zoom, _ -> zoom(scale * zoom, by) } }
        .graphicsLayer {
            scaleX = scale
            scaleY = scale
            translationX = moved.x
            translationY = moved.y
        }
        .semantics { contentDescription = told }
    when (val now = drawn) {
        is Drawn.Still -> Image(now.image.asImageBitmap(), null, whole, contentScale = ContentScale.Fit)
        is Drawn.Moving -> Moving(now.image, whole, ImageView.ScaleType.FIT_CENTER)
        else -> {}
    }
}

@Composable
private fun Film(session: Session, shelved: Shelved, onBroken: () -> Unit) {
    val kind = shelved.file.kind as FileKind.Video
    LaunchedEffect(shelved) {
        val contents = shelved.open() ?: return@LaunchedEffect onBroken()
        session.play(shelved.file.id, contents, speech = false, onBroken)
    }
    DisposableEffect(shelved) { onDispose(session::silence) }
    // Cachée, une vidéo n'a pas à continuer.
    LifecycleStartEffect(shelved) { onStopOrDispose { session.sound?.pause() } }
    // Un vocal écouté juste avant est peut-être encore là.
    val sound = session.sound?.takeIf { it.id == shelved.file.id } ?: return
    key(sound) { Screened(sound, kind) }
}

/** L'image d'une vidéo et ses commandes. */
@Composable
private fun Screened(sound: Sound, kind: FileKind.Video) {
    Ticking(sound)
    val shown = LocalView.current
    DisposableEffect(sound.playing) {
        shown.keepScreenOn = sound.playing
        onDispose { shown.keepScreenOn = false }
    }
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.weight(1f), Alignment.Center) {
            AndroidExternalSurface(Modifier.aspectRatio(kind.width.toFloat() / kind.height.toFloat())) {
                onSurface { surface, _, _ ->
                    sound.show(surface)
                    surface.onDestroyed { sound.show(null) }
                }
            }
        }
        Row(Modifier.padding(horizontal = 8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            PlayButton(sound.playing, Color.White) { if (sound.playing) sound.pause() else sound.play() }
            val length = sound.length
            val told = stringResource(R.string.sound_position, clock(sound.position), clock(length))
            Seek(stringResource(R.string.sound_seek), told, sound.position, length, Color.White, Modifier.weight(1f), sound::seek)
            Words(clock(sound.position), Modifier.clearAndSetSemantics {}.padding(end = 12.dp), Type.small, Color.White)
        }
    }
}

/** Fait avancer ce qu'on voit d'un son. */
@Composable
fun Ticking(sound: Sound) = LaunchedEffect(sound, sound.playing) {
    while (sound.playing) {
        sound.tick()
        delay(100)
    }
}

@Composable
fun PlayButton(playing: Boolean, color: Color, onClick: () -> Unit) = IconButton(
    if (playing) Icon.Pause else Icon.Play,
    stringResource(if (playing) R.string.sound_pause else R.string.sound_play),
    onClick,
    color = color,
)

/** « 1:05 » */
fun clock(seconds: Float): String {
    val whole = seconds.toInt()
    return "${whole / 60}:${(whole % 60).toString().padStart(2, '0')}"
}
