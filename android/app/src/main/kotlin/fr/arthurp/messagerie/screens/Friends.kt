package fr.arthurp.messagerie.screens

import android.content.Intent
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.BuildConfig
import fr.arthurp.messagerie.Invitation
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.engine.Conversation
import fr.arthurp.messagerie.engine.qr
import fr.arthurp.messagerie.friends
import fr.arthurp.messagerie.isGone
import fr.arthurp.messagerie.messageFor
import fr.arthurp.messagerie.remaining
import fr.arthurp.messagerie.shownName
import fr.arthurp.messagerie.ui.Actions
import fr.arthurp.messagerie.ui.Confirm
import fr.arthurp.messagerie.ui.CopyButton
import fr.arthurp.messagerie.ui.DAY
import fr.arthurp.messagerie.ui.Duration
import fr.arthurp.messagerie.ui.Entry
import fr.arthurp.messagerie.ui.Field
import fr.arthurp.messagerie.ui.HOUR
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Page
import fr.arthurp.messagerie.ui.Problem
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.Section
import fr.arthurp.messagerie.ui.Soft
import fr.arthurp.messagerie.ui.Submit
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.rememberForm
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private class Link(val url: String, val until: Long) {
    val squares = qr(url)
}

@Composable
fun AddFriend(session: Session) = Page(stringResource(R.string.add), session::back) {
    var link by remember { mutableStateOf<Link?>(null) }
    var failure by remember { mutableStateOf<String?>(null) }
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    // Les amis d'avant ce lien. Avant de les connaître, un ancien passerait pour nouveau.
    var known by remember { mutableStateOf<List<String>?>(null) }
    val scope = rememberCoroutineScope()
    val create: () -> Unit = {
        link = null
        scope.launch {
            failure = session.attempt {
                val made = invite()
                known = known ?: session.conversations.filter { it.friends }.map { it.id }
                now = System.currentTimeMillis()
                link = Link("${BuildConfig.SERVER}/#ami/${made.secret}", now + 1_000 * made.expiresIn)
            }
        }
    }
    LaunchedEffect(Unit) {
        create()
        while (true) {
            delay(1_000)
            now = System.currentTimeMillis()
        }
    }
    // Quand le lien sert, un nouvel ami arrive : autant ouvrir sa discussion.
    val arrived = known?.let { before -> session.conversations.find { it.friends && it.id !in before } }
    LaunchedEffect(arrived?.id) { arrived?.let { session.openConversation(it.id) } }

    val made = link
    val problem = failure
    when {
        problem != null -> {
            Problem(stringResource(messageFor(problem)), Modifier.padding(bottom = 16.dp))
            PushButton(stringResource(R.string.retry), create, look = Look.Primary)
        }
        made == null -> Soft(stringResource(R.string.add_busy))
        made.until <= now -> {
            Words(stringResource(R.string.add_expired), Modifier.padding(bottom = 16.dp))
            PushButton(stringResource(R.string.add_again), create, look = Look.Primary)
        }
        else -> Ready(made, ((made.until - now + 999) / 1_000).toInt())
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ColumnScope.Ready(link: Link, seconds: Int) {
    val context = LocalContext.current
    val message = stringResource(R.string.add_to_share, link.url)
    Words(stringResource(R.string.add_use))
    Field(stringResource(R.string.add_link), remember(link) { TextFieldState(link.url) }, readOnly = true)
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        PushButton(
            stringResource(R.string.add_share),
            {
                val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, message)
                context.startActivity(Intent.createChooser(send, null))
            },
            look = Look.Primary,
            small = true,
        )
        CopyButton(link.url)
        Soft(LocalResources.current.remaining(seconds))
    }
    Words(stringResource(R.string.add_scan), Modifier.padding(top = 24.dp, bottom = 16.dp))
    QrCode(link.squares, stringResource(R.string.add_qr), Modifier.align(Alignment.CenterHorizontally))
}

/** Toujours foncé sur blanc : beaucoup de téléphones ne lisent pas l'inverse. */
@Composable
private fun QrCode(squares: List<List<Boolean>>, label: String, modifier: Modifier) {
    Canvas(
        modifier.widthIn(max = 260.dp).fillMaxWidth().aspectRatio(1f).background(Color.White)
            .semantics { contentDescription = label },
    ) {
        // Le blanc demandé autour, sans quoi un téléphone ne le reconnaît pas.
        val margin = 4
        val side = (size.width / (squares.size + 2 * margin)).toInt().toFloat()
        val start = (size.width - side * squares.size) / 2
        squares.forEachIndexed { y, row ->
            row.forEachIndexed { x, black ->
                if (black) {
                    drawRect(Color(0xFF161E5C), Offset(start + x * side, start + y * side), Size(side, side))
                }
            }
        }
    }
}

@Composable
fun Invited(session: Session) {
    when (val invitation = session.invitation) {
        // L'écran s'en va.
        null -> {}
        is Invitation.Opening -> Page(stringResource(R.string.invited_opening)) {}
        is Invitation.Open -> Page(stringResource(R.string.invited_title, invitation.from.name)) {
            val from = invitation.from
            if (session.account == null) Words(stringResource(R.string.invited_sign_up_first))
            Soft(stringResource(R.string.invited_id, from.name, from.id))
            invitation.error?.let { Problem(stringResource(messageFor(it)), Modifier.padding(top = 12.dp)) }
            Actions {
                if (session.account == null) {
                    SignUpOrLogin(session)
                } else {
                    PushButton(
                        stringResource(if (session.accepting) R.string.invited_accepting else R.string.invited_accept),
                        { session.accept() },
                        look = Look.Primary,
                    )
                    PushButton(stringResource(R.string.invited_refuse), session::refuse)
                }
            }
        }
        is Invitation.Failed -> Page(stringResource(R.string.invited_failed)) {
            Words(stringResource(messageFor(invitation.error)))
            Actions {
                if (!isGone(invitation.error)) {
                    PushButton(
                        stringResource(R.string.retry),
                        { session.openLink(invitation.secret) },
                        look = Look.Primary,
                    )
                }
                PushButton(stringResource(R.string.next), session::refuse)
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Friend(session: Session, conversation: Conversation) = Page(conversation.shownName, session::back) {
    val name = conversation.shownName
    if (conversation.nickname != null) {
        Words(stringResource(R.string.friend_name), style = Type.strong)
        Words(conversation.name, Modifier.padding(bottom = 12.dp))
    }
    Words(stringResource(R.string.friend_id), style = Type.strong)
    SelectionContainer { Words(conversation.friend, Modifier.padding(bottom = 12.dp)) }

    val form = rememberForm(session)
    val nickname = rememberTextFieldState(conversation.nickname.orEmpty())
    val rename = { form.submit({ setNickname(conversation.id, nickname.text.trim().toString().ifEmpty { null }) }) }
    Field(
        stringResource(R.string.friend_nickname), nickname,
        hint = stringResource(R.string.friend_nickname_hint),
        error = form.errorOf(Entry.Name),
        onDone = rename,
    )
    val save = stringResource(R.string.friend_save)
    Submit(session, form, save, save, Look.Plain, small = true, onClick = rename)

    if (conversation.friends) {
        Section(R.string.timer) { Timer(session, conversation) }
        Section(R.string.friend_code) {
            FlowRow(
                Modifier.padding(vertical = 12.dp),
                Arrangement.spacedBy(20.dp),
                Arrangement.spacedBy(4.dp),
                maxItemsInEachRow = 3,
            ) {
                conversation.verificationCode.split(' ').forEach {
                    Words(it, style = Type.section.copy(fontFeatureSettings = "tnum"))
                }
            }
            Soft(stringResource(R.string.friend_code_use, name))
        }
    }
    Actions {
        val remove = suspend { session.attempt { removeFriend(conversation.id) } }
        if (conversation.friends) {
            Confirm(
                session.scope,
                button = stringResource(R.string.friend_remove, name),
                title = stringResource(R.string.friend_remove_title, name),
                text = stringResource(R.string.friend_remove_text, name),
                cancel = stringResource(R.string.cancel),
                action = stringResource(R.string.friend_remove_action),
                look = Look.Danger,
                onConfirm = remove,
            )
        } else {
            Confirm(
                session.scope,
                button = stringResource(R.string.friend_erase),
                title = stringResource(R.string.friend_erase_title, name),
                text = stringResource(R.string.friend_erase_text),
                cancel = stringResource(R.string.cancel),
                action = stringResource(R.string.friend_erase_action),
                look = Look.Danger,
                onConfirm = remove,
            )
        }
    }
}

/** Le temps que durent les prochains messages. */
@Composable
private fun Timer(session: Session, conversation: Conversation) {
    var chosen by remember(conversation.lasts) { mutableStateOf(conversation.lasts) }
    var failure by remember { mutableStateOf<String?>(null) }
    val name = conversation.shownName
    Soft(stringResource(R.string.timer_hint, name, name))
    Duration(stringResource(R.string.no_timer), listOf(HOUR, DAY, 7u * DAY, 30u * DAY), chosen) { chosen = it }
    failure?.let { Problem(stringResource(messageFor(it))) }
    if (chosen != conversation.lasts) {
        PushButton(stringResource(R.string.apply), {
            session.scope.launch { failure = session.attempt { val _ = setTimer(conversation.id, chosen) } }
        }, small = true)
    }
}
