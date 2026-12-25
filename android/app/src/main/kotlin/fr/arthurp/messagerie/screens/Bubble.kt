package fr.arthurp.messagerie.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.Discussion
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.Shelved
import fr.arthurp.messagerie.Shown
import fr.arthurp.messagerie.engine.Content
import fr.arthurp.messagerie.engine.File
import fr.arthurp.messagerie.engine.FileKind
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.Outcome
import fr.arthurp.messagerie.engine.Outgoing
import fr.arthurp.messagerie.engine.Reaction
import fr.arthurp.messagerie.engine.State
import fr.arthurp.messagerie.links
import fr.arthurp.messagerie.messageFor
import fr.arthurp.messagerie.momentOf
import fr.arthurp.messagerie.shown
import fr.arthurp.messagerie.summary
import fr.arthurp.messagerie.timeOf
import fr.arthurp.messagerie.ui.Corner
import fr.arthurp.messagerie.ui.Drawing
import fr.arthurp.messagerie.ui.Icon
import fr.arthurp.messagerie.ui.Late
import fr.arthurp.messagerie.ui.LocalInk
import fr.arthurp.messagerie.ui.Problem
import fr.arthurp.messagerie.ui.TextLink
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.WithInk
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.colors
import kotlinx.coroutines.flow.first

@Composable
fun Bubble(
    session: Session,
    conversation: String,
    shown: Shown,
    discussion: Discussion,
    friend: String,
    now: Long,
    /** Le dernier d'une suite : lui seul porte l'heure. */
    last: Boolean,
    /** Le dernier de nos messages que l'ami a lu. */
    read: Boolean,
    /** Une citation vient de mener ici. */
    reached: Boolean,
    /** Sa photo est ouverte en grand. */
    viewing: Boolean,
    onView: () -> Unit,
    onActions: (() -> Unit)?,
    onFollow: (String) -> Unit,
    /** Absent : on ne peut plus réagir. */
    onReact: ((emoji: String?) -> Unit)?,
    /** Absent : on ne peut plus appeler. */
    onCall: ((video: Boolean) -> Unit)?,
    onDiscard: () -> Unit,
    onRetry: () -> Unit,
) {
    val message = shown.message
    val mine = message.fromMe
    val stuck = message.state == State.REFUSED || message.state == State.LOST || shown.outgoing?.failure != null
    val notice = message.content !is Content.Text && message.content !is Content.File
    val author = stringResource(R.string.me).takeIf { mine } ?: friend
    // Un envoi normal est trop court pour changer d'aspect deux fois.
    var waiting by remember(shown.key) { mutableStateOf(false) }
    if (message.state == State.PENDING) Late { LaunchedEffect(Unit) { waiting = true } } else waiting = false

    val colors = colors
    val filled = !stuck && !notice && !waiting
    val shape = RoundedCornerShape(Corner)
    val look = when {
        stuck -> Modifier.border(2.dp, colors.red, shape)
        waiting -> Modifier.dashed(colors.action)
        notice -> Modifier.border(2.dp, colors.line, shape)
        else -> Modifier.background(if (mine) colors.lining else colors.gum, shape)
    }
    val ink = when {
        notice -> colors.inkSoft
        filled && mine -> colors.onLining
        else -> colors.ink
    }
    Column(
        Modifier.fillMaxWidth().padding(bottom = if (last || stuck) 14.dp else 3.dp),
        horizontalAlignment = if (mine) Alignment.End else Alignment.Start,
    ) {
        Box(Modifier.fillMaxWidth(0.85f), if (mine) Alignment.TopEnd else Alignment.TopStart) {
            WithInk(ink) {
                val marked = if (reached) Modifier.border(3.dp, colors.marker, shape) else Modifier
                val label = stringResource(R.string.actions)
                val open = onActions?.let {
                    Modifier.combinedClickable(onLongClickLabel = label, onLongClick = it, onClickLabel = label, onClick = it)
                } ?: Modifier
                Column(look.then(marked).then(open).padding(13.dp, 7.dp)) {
                    message.replyTo?.let { Quote(discussion, it, friend, onFollow) }
                    val resources = LocalResources.current
                    val content = message.content
                    // Lu à voix haute avec son auteur, que seule la place montre à l'écran.
                    if (content is Content.File) {
                        val aloud = stringResource(R.string.mine, author, resources.summary(message.copy(text = "")))
                        Attachment(session, conversation, message, content.file, shown.outgoing, aloud, viewing, onView, onActions, onDiscard)
                    }
                    val written = if (content is Content.File) message.text else resources.summary(message)
                    val text = remember(written) { linked(written) }
                    if (content is Content.Call) CallLine(content, written, author, mine, onCall)
                    else if (written.isNotEmpty()) {
                        val aloud = stringResource(R.string.mine, author, written)
                        Words(text, Modifier.semantics { contentDescription = aloud })
                    }
                }
            }
        }
        if (message.reactions.isNotEmpty()) Reactions(message.reactions, friend, onReact)
        Under(shown, now, last, read, stuck, session.online, onDiscard, onRetry)
    }
}

/** Un appel passé. */
@Composable
private fun CallLine(call: Content.Call, written: String, author: String, mine: Boolean, onCall: ((video: Boolean) -> Unit)?) {
    val missed = !mine && call.outcome is Outcome.Missed
    val ink = if (missed) colors.red else LocalInk.current
    val aloud = stringResource(R.string.mine, author, written)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(14.dp), itemVerticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.semantics { contentDescription = aloud }, Arrangement.spacedBy(9.dp), Alignment.CenterVertically) {
            Drawing(if (call.video) Icon.Video else Icon.Phone, ink)
            Words(written, style = if (missed) Type.strong else Type.body, color = ink)
        }
        if (onCall != null && call.outcome !is Outcome.Answered) {
            TextLink(stringResource(R.string.call_again), { onCall(call.video) })
        }
    }
}

/** Le fichier d'un message. */
@Composable
private fun Attachment(
    session: Session,
    conversation: String,
    message: Message,
    file: File,
    outgoing: Outgoing?,
    aloud: String,
    viewing: Boolean,
    onView: () -> Unit,
    onActions: (() -> Unit)?,
    onCancel: () -> Unit,
) {
    val shelved = remember(file.id) { Shelved(session, conversation, message, file) }
    var broken by remember(file.id) { mutableStateOf(false) }
    val seen = file.kind is FileKind.Image || file.kind is FileKind.Video
    if (seen && !broken) {
        Box(Modifier.padding(vertical = 6.dp)) {
            Picture(session, shelved, outgoing, aloud, viewing, onView, onActions, onCancel) { broken = true }
        }
        return
    }
    if (file.kind is FileKind.Voice && !broken) return Voice(session, shelved, outgoing, aloud, onCancel) { broken = true }
    if (broken) {
        val told = when (file.kind) {
            is FileKind.Video -> R.string.broken_video
            is FileKind.Voice -> R.string.broken_voice
            else -> R.string.broken_image
        }
        Words(stringResource(told))
    }
    FileCard(session, shelved, outgoing, onActions, onCancel)
}

/** Les réactions, sous le message. Toucher la nôtre la retire, toucher l'autre la reprend. */
@Composable
private fun Reactions(reactions: List<Reaction>, friend: String, onReact: ((emoji: String?) -> Unit)?) {
    val me = stringResource(R.string.you)
    Row(Modifier.padding(top = 2.dp), Arrangement.spacedBy(6.dp)) {
        for ((emoji, by) in reactions.groupBy { it.emoji }) {
            val mine = by.any { it.fromMe }
            val names = by.joinToString(stringResource(R.string.and)) { if (it.fromMe) me else friend }
            val told = stringResource(R.string.mine, emoji, names)
            val shape = RoundedCornerShape(Corner)
            Box(
                Modifier.clickable(enabled = onReact != null, role = Role.Button) { onReact?.invoke(emoji.takeIf { !mine }) }
                    .clearAndSetSemantics { contentDescription = told }
                    .heightIn(min = 40.dp).padding(vertical = 3.dp)
                    .background(if (mine) colors.gum else colors.paper, shape)
                    .border(if (mine) 2.dp else 1.dp, if (mine) colors.action else colors.line, shape)
                    .padding(horizontal = 9.dp),
                Alignment.Center,
            ) { Words(if (by.size > 1) "$emoji ${by.size}" else emoji) }
        }
    }
}

/** Pour ces erreurs, le même fichier serait refusé de nouveau. */
private val HOPELESS = listOf("invalid_file", "file_too_large", "not_friends")

/** Ce qui est écrit sous un message. */
@Composable
private fun Under(
    shown: Shown,
    now: Long,
    last: Boolean,
    read: Boolean,
    stuck: Boolean,
    online: Boolean,
    onDiscard: () -> Unit,
    onRetry: () -> Unit,
) {
    val message = shown.message
    val at = message.at
    val outgoing = shown.outgoing
    val failure = outgoing?.failure
    val leaves = outgoing?.at
    if (stuck) {
        val told = when {
            failure != null -> messageFor(failure)
            message.state == State.LOST -> R.string.lost_file
            else -> R.string.refused
        }
        Problem(stringResource(told), Modifier.padding(top = 2.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
            if (failure != null && failure !in HOPELESS) TextLink(stringResource(R.string.retry), onRetry)
            TextLink(stringResource(R.string.discard), onDiscard)
        }
    } else if (leaves != null) {
        val moment = LocalResources.current.momentOf(leaves, now)
        Words(stringResource(R.string.will_leave, moment), style = Type.small, color = colors.inkSoft)
    } else if (outgoing != null) {
        if (!online) Words(stringResource(R.string.waiting), style = Type.small, color = colors.inkSoft)
    } else if (last && at == null) {
        Late {
            val told = if (shown.unsaved) R.string.saving else R.string.waiting
            Words(stringResource(told), style = Type.small, color = colors.inkSoft)
        }
    } else {
        val told = listOfNotNull(
            if (last && at != null) timeOf(at) else null,
            if (message.edited) stringResource(R.string.message_edited) else null,
            if (last && message.lasts != null) stringResource(R.string.message_vanishing) else null,
        )
        if (told.isEmpty() && !read) return
        Row(Modifier.padding(top = 2.dp), Arrangement.spacedBy(6.dp)) {
            if (told.isNotEmpty()) Words(told.joinToString(", "), style = Type.small, color = colors.inkSoft)
            if (read) {
                val style = Type.small.copy(fontWeight = Type.Strong)
                Words(stringResource(R.string.read), style = style, color = colors.inkSoft)
            }
        }
    }
}

/** Le message auquel celui-ci répond, en deux lignes. Le toucher y mène. */
@Composable
private fun Quote(discussion: Discussion, id: String, friend: String, onFollow: (String) -> Unit) {
    val message = discussion.quoted(id)
    val said = message?.let { LocalResources.current.summary(it) }
    val author = if (message?.fromMe == true) stringResource(R.string.me) else friend
    val aloud = said?.let { stringResource(R.string.message_in_reply_to, author, it) }
    val follow = Modifier.clickable(role = Role.Button) { onFollow(id) }
        .clearAndSetSemantics { contentDescription = aloud.orEmpty() }
    Excerpt(
        author.takeIf { said != null },
        // La place est prise avant de savoir : rien ne bouge ensuite.
        said ?: if (discussion.isLost(id)) stringResource(R.string.message_lost) else "",
        if (said == null) Modifier else follow,
    )
}

/** Deux lignes d'un message, à côté d'un trait. */
@Composable
fun Excerpt(author: String?, said: String, modifier: Modifier = Modifier) {
    val ink = LocalInk.current
    Column(
        Modifier.padding(top = 3.dp, bottom = 6.dp).then(modifier)
            .drawBehind { drawRect(ink, size = size.copy(width = 3.dp.toPx())) }
            .padding(start = 10.dp),
    ) {
        if (author != null) Words(author, style = Type.small.copy(fontWeight = Type.Strong))
        Words(said, style = Type.small, maxLines = 2)
    }
}

private fun linked(text: String): AnnotatedString = buildAnnotatedString {
    val style = TextLinkStyles(SpanStyle(textDecoration = TextDecoration.Underline))
    var done = 0
    for (range in links(text)) {
        append(text, done, range.first)
        val url = text.substring(range)
        withLink(LinkAnnotation.Url(url, style)) { append(url) }
        done = range.last + 1
    }
    append(text, done, text.length)
}

private fun Modifier.dashed(color: Color) = drawBehind {
    val width = 2.dp.toPx()
    val dash = PathEffect.dashPathEffect(floatArrayOf(3 * width, 2 * width))
    drawRoundRect(
        color,
        topLeft = Offset(width / 2, width / 2),
        size = Size(size.width - width, size.height - width),
        cornerRadius = CornerRadius(Corner.toPx()),
        style = Stroke(width, pathEffect = dash),
    )
}
