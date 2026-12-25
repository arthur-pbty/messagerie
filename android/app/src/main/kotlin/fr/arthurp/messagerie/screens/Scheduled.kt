package fr.arthurp.messagerie.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.capitalized
import fr.arthurp.messagerie.engine.Content
import fr.arthurp.messagerie.engine.Conversation
import fr.arthurp.messagerie.engine.Draft
import fr.arthurp.messagerie.engine.Failure
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.News
import fr.arthurp.messagerie.engine.Posted
import fr.arthurp.messagerie.engine.State
import fr.arthurp.messagerie.friends
import fr.arthurp.messagerie.messageFor
import fr.arthurp.messagerie.momentOf
import fr.arthurp.messagerie.shownName
import fr.arthurp.messagerie.summary
import fr.arthurp.messagerie.ui.Confirm
import fr.arthurp.messagerie.ui.Corner
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Page
import fr.arthurp.messagerie.ui.Problem
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.Soft
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.colors
import fr.arthurp.messagerie.ui.rememberNow
import kotlinx.coroutines.launch

/** Les messages programmés d'une discussion. */
@Composable
fun Scheduled(session: Session, conversation: Conversation) = Page(stringResource(R.string.scheduled), session::back) {
    val id = conversation.id
    val resources = LocalResources.current
    val now = rememberNow()
    // `null` tant que rien n'a été lu.
    var messages by remember { mutableStateOf<List<Message>?>(null) }
    var failure by remember { mutableStateOf<String?>(null) }
    /** Ce qui vient d'arriver à un message. */
    var notice by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var editing by remember { mutableStateOf<Message?>(null) }
    var readings by remember { mutableIntStateOf(0) }

    DisposableEffect(id) {
        val stop = session.listen(object : Session.Ear {
            override fun heard(news: News) {
                if (id in news.reload) readings++
            }

            override fun posted(posted: Posted) = Unit
        })
        onDispose(stop)
    }
    LaunchedEffect(id, conversation.scheduled, session.online, readings) {
        try {
            messages = session.ask { scheduled(id) }
            failure = null
        } catch (refused: Failure.Refused) {
            var here = emptyList<Message>()
            session.attempt { here = scheduledHere(id) }
            val known = here.map { it.id }
            messages = (messages.orEmpty().filter { it.id !in known } + here).sortedBy { it.at }
            failure = refused.code
        }
    }

    // Ce que le serveur a accepté se voit tout de suite, sans attendre de relire.
    fun settle(message: Message, told: Int) {
        notice = resources.getString(told)
        messages = messages?.filter { it.id != message.id }
        readings++
    }

    /** Il n'est plus dans la liste : parti, ou supprimé ailleurs. */
    suspend fun gone(message: Message) {
        var sent = false
        session.attempt { sent = find(id, listOf(message.id)).isNotEmpty() }
        settle(message, if (sent) R.string.too_late else R.string.removed_elsewhere)
    }

    /** Rend le code de l'erreur, s'il y en a une. Sans heure, il part tout de suite. */
    suspend fun change(message: Message, written: String, at: Long?): String? {
        notice = null
        val file = (message.content as? Content.File)?.file
        val error = session.attempt { reschedule(id, message.id, Draft(written, file, message.replyTo, at)) }
        when {
            error == "message_gone" -> gone(message)
            error != null -> return error
            at == null -> settle(message, R.string.sent)
            else -> {
                notice = resources.getString(R.string.leaves_at, resources.momentOf(at, now))
                readings++
            }
        }
        return null
    }

    fun sendNow(message: Message) {
        if (busy) return
        busy = true
        failure = null
        session.scope.launch {
            failure = change(message, message.text, null)
            busy = false
        }
    }

    suspend fun remove(message: Message): String? {
        notice = null
        val error = session.attempt { unschedule(id, message.id) }
        when (error) {
            null -> settle(message, R.string.message_removed)
            "message_gone" -> gone(message)
            else -> return error
        }
        return null
    }

    Soft(stringResource(R.string.scheduled_to, conversation.shownName))
    notice?.let {
        Words(it, Modifier.padding(top = 12.dp).semantics { liveRegion = LiveRegionMode.Polite }, Type.strong)
    }
    failure?.let {
        Problem(stringResource(messageFor(it)), Modifier.padding(top = 12.dp))
        PushButton(stringResource(R.string.retry), { readings++ }, small = true)
    }
    val all = messages
    if (all?.isEmpty() == true && failure == null) {
        Words(stringResource(R.string.scheduled_empty), Modifier.padding(top = 16.dp))
    }
    all?.forEach { message -> key(message.id) {
        One(
            message, now, conversation.friends,
            onEdit = { editing = message },
            onSend = { sendNow(message) },
        ) {
            Confirm(
                session.scope,
                button = stringResource(R.string.delete),
                title = stringResource(R.string.unschedule_title),
                text = stringResource(R.string.unschedule_text),
                cancel = stringResource(R.string.keep),
                action = stringResource(R.string.delete),
                look = Look.Danger,
                small = true,
            ) { remove(message) }
        }
    } }
    editing?.let { message ->
        Schedule(session.scope, message, { editing = null }) { at, written ->
            change(message, written, at)?.let { resources.getString(messageFor(it)) }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun One(
    message: Message,
    now: Long,
    friends: Boolean,
    onEdit: () -> Unit,
    onSend: () -> Unit,
    remove: @Composable () -> Unit,
) = Column(Modifier.padding(top = 28.dp)) {
    val resources = LocalResources.current
    Words(resources.momentOf(message.at ?: now, now).capitalized(), Modifier.semantics { heading() }, Type.section)
    Words(
        resources.summary(message),
        Modifier.padding(vertical = 8.dp).background(colors.gum, RoundedCornerShape(Corner)).padding(13.dp, 7.dp),
    )
    val problem = when (message.state) {
        State.MISSED -> R.string.schedule_missed
        State.REFUSED -> R.string.schedule_refused
        State.LOST -> R.string.lost_file
        else -> null
    }
    if (problem != null) Problem(stringResource(problem))
    else if (message.state == State.PENDING) Soft(stringResource(R.string.schedule_pending))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        if (friends && message.state != State.LOST) {
            PushButton(stringResource(R.string.edit), onEdit, small = true)
            PushButton(stringResource(R.string.send_now), onSend, small = true)
        }
        remove()
    }
}
