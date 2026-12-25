package fr.arthurp.messagerie.screens

import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.keepScreenOn
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import fr.arthurp.messagerie.Calls
import fr.arthurp.messagerie.Live
import fr.arthurp.messagerie.Media
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Screen
import fr.arthurp.messagerie.Session

import fr.arthurp.messagerie.engine.CallNow
import fr.arthurp.messagerie.engine.CallProblem
import fr.arthurp.messagerie.engine.Conversation
import fr.arthurp.messagerie.engine.Reason
import fr.arthurp.messagerie.engine.Stage
import fr.arthurp.messagerie.shownName
import fr.arthurp.messagerie.ui.Corner
import fr.arthurp.messagerie.ui.Drawing
import fr.arthurp.messagerie.ui.Icon
import fr.arthurp.messagerie.ui.IconButton
import fr.arthurp.messagerie.ui.Lined
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Portrait
import fr.arthurp.messagerie.ui.Problem
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.colors
import kotlinx.coroutines.delay
import org.webrtc.RendererCommon
import org.webrtc.SurfaceViewRenderer

/** Autour de l'image, rien ne doit distraire. */
private val AROUND = Color(0xFF080C2B)

/** Comment va l'appel. Vide quand il n'y a rien à dire. */
@Composable
private fun status(call: CallNow, name: String): String = when (call.reason) {
    Reason.DECLINED, Reason.NO_ANSWER -> stringResource(R.string.call_no_answer)
    Reason.BUSY -> stringResource(R.string.call_busy, name)
    Reason.FAILED -> stringResource(R.string.call_failed)
    Reason.LOST -> stringResource(R.string.call_lost)
    Reason.ENDED, Reason.CANCELLED, Reason.ELSEWHERE -> stringResource(R.string.call_ended)
    null -> when (call.stage) {
        Stage.CALLING -> stringResource(R.string.call_calling)
        Stage.CONNECTING -> stringResource(R.string.call_connecting)
        Stage.INTERRUPTED -> stringResource(R.string.call_interrupted)
        else -> ""
    }
}

@StringRes
private fun told(problem: CallProblem): Int = when (problem) {
    CallProblem.MICRO_REFUSED -> R.string.microphone_refused
    CallProblem.MICRO_BUSY -> R.string.microphone_busy
    CallProblem.CAMERA -> R.string.call_no_camera
}

/** La durée, comme « 1:05 ». Vide avant le début. */
@Composable
private fun time(call: CallNow): String {
    val since = call.since ?: return ""
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    if (call.stage != Stage.OVER) LaunchedEffect(since) {
        while (true) {
            now = System.currentTimeMillis()
            // Juste après le changement de seconde.
            delay(1_000 - (now - since).mod(1_000L) + 5)
        }
    }
    return clock((now - since).coerceAtLeast(0) / 1_000f)
}

/** Un appel, de « Appeler » jusqu'à la fin, au-dessus de tout le reste. */
@Composable
fun CallScreen(session: Session, call: CallNow, conversation: Conversation, onFold: (() -> Unit)? = null) {
    val calls = session.calls
    val over = call.stage == Stage.OVER
    fun fold() {
        if (over) return calls.dismiss()
        calls.folded = true
        if (session.screens.last() != Screen.Conversation(conversation.id)) session.openConversation(conversation.id)
        onFold?.invoke()
    }
    val whole = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false, dismissOnClickOutside = false)
    // « Retour » ne raccroche pas.
    Dialog(::fold, whole) {
        val window = LocalWindowInfo.current.containerDpSize
        // Un téléphone couché : les boutons à côté, pour laisser la hauteur à l'image.
        val lying = window.height < 480.dp && window.width > window.height
        val awake = if (over) Modifier else Modifier.keepScreenOn()
        if (lying) {
            Row(awake.fillMaxSize().background(colors.paper)) {
                Scene(calls, call, conversation, Modifier.weight(1f).fillMaxHeight())
                Column(
                    Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Vertical + WindowInsetsSides.End))
                        .fillMaxHeight().width(104.dp).verticalScroll(rememberScrollState()).padding(6.dp),
                    Arrangement.spacedBy(4.dp, Alignment.CenterVertically),
                ) { Controls(calls, call, ::fold) { Modifier.fillMaxWidth() } }
            }
        } else {
            Column(awake.fillMaxSize().background(colors.paper)) {
                Scene(calls, call, conversation, Modifier.weight(1f).fillMaxWidth())
                Row(
                    Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom))
                        .align(Alignment.CenterHorizontally).widthIn(max = 520.dp).fillMaxWidth().padding(8.dp, 10.dp),
                    Arrangement.spacedBy(5.dp),
                ) { Controls(calls, call, ::fold) { Modifier.weight(1f) } }
            }
        }
    }
}

@Composable
private fun Scene(calls: Calls, call: CallNow, conversation: Conversation, modifier: Modifier) {
    val pictured = call.friendCamera && call.stage == Stage.TALKING
    val media = calls.media
    Box(modifier.background(if (pictured) AROUND else colors.lining), Alignment.Center) {
        if (pictured && media != null) {
            val name = stringResource(R.string.call_image, conversation.shownName)
            Picture(media, calls.friend, name, mirrored = false, small = false)
        } else Lined(conversation.friend, Modifier.fillMaxSize())
        Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Start))) {
            Label(call, conversation.shownName, pictured)
            if (call.camera && media != null) Self(calls, call, media)
        }
    }
}

/** Le nom, comme sur l'étiquette d'un paquet. */
@Composable
private fun BoxScope.Label(call: CallNow, name: String, pictured: Boolean) {
    val shape = RoundedCornerShape(Corner)
    val align = if (pictured) TextAlign.Start else TextAlign.Center
    val place = if (pictured) Modifier.align(Alignment.TopStart).padding(12.dp, 12.dp, 148.dp, 12.dp).background(colors.paper, shape).padding(12.dp, 6.dp)
    else Modifier.align(Alignment.Center).padding(20.dp).widthIn(256.dp, 416.dp).background(colors.paper, shape).padding(28.dp, 20.dp)
    Column(
        place.verticalScroll(rememberScrollState()),
        Arrangement.spacedBy(if (pictured) 0.dp else 6.dp),
        if (pictured) Alignment.Start else Alignment.CenterHorizontally,
    ) {
        val title = if (pictured) Type.strong else Type.title
        Words(name, Modifier.semantics { heading() }, title.copy(textAlign = align))
        val status = status(call, name)
        if (status.isNotEmpty()) {
            Words(status, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, Type.body.copy(textAlign = align))
        }
        val time = time(call)
        if (time.isNotEmpty() && call.stage != Stage.OVER) {
            val style = if (pictured) Type.small else Type.body.copy(fontSize = 22.sp, fontFeatureSettings = "tnum")
            Words(time, style = style)
        }
        if (!call.friendMicro && call.stage == Stage.TALKING) {
            Words(stringResource(R.string.call_muted, name), style = Type.body.copy(textAlign = align))
        }
        call.problem?.let { Problem(stringResource(told(it))) }
    }
}

/** Notre image, dans un coin. */
@Composable
private fun BoxScope.Self(calls: Calls, call: CallNow, media: Media) {
    Column(
        Modifier.align(Alignment.TopEnd).padding(12.dp)
            .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.End)),
        Arrangement.spacedBy(6.dp),
        Alignment.End,
    ) {
        Box(Modifier.widthIn(max = 124.dp).heightIn(max = 164.dp).border(2.dp, colors.paper, RoundedCornerShape(Corner)).padding(2.dp)) {
            Picture(media, media.own, stringResource(R.string.call_self), mirrored = call.front, small = true)
        }
        // À côté : sur l'image, il cacherait le visage.
        if (media.turns) {
            Box(Modifier.background(colors.paper, RoundedCornerShape(Corner))) {
                IconButton(Icon.Turn, stringResource(R.string.call_turn), calls::switchCamera)
            }
        }
    }
}

@Composable
private fun Picture(media: Media, live: Live, name: String, mirrored: Boolean, small: Boolean) = AndroidView(
    factory = { context ->
        SurfaceViewRenderer(context).apply {
            init(media.egl.eglBaseContext, null)
            setScalingType(RendererCommon.ScalingType.SCALE_ASPECT_FIT)
            // Au-dessus de l'autre image.
            if (small) setZOrderMediaOverlay(true)
            live.showOn(this)
        }
    },
    modifier = Modifier.semantics { contentDescription = name },
    update = { it.setMirror(mirrored) },
    onRelease = {
        live.leave(it)
        it.release()
    },
)

@Composable
private fun Controls(calls: Calls, call: CallNow, onFold: () -> Unit, sized: @Composable () -> Modifier) {
    if (call.stage == Stage.OVER) return PushButton(stringResource(R.string.file_close), calls::dismiss, look = Look.Primary)
    Control(Icon.Chat, R.string.call_short_fold, stringResource(R.string.call_fold), onFold, sized())
    Control(
        Icon.Micro, R.string.call_short_micro, stringResource(if (call.micro) R.string.call_mute else R.string.call_unmute),
        calls::toggleMicro, sized(), off = !call.micro,
    )
    Control(
        Icon.Video, R.string.call_short_camera,
        stringResource(if (call.camera) R.string.call_camera_off else R.string.call_camera_on),
        calls::toggleCamera, sized(), off = !call.camera,
    )
    if (calls.sound.chooses) {
        val loud = calls.sound.loud
        Control(
            Icon.Speaker, R.string.call_short_speaker,
            stringResource(if (loud) R.string.call_speaker_off else R.string.call_speaker_on),
            { calls.sound.choose(!loud) }, sized(), off = !loud,
        )
    }
    Control(Icon.HangUp, R.string.call_hang_up, stringResource(R.string.call_hang_up), calls::hangUp, sized(), hangsUp = true)
}

@Composable
private fun Control(
    icon: Icon,
    @StringRes under: Int,
    name: String,
    onClick: () -> Unit,
    modifier: Modifier,
    /** Éteint : barré, sur un fond qui se voit. */
    off: Boolean = false,
    hangsUp: Boolean = false,
) {
    val shape = RoundedCornerShape(Corner)
    val back = if (hangsUp) colors.red else if (off) colors.gum else colors.paper
    val ink = if (hangsUp) colors.paper else colors.action
    Column(
        modifier.heightIn(min = 60.dp).background(back, shape).clickable(onClick = onClick)
            .clearAndSetSemantics {
                contentDescription = name
                role = Role.Button
                onClick {
                    onClick()
                    true
                }
            }.padding(2.dp, 7.dp),
        Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
        Alignment.CenterHorizontally,
    ) {
        Drawing(icon, ink, 23.dp, crossed = off)
        // En très grandes lettres, les mots se couperaient : le dessin suffit.
        if (LocalDensity.current.fontScale <= 1.3f) {
            val style = Type.small.copy(fontSize = 12.5.sp, fontWeight = FontWeight(650), lineHeight = 1.2.em, textAlign = TextAlign.Center)
            Words(stringResource(under), style = style, color = ink, maxLines = 1)
        }
    }
}

/** L'appel, réduit à une ligne pendant qu'on fait autre chose. */
@Composable
fun CallBar(calls: Calls, call: CallNow, conversation: Conversation) {
    val name = conversation.shownName
    val status = status(call, name)
    val time = time(call)
    val over = call.stage == Stage.OVER
    val problem = call.problem?.let { stringResource(told(it)) }
    // La phrase la plus utile.
    val told = if (over && call.since == null && problem != null) problem else status.ifEmpty { time }
    val whole = stringResource(R.string.call_with, name)
    Column(Modifier.fillMaxWidth().background(colors.gum).semantics { contentDescription = whole }) {
        Row(
            Modifier.fillMaxWidth().padding(20.dp, 4.dp),
            Arrangement.spacedBy(10.dp),
            Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Words(name, style = Type.strong)
                val aloud = if (told == time) Modifier else Modifier.semantics { liveRegion = LiveRegionMode.Polite }
                Words(told, aloud, Type.small)
            }
            if (over) PushButton(stringResource(R.string.file_close), calls::dismiss, small = true)
            else {
                PushButton(stringResource(R.string.call_open), { calls.folded = false }, small = true)
                Box(Modifier.background(colors.red, RoundedCornerShape(Corner))) {
                    IconButton(Icon.HangUp, stringResource(R.string.call_hang_up), calls::hangUp, colors.paper)
                }
            }
        }
        Box(Modifier.fillMaxWidth().size(2.dp).background(colors.action))
    }
}

/** Quelqu'un appelle. `alone` : l'écran ne montre rien d'autre, sinon un panneau au-dessus de tout. */
@Composable
fun Ringing(calls: Calls, call: CallNow, conversation: Conversation, alone: Boolean) {
    if (alone) return Caller(calls, call, conversation, Alignment.Center)
    // « Retour » ne refuse pas l'appel.
    Dialog({}, DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false, dismissOnClickOutside = false)) {
        Caller(calls, call, conversation, Alignment.TopCenter)
    }
}

@Composable
private fun Caller(calls: Calls, call: CallNow, conversation: Conversation, place: Alignment) {
    Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing).padding(12.dp), place) {
        val shape = RoundedCornerShape(Corner)
        Column(
            Modifier.widthIn(max = 416.dp).fillMaxWidth().background(colors.paper, shape).border(2.dp, colors.action, shape)
                .verticalScroll(rememberScrollState()).padding(16.dp),
            Arrangement.spacedBy(12.dp),
        ) {
            Row(Modifier.padding(bottom = 4.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
                Portrait(conversation.friend)
                val told = if (call.video) R.string.call_incoming_video else R.string.call_incoming
                Words(
                    stringResource(told, conversation.shownName),
                    Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Assertive },
                    Type.section,
                )
            }
            call.problem?.takeIf { it != CallProblem.CAMERA }?.let { Problem(stringResource(told(it))) }
            val icon = if (call.video) Icon.Video else Icon.Phone
            PushButton(stringResource(R.string.call_answer), { calls.answer(call.video) }, look = Look.Primary, icon = icon)
            if (call.video) PushButton(stringResource(R.string.call_without_camera), { calls.answer(false) })
            PushButton(stringResource(R.string.call_decline), calls::decline, look = Look.Danger, icon = Icon.HangUp)
        }
    }
}
