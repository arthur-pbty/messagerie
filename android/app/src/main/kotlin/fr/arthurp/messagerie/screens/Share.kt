package fr.arthurp.messagerie.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Screen
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.Shared
import fr.arthurp.messagerie.friends
import fr.arthurp.messagerie.isAmbiguous
import fr.arthurp.messagerie.shownName
import fr.arthurp.messagerie.ui.Late
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Page
import fr.arthurp.messagerie.ui.Portrait
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.Soft
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.colors

/** À qui envoyer ce qu'une autre app a donné. Rien ne part d'ici : la discussion s'ouvre, tout prêt. */
@Composable
fun Share(session: Session, shared: Shared) = Page(stringResource(R.string.share_title), session::back) {
    val all = session.conversations
    val friends = all.filter { it.friends }
    for (one in friends) Column(Modifier.clickable { session.give(shared, one.id) }) {
        Row(
            Modifier.fillMaxWidth().padding(vertical = 13.dp),
            Arrangement.spacedBy(16.dp),
            Alignment.CenterVertically,
        ) {
            Portrait(one.friend)
            Column {
                Words(one.shownName, style = Type.section)
                if (one.isAmbiguous(all)) Soft(one.friend)
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.line))
    }
    if (friends.isNotEmpty()) return@Page
    if (session.known) {
        Words(stringResource(R.string.share_no_friend), Modifier.padding(bottom = 24.dp))
        PushButton(stringResource(R.string.add), { session.go(Screen.AddFriend) }, look = Look.Primary)
    } else Late { Words(stringResource(R.string.conversations_loading)) }
}
