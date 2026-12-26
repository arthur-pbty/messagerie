package fr.arthurp.messagerie.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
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
import fr.arthurp.messagerie.Writing
import fr.arthurp.messagerie.dayOf
import fr.arthurp.messagerie.durationOf
import fr.arthurp.messagerie.engine.Content
import fr.arthurp.messagerie.engine.Conversation
import fr.arthurp.messagerie.engine.Engine
import fr.arthurp.messagerie.engine.Friendship
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.Outgoing
import fr.arthurp.messagerie.engine.What
import fr.arthurp.messagerie.friends
import fr.arthurp.messagerie.isAmbiguous
import fr.arthurp.messagerie.messageFor
import fr.arthurp.messagerie.shown
import fr.arthurp.messagerie.shownName
import fr.arthurp.messagerie.summary
import fr.arthurp.messagerie.ui.Back
import fr.arthurp.messagerie.ui.Icon
import fr.arthurp.messagerie.ui.IconButton
import fr.arthurp.messagerie.ui.Late
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Problem
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.Soft
import fr.arthurp.messagerie.ui.TextLink
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.colors
import fr.arthurp.messagerie.ui.rememberNow
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/** Deux messages aussi proches n'ont qu'une heure pour deux. */
private const val TOGETHER_SECONDS = 5 * 60

/** À ce nombre de messages du haut, les plus anciens arrivent. */
private const val AHEAD = 15

/** Le temps qu'on entoure le message trouvé, en millisecondes. */
private const val REACHED_SHOWN = 1_500L

@Composable
fun Conversation(session: Session, conversation: Conversation) {
    val id = conversation.id
    val discussion = remember(id) {
        Discussion(
            id, session.scope,
            kept = { session.ask { kept(id) } },
            find = { messages -> session.ask { find(id, messages) } },
        ) { before -> session.ask { messages(id, before) } }
    }
    DisposableEffect(discussion) {
        val stop = session.listen(discussion)
        discussion.load()
        onDispose {
            stop()
            session.silence()
        }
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
    val shown = visible && !session.calls.covers
    LaunchedEffect(shown, session.online, read, conversation) {
        if (shown && session.online && read && conversation.unread > 0u) session.attempt { markRead(id) }
    }

    val resources = LocalResources.current
    // Un message commencé survit à un tour ailleurs dans l'app, et à sa fermeture par Android.
    val writing = rememberSaveable(id, saver = Writing.saver(session.drafts[id])) { session.drafts[id] ?: Writing() }
    session.drafts[id] = writing
    LaunchedEffect(writing.replyTo) { discussion.answers(writing.replyTo) }
    var editing by remember { mutableStateOf<Editing?>(null) }
    var asked by remember { mutableIntStateOf(0) }
    var failure by remember { mutableStateOf<String?>(null) }
    var chosen by remember { mutableStateOf<String?>(null) }
    /** La clé de la photo ou de la vidéo en grand : elle reste la même quand l'envoi aboutit. */
    var viewed by rememberSaveable { mutableStateOf<String?>(null) }

    /** Ce changement est déjà à l'écran. S'il échoue, il se défait. */
    fun change(message: Message, what: What, save: suspend Engine.() -> Unit) {
        failure = null
        session.scope.launch {
            val error = session.attempt { discussion.change(message.id, what) { save() } }
            failure = error?.let { resources.getString(messageFor(it)) }
        }
    }

    Column(Modifier.fillMaxSize()) {
        Header(session, conversation)
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.line))
        Messages(
            session, conversation, discussion,
            viewed = viewed,
            onView = { viewed = it.key },
            onActions = { chosen = it.id },
            onReact = { message, emoji -> change(message, What.Reaction(emoji)) { react(id, message.id, emoji) } },
            onCancel = {
                session.scope.launch {
                    var stopped = false
                    session.attempt { stopped = cancel(it.id) }
                    // Trop tard, il est parti : le rendre le ferait envoyer deux fois.
                    if (stopped) writing.giveBack(it.text)
                }
            },
            modifier = Modifier.weight(1f),
        )
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.line))
        Box(Modifier.fillMaxWidth(), Alignment.Center) {
            Box(Modifier.widthIn(max = 776.dp).fillMaxWidth().padding(16.dp, 10.dp)) {
                Column {
                    failure?.let { Problem(it, Modifier.padding(bottom = 8.dp)) }
                    val scheduled = conversation.scheduled.toInt()
                    if (scheduled > 0) {
                        TextLink(
                            pluralStringResource(R.plurals.scheduled, scheduled, scheduled),
                            { session.go(Screen.Scheduled(id)) },
                        )
                    }
                    val lasts = conversation.lasts
                    if (conversation.friends && lasts != null) {
                        Soft(
                            stringResource(R.string.vanishing, resources.durationOf(lasts.toInt())),
                            Modifier.padding(bottom = 8.dp),
                        )
                    }
                    when (conversation.friendship) {
                        Friendship.FRIENDS -> Composer(
                            session, conversation, discussion, writing, editing, asked,
                            onStopEditing = { editing = null },
                            onRetryEditing = { editing = it },
                            onFailure = { failure = it },
                        )
                        Friendship.REMOVED -> Words(stringResource(R.string.removed))
                        Friendship.DELETED -> Words(stringResource(R.string.deleted_account))
                    }
                }
            }
        }
    }

    val leaving = session.leaving.filter { it.conversation == id }.map(Outgoing::shown)
    (discussion.messages + leaving).find { it.key == viewed }?.message?.let { message ->
        // Supprimée entre-temps, elle se ferme.
        (message.content as? Content.File)?.let { Viewer(session, id, message, it.file) { viewed = null } }
    }

    val message = discussion.messages.find { it.message.id == chosen }?.message ?: return
    MessageActions(
        message, conversation.shownName, conversation.friends, session.scope,
        Deeds(
            react = { emoji -> change(message, What.Reaction(emoji)) { react(id, message.id, emoji) } },
            reply = {
                editing = null
                writing.replyTo = message.id
                asked++
            },
            edit = {
                editing = Editing(message)
                asked++
            },
            deleteForAll = { change(message, What.Deleted) { deleteForAll(id, message.id) } },
            deleteForMe = {
                session.attempt {
                    deleteForMe(id, message.id)
                    discussion.forget(message.id)
                }
            },
        ),
        onClose = { chosen = null },
    )
}

private val KINDS = listOf(Triple(Icon.Phone, R.string.call_audio, false), Triple(Icon.Video, R.string.call_video, true))

@Composable
private fun Header(session: Session, conversation: Conversation) {
    Row(
        Modifier.fillMaxWidth().padding(20.dp, 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Back(session::back)
        Column(Modifier.weight(1f)) {
            // Le nom entier est dans la fiche.
            Words(conversation.shownName, Modifier.semantics { heading() }, Type.bar, maxLines = 2)
            when {
                !session.online -> Late { Soft(stringResource(R.string.offline)) }
                conversation.id in session.typing -> Soft(stringResource(R.string.typing))
                conversation.isAmbiguous(session.conversations) -> Soft(conversation.friend)
            }
        }
        if (conversation.friends) {
            for ((icon, name, video) in KINDS) {
                IconButton(icon, stringResource(name), { session.calls.start(conversation.id, video) }, enabled = !session.calls.busy)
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
    viewed: String?,
    onView: (Shown) -> Unit,
    onActions: (Message) -> Unit,
    onReact: (Message, emoji: String?) -> Unit,
    onCancel: (Outgoing) -> Unit,
    modifier: Modifier,
) {
    val list = rememberLazyListState()
    val near = NearDays(stringResource(R.string.today), stringResource(R.string.yesterday_title))
    val now = rememberNow()
    val leaving = session.leaving
    val settled = discussion.messages
    val messages = remember(settled, leaving) {
        settled + leaving.filter { it.conversation == conversation.id }.map(Outgoing::shown)
    }
    // Du plus récent au plus ancien : la liste tient au bas de l'écran.
    val rows = remember(messages, now, near.today) { rows(messages, now, near).asReversed() }
    val read = remember(messages, conversation.friendRead) {
        val seen = conversation.friendRead ?: return@remember null
        messages.lastOrNull { (one) -> one.fromMe && one.seq.let { it != null && it <= seen } }?.key
    }

    val away by remember { derivedStateOf { list.firstVisibleItemIndex > 1 } }
    var arrived by remember { mutableStateOf(false) }
    if (!away) arrived = false
    // Un message reçu passe avant ceux qui sont en train de partir.
    val newest = if (messages.lastOrNull()?.unsaved == true) messages.last() else settled.lastOrNull() ?: messages.lastOrNull()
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

    /** Le message où mène une citation, le temps d'y aller, puis de le montrer. */
    var target by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(target) {
        val wanted = target ?: return@LaunchedEffect
        val index = snapshotFlow { rows.indexOfFirst { it.shown.message.id == wanted } }.first { it >= 0 }
        list.scrollToItem(index, -list.layoutInfo.viewportSize.height / 3)
        delay(REACHED_SHOWN)
        target = null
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
                    val message = row.shown.message
                    Bubble(
                        session, conversation.id, row.shown, discussion, conversation.shownName, now,
                        last = row.last,
                        read = row.shown.key == read,
                        reached = message.id == target,
                        viewing = row.shown.key == viewed,
                        onView = { onView(row.shown) },
                        // Le serveur ne l'a pas encore : il n'y a rien à en faire.
                        onActions = { onActions(message) }.takeIf { message.seq != null },
                        onFollow = { quoted ->
                            session.scope.launch { if (discussion.reach(quoted)) target = quoted }
                        },
                        onReact = { emoji: String? -> onReact(message, emoji) }.takeIf { conversation.friends },
                        onCall = { video: Boolean -> session.calls.start(conversation.id, video) }.takeIf { conversation.friends },
                        onDiscard = {
                            val outgoing = row.shown.outgoing
                            if (outgoing != null) onCancel(outgoing)
                            else session.scope.launch {
                                if (session.attempt { discard(conversation.id, message.id) } == null) discussion.forget(message.id)
                            }
                        },
                        onRetry = { session.scope.launch { session.attempt { retry(message.id) } } },
                    )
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
