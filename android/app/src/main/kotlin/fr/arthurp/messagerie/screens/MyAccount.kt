package fr.arthurp.messagerie.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleStartEffect
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Screen
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.engine.Account
import fr.arthurp.messagerie.engine.Device
import fr.arthurp.messagerie.lastSeen
import fr.arthurp.messagerie.messageFor
import fr.arthurp.messagerie.ui.Actions
import fr.arthurp.messagerie.ui.Confirm
import fr.arthurp.messagerie.ui.CopyButton
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Page
import fr.arthurp.messagerie.ui.Problem
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.Section
import fr.arthurp.messagerie.ui.Soft
import fr.arthurp.messagerie.ui.TextLink
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import kotlinx.coroutines.launch

@Composable
fun MyAccount(session: Session, account: Account) = Page(account.name, session::back) {
    Section(R.string.your_id) {
        Row(
            Modifier.padding(vertical = 4.dp),
            Arrangement.spacedBy(14.dp),
            Alignment.CenterVertically,
        ) {
            SelectionContainer { Words(account.id, style = Type.strong) }
            CopyButton(account.id)
        }
        Soft(stringResource(R.string.id_use))
    }
    Section(R.string.account_devices) { Devices(session) }
    Section(R.string.account_secrets) {
        TextLink(stringResource(R.string.recover_title_change), { session.go(Screen.Recover) })
        TextLink(stringResource(R.string.account_renew_code), { session.go(Screen.RenewCode) })
    }
    Actions {
        Confirm(
            session.scope,
            button = stringResource(R.string.account_logout),
            title = stringResource(R.string.account_logout_title),
            text = stringResource(R.string.account_logout_reminder, account.id),
            cancel = stringResource(R.string.account_stay),
            action = stringResource(R.string.account_logout),
        ) { session.attempt { session.leaving { logout() } } }
        PushButton(stringResource(R.string.account_delete), { session.go(Screen.DeleteAccount) }, look = Look.Danger)
    }
}

@Composable
private fun Devices(session: Session) {
    var devices by remember { mutableStateOf<List<Device>>(emptyList()) }
    var failure by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val resources = LocalResources.current
    val refresh = { scope.launch { failure = session.attempt { devices = devices() } } }
    LifecycleStartEffect(Unit) {
        val reading = refresh()
        onStopOrDispose { reading.cancel() }
    }
    devices.forEach { device ->
        Row(
            Modifier.padding(top = 12.dp),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Words(device.name ?: stringResource(R.string.account_unknown_device), style = Type.strong)
                val now = System.currentTimeMillis() / 1_000
                Soft(
                    if (device.current) stringResource(R.string.account_current)
                    else resources.lastSeen(device.lastSeenAt, now),
                )
            }
            if (!device.current) {
                PushButton(
                    stringResource(R.string.account_disconnect),
                    {
                        scope.launch {
                            failure = session.attempt {
                                disconnect(device.id)
                                devices = devices()
                            }
                        }
                    },
                    look = if (device.verified) Look.Plain else Look.Danger,
                    small = true,
                )
            }
        }
        if (!device.verified) Problem(stringResource(R.string.account_unverified))
    }
    failure?.let {
        Problem(stringResource(messageFor(it)), Modifier.padding(top = 12.dp))
        PushButton(stringResource(R.string.retry), { val _ = refresh() }, small = true)
    }
}
