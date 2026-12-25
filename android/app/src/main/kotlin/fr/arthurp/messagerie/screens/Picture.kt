package fr.arthurp.messagerie.screens

import android.animation.ValueAnimator
import android.graphics.drawable.Animatable
import android.graphics.drawable.Drawable
import android.view.View
import android.widget.ImageView
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.coerceIn
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import fr.arthurp.messagerie.Drawn
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.Shelved
import fr.arthurp.messagerie.engine.FileKind
import fr.arthurp.messagerie.engine.Outgoing
import fr.arthurp.messagerie.messageFor
import fr.arthurp.messagerie.preview
import fr.arthurp.messagerie.previewOf
import fr.arthurp.messagerie.sizeOf
import fr.arthurp.messagerie.ui.Corner
import fr.arthurp.messagerie.ui.Drawing
import fr.arthurp.messagerie.ui.Icon
import fr.arthurp.messagerie.ui.Late
import fr.arthurp.messagerie.ui.TextLink
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.colors
import kotlinx.coroutines.cancel

/** Au-delà, la personne décide. */
private const val LARGEST_UNASKED = 10L * 1024 * 1024
private val Widest = 300.dp
private val Tallest = 340.dp
private val Narrowest = 112.dp

/** Lisible sur n'importe quelle image. */
val Over = Color(0xFF10174A)

/** Une photo ou une vidéo dans la discussion, à sa taille avant même d'être là. */
@Composable
fun Picture(
    session: Session,
    shelved: Shelved,
    outgoing: Outgoing?,
    /** Ce que lit une voix. */
    aloud: String,
    /** Elle est ouverte en grand : elle arrive par là. */
    viewing: Boolean,
    onOpen: () -> Unit,
    onActions: (() -> Unit)?,
    onCancel: () -> Unit,
    onBroken: () -> Unit,
) {
    val file = shelved.file
    val kind = file.kind
    val video = kind is FileKind.Video
    val (wide, high) = when (kind) {
        is FileKind.Image -> kind.width.toInt() to kind.height.toInt()
        is FileKind.Video -> kind.width.toInt() to kind.height.toInt()
        else -> 1 to 1
    }
    // Un trait de 2 000 × 20 reste assez haut pour être touché.
    val ratio = (wide.toFloat() / high).coerceIn(0.5f, 2.5f)
    val width = minOf(Widest, Tallest * ratio, wide.dp).coerceAtLeast(Narrowest)
    val side = with(LocalDensity.current) { maxOf(width, width / ratio).roundToPx() }
    val preview = remember(file.id) {
        previewOf((kind as? FileKind.Image)?.preview ?: (kind as? FileKind.Video)?.preview.orEmpty())?.asImageBitmap()
    }
    var drawn by remember(file.id) { mutableStateOf<Drawn?>(session.pictures[file.id]?.let(Drawn::Still)) }
    var tries by remember { mutableIntStateOf(0) }
    val unasked = !video && file.size <= LARGEST_UNASKED

    suspend fun draw() {
        val found = shelved.drawn(side)
        if (found is Drawn.Still) session.pictures.put(file.id, found.image)
        if (found is Drawn.Broken) onBroken() else drawn = found
    }
    LaunchedEffect(file.id, viewing, tries, session.online) {
        if (video || drawn is Drawn.Still || drawn is Drawn.Moving) return@LaunchedEffect
        draw()
        if (drawn == Drawn.Absent && unasked && outgoing == null && !viewing && shelved.load()) draw()
    }

    val label = stringResource(R.string.actions)
    Box(
        Modifier.width(width).aspectRatio(ratio).background(colors.gum).clipToBounds()
            .combinedClickable(
                role = Role.Button,
                onLongClickLabel = label.takeIf { onActions != null },
                onLongClick = onActions,
                onClickLabel = stringResource(if (video) R.string.file_play else R.string.file_open),
                onClick = onOpen,
            )
            .semantics { contentDescription = aloud },
        Alignment.Center,
    ) {
        val full = Modifier.fillMaxSize()
        when (val now = drawn) {
            is Drawn.Still -> Image(now.image.asImageBitmap(), null, full, contentScale = ContentScale.Crop)
            is Drawn.Moving -> Moving(now.image, full, ImageView.ScaleType.CENTER_CROP)
            else -> preview?.let {
                Image(it, null, full.blur(10.dp).scale(1.15f), contentScale = ContentScale.Crop, filterQuality = FilterQuality.High)
            }
        }
        val failure = shelved.failure
        when {
            outgoing != null -> if (outgoing.failure == null) {
                OnImage { Transfer(session.progress[file.id] ?: 0f, Color.White, onCancel) }
            }
            drawn is Drawn.Still || drawn is Drawn.Moving -> {}
            // Le retour du réseau la redemande aussi.
            unasked && failure != null -> OnImage {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Words(stringResource(downloadFailure(failure)), style = Type.small, color = Color.White)
                    TextLink(stringResource(R.string.retry), { tries++ }, color = Color.White)
                }
            }
            unasked -> if (shelved.arriving) Late {
                OnImage { Words(percent(session.progress[file.id] ?: 0f), style = Type.small, color = Color.White) }
            }
            else -> OnImage {
                Row(Modifier.padding(vertical = 5.dp), Arrangement.spacedBy(7.dp), Alignment.CenterVertically) {
                    Drawing(if (video) Icon.Play else Icon.Down, Color.White, 18.dp)
                    Words(LocalResources.current.sizeOf(file.size), style = Type.small, color = Color.White)
                }
            }
        }
    }
}

@Composable
private fun OnImage(content: @Composable () -> Unit) = Box(
    Modifier.padding(8.dp).background(Over, RoundedCornerShape(Corner)).padding(horizontal = 11.dp),
    Alignment.Center,
) { content() }

/** Une image animée. */
@Composable
fun Moving(image: Drawable, modifier: Modifier, scale: ImageView.ScaleType) {
    DisposableEffect(image) {
        // La personne a peut-être coupé les animations de son téléphone.
        if (ValueAnimator.areAnimatorsEnabled()) (image as? Animatable)?.start()
        onDispose { (image as? Animatable)?.stop() }
    }
    AndroidView({ ImageView(it) }, modifier) {
        it.scaleType = scale
        it.setImageDrawable(image)
        it.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
    }
}

/** Un transfert en cours, de 0 à 1. */
@Composable
fun Transfer(done: Float, color: Color, onCancel: () -> Unit) {
    val label = stringResource(R.string.file_progress)
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Words(
            percent(done),
            Modifier.semantics {
                contentDescription = label
                progressBarRangeInfo = ProgressBarRangeInfo(done, 0f..1f)
            },
            Type.small, color,
        )
        TextLink(stringResource(R.string.cancel), onCancel, color = color)
    }
}

/** « 42 % » */
fun percent(done: Float): String = "${(done * 100).toInt()}\u00A0%"

/** Pourquoi un fichier reçu n'arrive pas. */
fun downloadFailure(code: String): Int = when (code) {
    "file_gone" -> R.string.lost_file
    "invalid_file" -> R.string.damaged_file
    else -> messageFor(code)
}
