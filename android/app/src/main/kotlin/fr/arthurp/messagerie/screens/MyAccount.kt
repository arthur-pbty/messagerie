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
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleStartEffect
import fr.arthurp.messagerie.Alerts
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Screen
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.durationOf
import fr.arthurp.messagerie.engine.Account
import fr.arthurp.messagerie.engine.Device
import fr.arthurp.messagerie.engine.Settings
import fr.arthurp.messagerie.engine.StorageUse
import fr.arthurp.messagerie.lastSeen
import fr.arthurp.messagerie.messageFor
import fr.arthurp.messagerie.sizeOf
import fr.arthurp.messagerie.ui.Actions
import fr.arthurp.messagerie.ui.Check
import fr.arthurp.messagerie.ui.Confirm
import fr.arthurp.messagerie.ui.CopyButton
import fr.arthurp.messagerie.ui.DAY
import fr.arthurp.messagerie.ui.Duration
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
    Section(R.string.account_devices) {
        Devices(session)
        PushButton(stringResource(R.string.scan_title), { session.go(Screen.Scan) }, Modifier.padding(top = 16.dp), small = true)
    }
    if (session.alerts.state != Alerts.State.Silent) {
        Section(R.string.notify_title) { AlertsChoice(session.alerts, offer = false) }
    }
    Section(R.string.privacy) { Privacy(session) }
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

@Composable
private fun Privacy(session: Session) {
    // Comme sur le serveur. Absents tant qu'il n'a pas répondu.
    var settings by remember { mutableStateOf<Settings?>(null) }
    var storage by remember { mutableStateOf<StorageUse?>(null) }
    var keep by remember { mutableStateOf<UInt?>(null) }
    var failure by remember { mutableStateOf<String?>(null) }
    var saved by remember { mutableStateOf(false) }
    val resources = LocalResources.current
    val scope = rememberCoroutineScope()

    suspend fun read() {
        val error = session.attempt {
            val found = settings()
            // Un choix en cours reste.
            if (keep == settings?.keep) keep = found.keep
            settings = found
        }
        // Relus en revenant sur l'écran : les anciens restent.
        failure = error.takeIf { settings == null }
        // Sans importance si elle manque : la liste des appareils dit déjà la panne.
        session.attempt { storage = storageUse() }
    }
    LifecycleStartEffect(Unit) {
        val reading = scope.launch { read() }
        onStopOrDispose { reading.cancel() }
    }

    suspend fun saveKeep(): String? {
        val chosen = keep
        val error = session.attempt {
            keepMessages(chosen)
            settings = settings?.copy(keep = chosen)
            saved = true
        }
        if (error == null) session.attempt { storage = storageUse() }
        return error
    }

    settings?.let { known ->
        Check(stringResource(R.string.presence), known.presence) { shown ->
            // Coche tout de suite, et se défait si le serveur refuse.
            settings = known.copy(presence = shown)
            session.scope.launch {
                failure = session.attempt { showPresence(shown) }
                if (failure != null) settings = settings?.copy(presence = !shown)
            }
        }
        Soft(stringResource(R.string.presence_hint))
        Words(stringResource(R.string.keep_messages), Modifier.padding(top = 20.dp), Type.strong)
        Soft(stringResource(R.string.keep_hint))
        Duration(stringResource(R.string.keep_forever), listOf(30u * DAY, 7u * DAY, DAY), keep) {
            keep = it
            saved = false
        }
        val chosen = keep
        if (chosen != null && known.keep.let { it == null || chosen < it }) {
            Confirm(
                session.scope,
                button = stringResource(R.string.apply),
                title = stringResource(R.string.shorten_title, resources.durationOf(chosen.toInt())),
                text = stringResource(R.string.shorten_text),
                cancel = stringResource(R.string.cancel),
                action = stringResource(R.string.shorten_action),
                look = Look.Danger,
                small = true,
                onConfirm = ::saveKeep,
            )
        } else if (chosen != known.keep) {
            PushButton(stringResource(R.string.apply), {
                session.scope.launch { failure = saveKeep() }
            }, small = true)
        }
        if (saved) Soft(stringResource(R.string.done), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
    }
    failure?.let {
        Problem(stringResource(messageFor(it)), Modifier.padding(top = 12.dp))
        if (settings == null) PushButton(stringResource(R.string.retry), { scope.launch { read() } }, small = true)
    }
    storage?.let {
        val told = stringResource(R.string.storage_use, resources.sizeOf(it.used), resources.sizeOf(it.limit))
        Words(told, Modifier.padding(top = 20.dp))
    }
}
