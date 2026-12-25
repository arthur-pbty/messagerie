package fr.arthurp.messagerie.screens

import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.Discussion
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.Writing
import fr.arthurp.messagerie.engine.Conversation
import fr.arthurp.messagerie.engine.Draft
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.What
import fr.arthurp.messagerie.messageFor
import fr.arthurp.messagerie.shownName
import fr.arthurp.messagerie.summary
import fr.arthurp.messagerie.ui.Choice
import fr.arthurp.messagerie.ui.Corner
import fr.arthurp.messagerie.ui.Icon
import fr.arthurp.messagerie.ui.IconButton
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.Sheet
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.colors
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch

/** Un message déjà envoyé, en train de changer. Ce qui était commencé attend. */
class Editing(val message: Message, text: String = message.text) {
    val text = TextFieldState(text)
}

@Composable
fun Composer(
    session: Session,
    conversation: Conversation,
    discussion: Discussion,
    writing: Writing,
    editing: Editing?,
    /** Change quand le clavier doit s'ouvrir. */
    asked: Int,
    onStopEditing: () -> Unit,
    /** La modification a échoué : elle revient. */
    onRetryEditing: (Editing) -> Unit,
    /** Pourquoi ce n'est pas parti. `null` : tout va bien. */
    onFailure: (String?) -> Unit,
) {
    val id = conversation.id
    val resources = LocalResources.current
    val focus = remember { FocusRequester() }
    LaunchedEffect(asked) { if (asked > 0) focus.requestFocus() }
    // L'ami le voit seulement si chacun montre à l'autre quand il lit et écrit.
    val tells = conversation.friendRead != null
    LaunchedEffect(writing, tells) {
        snapshotFlow { writing.text.text.toString() }.drop(1).collect { if (tells && it.isNotBlank()) session.wrote(id) }
    }
    var menu by remember { mutableStateOf(false) }
    var scheduling by remember { mutableStateOf(false) }
    val told = { code: String? -> code?.let { resources.getString(messageFor(it)) } }

    fun save(editing: Editing) {
        val written = editing.text.text.trim().toString()
        val message = editing.message
        if (written.isEmpty()) return
        onStopEditing()
        if (written == message.text) return
        session.scope.launch {
            val error = session.attempt {
                discussion.change(message.id, What.Edited(written)) { edit(id, message.id, written, message.replyTo) }
            }
            if (error != null) onRetryEditing(Editing(message, written))
            onFailure(told(error))
        }
    }

    fun send() {
        val written = writing.text.text.toString()
        val replyTo = writing.replyTo
        if (written.isBlank()) return
        onFailure(null)
        writing.text.clearText()
        writing.replyTo = null
        session.sent(id)
        session.scope.launch {
            val error = session.attempt {
                discussion.send(written, replyTo) { send(id, Draft(written, null, replyTo, null)) }
            }
            // Refusé : ce qui était écrit revient, devant la suite.
            if (error != null) {
                val now = session.drafts.getOrPut(id) { Writing() }
                now.giveBack(written)
                now.replyTo = now.replyTo ?: replyTo
            }
            onFailure(told(error))
        }
    }

    /** Rend pourquoi c'est impossible, ou rien. */
    suspend fun schedule(at: Long): String? {
        if (session.conversations.sumOf { it.scheduled.toInt() } + 1 > MOST_SCHEDULED) {
            return resources.getString(R.string.schedule_too_many)
        }
        val written = writing.text.text.toString()
        val error = session.attempt { send(id, Draft(written, null, writing.replyTo, at)) }
        if (error != null) return told(error)
        writing.text.clearText()
        writing.replyTo = null
        return null
    }

    val replyTo = writing.replyTo
    Column {
        if (editing != null) {
            About(stringResource(R.string.editing), null, stringResource(R.string.stop_editing), onStopEditing)
        } else if (replyTo != null) {
            val quoted = discussion.quoted(replyTo)
            val title = if (quoted?.fromMe == true) stringResource(R.string.replying_to_me)
            else stringResource(R.string.replying, conversation.shownName)
            About(title, quoted?.let(resources::summary).orEmpty(), stringResource(R.string.stop_replying)) {
                writing.replyTo = null
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.Bottom) {
            if (editing == null) IconButton(Icon.Plus, stringResource(R.string.attach), { menu = true })
            val text = editing?.text ?: writing.text
            Written(text, Modifier.weight(1f).focusRequester(focus))
            PushButton(
                stringResource(if (editing == null) R.string.send else R.string.friend_save),
                { if (editing == null) send() else save(editing) },
                look = Look.Primary,
                small = true,
                enabled = text.text.isNotBlank(),
            )
        }
    }
    if (menu) {
        Sheet({ menu = false }) {
            Choice(stringResource(R.string.schedule), {
                menu = false
                scheduling = writing.text.text.isNotBlank()
                onFailure(if (scheduling) null else resources.getString(R.string.schedule_no_message))
            })
        }
    }
    if (scheduling) Schedule(session.scope, onClose = { scheduling = false }) { at, _ -> schedule(at) }
}

private const val MOST_SCHEDULED = 100

/** Ce que le message en cours a de particulier, au-dessus du champ. */
@Composable
private fun About(title: String, quoted: String?, stop: String, onStop: () -> Unit) = Row(
    Modifier.padding(bottom = 8.dp),
    verticalAlignment = Alignment.CenterVertically,
) {
    Column(Modifier.weight(1f)) {
        Words(title, style = Type.strong)
        if (quoted != null) Excerpt(null, quoted)
    }
    IconButton(Icon.Cross, stop, onStop)
}

/** Le champ où s'écrit un message. */
@Composable
private fun Written(text: TextFieldState, modifier: Modifier) {
    val interactions = remember { MutableInteractionSource() }
    val focused by interactions.collectIsFocusedAsState()
    val label = stringResource(R.string.write)
    val colors = colors
    BasicTextField(
        text,
        modifier.semantics { contentDescription = label },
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
}
