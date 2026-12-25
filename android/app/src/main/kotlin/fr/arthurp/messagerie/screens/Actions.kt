package fr.arthurp.messagerie.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.engine.Content
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.isEmoji
import fr.arthurp.messagerie.messageFor
import fr.arthurp.messagerie.ui.Actions
import fr.arthurp.messagerie.ui.Choice
import fr.arthurp.messagerie.ui.Corner
import fr.arthurp.messagerie.ui.Field
import fr.arthurp.messagerie.ui.Icon
import fr.arthurp.messagerie.ui.IconButton
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Problem
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.Sheet
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.clip
import fr.arthurp.messagerie.ui.colors
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private val QUICK = listOf("👍", "❤️", "😂", "😮", "😢", "🙏")

/** Ce qu'on peut faire d'un message. */
class Deeds(
    val react: (emoji: String?) -> Unit,
    val reply: () -> Unit,
    val edit: () -> Unit,
    val deleteForAll: () -> Unit,
    /** Rend le code de l'erreur, s'il y en a une. */
    val deleteForMe: suspend () -> String?,
)

private enum class View { Actions, Emoji, Delete }

@Composable
fun MessageActions(
    message: Message,
    /** Celui de l'ami. */
    name: String,
    /** Sinon, il ne reste qu'à copier et à effacer pour soi. */
    friends: Boolean,
    scope: CoroutineScope,
    deeds: Deeds,
    onClose: () -> Unit,
) {
    var view by remember { mutableStateOf(View.Actions) }
    val content = message.content
    val alive = content !is Content.Deleted
    // Ferme d'abord : le clavier retourne où il était, puis où l'action l'envoie.
    val done = { act: () -> Unit ->
        onClose()
        act()
    }
    Sheet(onClose) {
        when (view) {
            View.Actions -> {
                if (friends && alive && content !is Content.Call && content !is Content.Timer) {
                    val mine = message.reactions.find { it.fromMe }?.emoji
                    Emojis(mine, { done { deeds.react(it.takeIf { it != mine }) } }) { view = View.Emoji }
                    Choice(stringResource(R.string.reply), { done(deeds.reply) })
                }
                if (message.text.isNotEmpty()) {
                    Copy(message.text, onClose)
                    if (content is Content.Text && message.fromMe && friends) {
                        Choice(stringResource(R.string.edit), { done(deeds.edit) })
                    }
                }
                Choice(stringResource(R.string.delete), { view = View.Delete }, colors.red)
            }
            View.Emoji -> OtherEmoji { done { deeds.react(it) } }
            View.Delete -> Delete(message, name, friends && alive, scope, deeds, onClose)
        }
    }
}

@Composable
private fun Emojis(mine: String?, onReact: (String) -> Unit, onOther: () -> Unit) {
    Row(Modifier.fillMaxWidth().padding(bottom = 8.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        for (emoji in QUICK) {
            Box(
                Modifier.weight(1f).heightIn(min = 48.dp)
                    .background(if (emoji == mine) colors.gum else colors.paper, RoundedCornerShape(Corner))
                    .clickable(role = Role.Button) { onReact(emoji) }
                    .semantics { selected = emoji == mine },
                Alignment.Center,
            ) { Words(emoji, style = Type.body.copy(fontSize = 25.sp)) }
        }
        IconButton(Icon.Plus, stringResource(R.string.other_emoji), onOther)
    }
}

@Composable
private fun Copy(text: String, onClose: () -> Unit) {
    val clipboard = LocalClipboard.current
    val scope = rememberCoroutineScope()
    var copied by remember { mutableStateOf(false) }
    Box(Modifier.semantics { liveRegion = LiveRegionMode.Polite }) {
        Choice(stringResource(if (copied) R.string.copied else R.string.copy), {
            scope.launch {
                clipboard.setClipEntry(ClipEntry(clip(text, secret = false)))
                copied = true
                delay(700)
                onClose()
            }
        })
    }
}

@Composable
private fun OtherEmoji(onReact: (String) -> Unit) {
    val typed = rememberTextFieldState()
    var refused by remember { mutableStateOf(false) }
    LaunchedEffect(typed) {
        snapshotFlow { typed.text.trim().toString() }.collect {
            refused = false
            if (isEmoji(it)) onReact(it)
        }
    }
    Field(
        stringResource(R.string.emoji), typed,
        error = if (refused) R.string.not_emoji else null,
        focused = true,
        onDone = { refused = true },
    )
}

@Composable
private fun Delete(
    message: Message,
    name: String,
    canForAll: Boolean,
    scope: CoroutineScope,
    deeds: Deeds,
    onClose: () -> Unit,
) {
    var failure by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val forAll = message.fromMe && canForAll
    Words(stringResource(R.string.delete_message_title), Modifier.semantics { heading() }, Type.section)
    Words(stringResource(R.string.for_me_use, name), Modifier.padding(top = 12.dp))
    if (forAll) Words(stringResource(R.string.for_all_use, name), Modifier.padding(top = 12.dp))
    failure?.let { Problem(stringResource(messageFor(it)), Modifier.padding(top = 12.dp)) }
    Actions {
        if (forAll) {
            PushButton(stringResource(R.string.for_all), {
                onClose()
                deeds.deleteForAll()
            }, look = Look.Danger)
        }
        PushButton(stringResource(R.string.for_me), {
            if (!busy) {
                busy = true
                failure = null
                scope.launch {
                    failure = deeds.deleteForMe()
                    busy = false
                    if (failure == null) onClose()
                }
            }
        }, look = Look.Danger)
        PushButton(stringResource(R.string.cancel), onClose, look = Look.Primary)
    }
}
