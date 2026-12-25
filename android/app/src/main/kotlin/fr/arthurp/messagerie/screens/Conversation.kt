package fr.arthurp.messagerie.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.insert
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.currentStateAsState
import fr.arthurp.messagerie.Discussion
import fr.arthurp.messagerie.NearDays
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Screen
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.Shown
import fr.arthurp.messagerie.dayOf
import fr.arthurp.messagerie.engine.Content
import fr.arthurp.messagerie.engine.Conversation
import fr.arthurp.messagerie.engine.Friendship
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.State
import fr.arthurp.messagerie.friends
import fr.arthurp.messagerie.isAmbiguous
import fr.arthurp.messagerie.links
import fr.arthurp.messagerie.messageFor
import fr.arthurp.messagerie.shownName
import fr.arthurp.messagerie.summary
import fr.arthurp.messagerie.timeOf
import fr.arthurp.messagerie.ui.Back
import fr.arthurp.messagerie.ui.Corner
import fr.arthurp.messagerie.ui.Late
import fr.arthurp.messagerie.ui.LocalInk
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Problem
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.Soft
import fr.arthurp.messagerie.ui.TextLink
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.WithInk
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.colors
import fr.arthurp.messagerie.ui.rememberNow
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch

/** Deux messages aussi proches n'ont qu'une heure pour deux. */
private const val TOGETHER_SECONDS = 5 * 60

/** À ce nombre de messages du haut, les plus anciens arrivent. */
private const val AHEAD = 15

@Composable
fun Conversation(session: Session, conversation: Conversation) {
    val id = conversation.id
    val discussion = remember(id) {
        Discussion(id, session.scope, { session.kept(id) }) { before -> session.messages(id, before) }
    }
    DisposableEffect(discussion) {
        val stop = session.listen(discussion::heard)
        discussion.load()
        onDispose(stop)
    }
    // Une lecture ratée faute de réseau reprend avec lui.
    LaunchedEffect(session.online) {
        if (session.online && discussion.failure != null) discussion.retry()
    }
    val state by LocalLifecycleOwner.current.lifecycle.currentStateAsState()
    // Un écran qui s'en va reste affiché un instant : ce qui arrive alors n'est pas lu.
    val visible = state.isAtLeast(Lifecycle.State.RESUMED) && session.screens.last() == Screen.Conversation(id)
    val read = !discussion.loading && discussion.failure == null
    // La discussion entière : tant que l'appareil n'a pas tout reçu, c'est à redire.
    LaunchedEffect(visible, session.online, read, conversation) {
        if (visible && session.online && read && conversation.unread > 0u) session.attempt { markRead(id) }
    }

    Column(Modifier.fillMaxSize()) {
        Header(session, conversation)
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.line))
        Messages(session, conversation, discussion, Modifier.weight(1f))
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.line))
        Box(Modifier.fillMaxWidth(), Alignment.Center) {
            Box(Modifier.widthIn(max = 776.dp).fillMaxWidth().padding(16.dp, 10.dp)) {
                when (conversation.friendship) {
                    Friendship.FRIENDS -> Composer(session, conversation, discussion)
                    Friendship.REMOVED -> Words(stringResource(R.string.removed))
                    Friendship.DELETED -> Words(stringResource(R.string.deleted_account))
                }
            }
        }
    }
}

@Composable
private fun Header(session: Session, conversation: Conversation) {
    Row(
        Modifier.fillMaxWidth().padding(20.dp, 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Back(session::back)
        Column(Modifier.weight(1f)) {
            Words(conversation.shownName, Modifier.semantics { heading() }, Type.bar)
            when {
                !session.online -> Late { Soft(stringResource(R.string.offline)) }
                conversation.id in session.typing -> Soft(stringResource(R.string.typing))
                conversation.isAmbiguous(session.conversations) -> Soft(conversation.friend)
            }
        }
        TextLink(
            stringResource(R.string.card),
            { session.go(Screen.Friend(conversation.id)) },
            Modifier.padding(start = 12.dp),
        )
    }
}

private class Line(val shown: Shown, val day: String?, val last: Boolean)

private fun rows(messages: List<Shown>, now: Long, near: NearDays): List<Line> {
    val at = { shown: Shown -> shown.message.at ?: now }
    val day = { shown: Shown -> dayOf(at(shown), now, near) }
    return messages.mapIndexed { index, shown ->
        val before = messages.getOrNull(index - 1)
        val next = messages.getOrNull(index + 1)
        val together = next != null && shown.message.fromMe == next.message.fromMe &&
            shown.message.state == next.message.state && day(shown) == day(next) &&
            at(next) - at(shown) < TOGETHER_SECONDS
        Line(shown, day(shown).takeIf { before == null || day(before) != it }, !together)
    }
}

@Composable
private fun Messages(
    session: Session,
    conversation: Conversation,
    discussion: Discussion,
    modifier: Modifier,
) {
    val list = rememberLazyListState()
    val near = NearDays(stringResource(R.string.today), stringResource(R.string.yesterday_title))
    val now = rememberNow()
    val messages = discussion.messages
    // Du plus récent au plus ancien : la liste tient au bas de l'écran.
    val rows = remember(messages, now, near.today) { rows(messages, now, near).asReversed() }
    val quoted = remember(messages) { messages.associate { it.message.id to it.message } }
    val read = remember(messages, conversation.friendRead) {
        val seen = conversation.friendRead ?: return@remember null
        messages.lastOrNull { (one) -> one.fromMe && one.seq.let { it != null && it <= seen } }?.key
    }

    val away by remember { derivedStateOf { list.firstVisibleItemIndex > 1 } }
    var arrived by remember { mutableStateOf(false) }
    if (!away) arrived = false
    val newest = messages.lastOrNull()
    var latest by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(newest?.key) {
        if (newest == null) return@LaunchedEffect
        // En bas, ou en train d'écrire : on suit. Plus haut, rien ne bouge. La liste garde
        // sa place quand plusieurs messages arrivent : on compte depuis le dernier d'avant.
        val place = { key: Any? -> rows.indexOfFirst { it.shown.key == key } }
        val below = place(list.layoutInfo.visibleItemsInfo.firstOrNull()?.key) - place(latest)
        if (latest == null || below <= 1 || newest.unsaved) list.requestScrollToItem(0)
        else arrived = true
        latest = newest.key
    }
    LaunchedEffect(list, discussion) {
        snapshotFlow {
            val last = list.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0
            discussion.more && !discussion.loading && discussion.failure == null && last >= list.layoutInfo.totalItemsCount - AHEAD
        }.collect { if (it) discussion.older() }
    }

    Box(modifier.fillMaxWidth(), Alignment.TopCenter) {
        Announced(newest?.message, conversation.shownName)
        val label = stringResource(R.string.messages)
        LazyColumn(
            Modifier.widthIn(max = 776.dp).fillMaxSize().semantics { contentDescription = label },
            list,
            reverseLayout = true,
            contentPadding = PaddingValues(20.dp, 12.dp),
        ) {
            itemsIndexed(rows, { _, row -> row.shown.key }) { _, row ->
                Column {
                    row.day?.let {
                        Words(
                            it,
                            Modifier.fillMaxWidth().padding(top = 18.dp, bottom = 12.dp).semantics { heading() },
                            Type.soft.copy(textAlign = TextAlign.Center, fontWeight = Type.Strong),
                            colors.inkSoft,
                        )
                    }
                    Bubble(
                        row.shown, row.last, row.shown.key == read, conversation.shownName,
                        reply = row.shown.message.replyTo?.let { quoted[it] },
                    ) {
                        session.scope.launch {
                            val gone = row.shown.message.id
                            if (session.attempt { discard(conversation.id, gone) } == null) discussion.forget(gone)
                        }
                    }
                }
            }
            val failure = discussion.failure
            // Sans réseau, le haut de l'écran le dit déjà.
            if (failure != null && (session.online || messages.isEmpty())) {
                item("failure") {
                    Column(Modifier.padding(bottom = 12.dp)) {
                        Problem(stringResource(messageFor(failure)))
                        PushButton(stringResource(R.string.retry), discussion::retry, small = true)
                    }
                }
            } else if (!discussion.loading && messages.isEmpty() && conversation.friends) {
                item("empty") { Words(stringResource(R.string.conversation_empty)) }
            }
        }
        if (away) {
            val scope = rememberCoroutineScope()
            PushButton(
                stringResource(if (arrived) R.string.arrived else R.string.down),
                { scope.launch { list.scrollToItem(0) } },
                Modifier.align(Alignment.BottomCenter).padding(bottom = 8.dp),
                look = if (arrived) Look.Primary else Look.Plain,
                small = true,
            )
        }
    }
}

/** Lit à voix haute ce que l'ami vient d'écrire, pour qui ne voit pas l'écran. */
@Composable
private fun Announced(newest: Message?, friend: String) {
    val opened = remember { System.currentTimeMillis() / 1_000 }
    val new = newest?.takeIf { !it.fromMe && (it.at ?: 0) >= opened } ?: return
    val told = stringResource(R.string.mine, friend, LocalResources.current.summary(new))
    Box(
        Modifier.size(1.dp).semantics {
            liveRegion = LiveRegionMode.Polite
            contentDescription = told
        },
    )
}

@Composable
private fun Bubble(
    shown: Shown,
    last: Boolean,
    read: Boolean,
    friend: String,
    reply: Message?,
    onDiscard: () -> Unit,
) {
    val message = shown.message
    val mine = message.fromMe
    val stuck = message.state == State.REFUSED || message.state == State.LOST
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
                Column(look.padding(13.dp, 7.dp)) {
                    if (message.replyTo != null) Quote(reply, friend)
                    val said = LocalResources.current.summary(message)
                    val text = remember(said) { linked(said) }
                    // Lu à voix haute avec son auteur, que seule la place montre à l'écran.
                    val aloud = stringResource(R.string.mine, author, said)
                    SelectionContainer { Words(text, Modifier.semantics { contentDescription = aloud }) }
                }
            }
        }
        if (message.reactions.isNotEmpty()) {
            Words(message.reactions.joinToString(" ") { it.emoji }, Modifier.padding(top = 2.dp))
        }
        Under(shown, last, read, stuck, onDiscard)
    }
}

/** Ce qui est écrit sous un message. */
@Composable
private fun Under(shown: Shown, last: Boolean, read: Boolean, stuck: Boolean, onDiscard: () -> Unit) {
    val message = shown.message
    val at = message.at
    if (stuck) {
        Problem(
            stringResource(if (message.state == State.LOST) R.string.lost_file else R.string.refused),
            Modifier.padding(top = 2.dp),
        )
        TextLink(stringResource(R.string.discard), onDiscard)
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

/** Le message auquel celui-ci répond, en deux lignes. */
@Composable
private fun Quote(message: Message?, friend: String) {
    val ink = LocalInk.current
    val lost = stringResource(R.string.message_lost)
    val author = if (message?.fromMe == true) stringResource(R.string.me) else friend
    val said = message?.let { LocalResources.current.summary(it) }
    val aloud = said?.let { stringResource(R.string.message_in_reply_to, author, it) } ?: lost
    Column(
        Modifier.padding(top = 3.dp, bottom = 6.dp).clearAndSetSemantics { contentDescription = aloud }
            .drawBehind { drawRect(ink, size = size.copy(width = 3.dp.toPx())) }
            .padding(start = 10.dp),
    ) {
        if (said == null) {
            Words(lost, style = Type.small)
        } else {
            Words(author, style = Type.small.copy(fontWeight = Type.Strong))
            Words(said, style = Type.small, maxLines = 2)
        }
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

@Composable
private fun Composer(session: Session, conversation: Conversation, discussion: Discussion) {
    val id = conversation.id
    // Un message commencé survit à un tour ailleurs dans l'app, et à sa fermeture par Android.
    val text = rememberSaveable(id, saver = TextFieldState.Saver) { session.drafts[id] ?: TextFieldState() }
    session.drafts[id] = text
    var failure by remember { mutableStateOf<String?>(null) }
    val interactions = remember { MutableInteractionSource() }
    val focused by interactions.collectIsFocusedAsState()
    val label = stringResource(R.string.write)
    val colors = colors
    // L'ami le voit seulement si chacun montre à l'autre quand il lit et écrit.
    val tells = conversation.friendRead != null
    LaunchedEffect(text, tells) {
        snapshotFlow { text.text.toString() }.drop(1).collect { if (tells && it.isNotBlank()) session.wrote(id) }
    }

    fun send() {
        val written = text.text.toString()
        if (written.isBlank()) return
        failure = null
        text.clearText()
        session.sent(id)
        session.scope.launch {
            failure = session.attempt { discussion.send(written) { send(id, written, null) } }
            // Refusé : ce qui était écrit revient, devant la suite.
            if (failure != null) {
                val draft = session.drafts.getOrPut(id) { TextFieldState() }
                draft.edit { insert(0, if (length == 0) written else "$written\n") }
            }
        }
    }

    Column {
        failure?.let { Problem(stringResource(messageFor(it)), Modifier.padding(bottom = 8.dp)) }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.Bottom) {
            BasicTextField(
                text,
                Modifier.weight(1f).semantics { contentDescription = label },
                textStyle = Type.body.copy(color = colors.ink),
                cursorBrush = SolidColor(colors.action),
                interactionSource = interactions,
                lineLimits = TextFieldLineLimits.MultiLine(maxHeightInLines = 6),
                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                decorator = { field ->
                    Box(
                        Modifier.heightIn(min = 48.dp)
                            .border(
                                if (focused) 3.dp else 2.dp,
                                if (focused) colors.action else colors.line,
                                RoundedCornerShape(Corner),
                            )
                            .padding(13.dp, 10.dp),
                        Alignment.CenterStart,
                    ) {
                        if (text.text.isEmpty()) Words(label, Modifier.clearAndSetSemantics {}, color = colors.inkSoft)
                        field()
                    }
                },
            )
            PushButton(stringResource(R.string.send), ::send, look = Look.Primary, small = true, enabled = text.text.isNotBlank())
        }
    }
}
