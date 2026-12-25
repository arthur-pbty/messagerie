package fr.arthurp.messagerie.screens

import android.content.res.Resources
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.Alerts
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Screen
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.engine.Content
import fr.arthurp.messagerie.engine.Conversation
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.State
import fr.arthurp.messagerie.isAmbiguous
import fr.arthurp.messagerie.shortDate
import fr.arthurp.messagerie.shownName
import fr.arthurp.messagerie.summary
import fr.arthurp.messagerie.ui.Late
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Portrait
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.Soft
import fr.arthurp.messagerie.ui.TextLink
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.colors
import fr.arthurp.messagerie.ui.rememberNow

@Composable
fun Conversations(session: Session) {
    val all = session.conversations
    val now = rememberNow()
    Box(Modifier.fillMaxSize(), Alignment.TopCenter) {
        LazyColumn(
            Modifier.widthIn(max = 472.dp).fillMaxSize(),
            contentPadding = PaddingValues(20.dp, 4.dp, 20.dp, 40.dp),
        ) {
            item("title") {
                Column(Modifier.padding(bottom = 8.dp)) {
                    Words(
                        stringResource(R.string.conversations),
                        Modifier.padding(top = 12.dp).semantics { heading() },
                        Type.title,
                    )
                    TextLink(stringResource(R.string.account), { session.go(Screen.Account) })
                    if (!session.online) Late { Soft(stringResource(R.string.offline)) }
                }
            }
            if (all.isNotEmpty() && !session.alerts.answered && session.alerts.state == Alerts.State.Off) {
                item("alerts") {
                    Column(Modifier.padding(bottom = 20.dp)) { AlertsChoice(session.alerts, offer = true) }
                }
            }
            if (all.isEmpty()) {
                item("empty") {
                    if (session.known) {
                        Words(stringResource(R.string.conversations_empty), Modifier.padding(bottom = 24.dp))
                    } else {
                        Late { Words(stringResource(R.string.conversations_loading), Modifier.padding(bottom = 24.dp)) }
                    }
                }
            }
            items(all, { it.id }) { one ->
                Line(one, one.isAmbiguous(all), one.id in session.typing, now) {
                    session.go(Screen.Conversation(one.id))
                }
            }
            item("add") {
                PushButton(
                    stringResource(R.string.add),
                    { session.go(Screen.AddFriend) },
                    Modifier.padding(top = if (all.isEmpty()) 0.dp else 32.dp),
                    look = Look.Primary,
                )
            }
        }
    }
}

@Composable
private fun Line(one: Conversation, ambiguous: Boolean, typing: Boolean, now: Long, onClick: () -> Unit) {
    val unread = one.unread.toInt()
    val resources = LocalResources.current
    Column(Modifier.clickable(onClick = onClick)) {
        Row(
            Modifier.fillMaxWidth().padding(vertical = 13.dp),
            Arrangement.spacedBy(16.dp),
            Alignment.CenterVertically,
        ) {
            Portrait(one.friend)
            Column(Modifier.weight(1f)) {
                Words(one.shownName, style = Type.section)
                if (ambiguous) Soft(one.friend)
                val last = if (typing) stringResource(R.string.typing) else one.last?.let(resources::preview)
                if (last != null) {
                    Words(
                        last.replace('\n', ' '),
                        style = if (unread > 0) Type.strong else Type.body,
                        color = if (unread > 0) colors.ink else colors.inkSoft,
                        maxLines = 1,
                    )
                }
            }
            Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                one.last?.at?.let {
                    val yesterday = stringResource(R.string.yesterday)
                    Words(shortDate(it, now, yesterday), style = Type.small, color = colors.inkSoft)
                }
                if (unread > 0) {
                    val told = pluralStringResource(R.plurals.unread, unread, unread)
                    Words(
                        "$unread",
                        Modifier.background(colors.marker).padding(horizontal = 7.dp)
                            .clearAndSetSemantics { contentDescription = told },
                        Type.strong,
                        colors.onMarker,
                    )
                }
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.line))
    }
}

private fun Resources.preview(message: Message): String {
    if (message.state == State.REFUSED || message.state == State.LOST) {
        return getString(R.string.conversations_refused)
    }
    val mine = message.fromMe && (message.content is Content.Text || message.content is Content.File)
    return if (mine) getString(R.string.mine, getString(R.string.me), summary(message)) else summary(message)
}
