package fr.arthurp.messagerie.screens

import android.Manifest
import android.content.Intent
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.Alerts
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.messageFor
import fr.arthurp.messagerie.ui.Problem
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.Words
import kotlinx.coroutines.launch

/** Être prévenu, ou non. `offer` : proposé sur l'accueil, avec « Plus tard ». */
@Composable
fun AlertsChoice(alerts: Alerts, offer: Boolean) {
    var failure by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    fun attempt(work: suspend () -> String?) {
        if (busy) return
        busy = true
        val _ = scope.launch {
            try {
                failure = work()
            } finally {
                busy = false
            }
        }
    }
    val ask = rememberLauncherForActivityResult(RequestPermission()) { attempt(alerts::turnOn) }
    val text = when (alerts.state) {
        Alerts.State.Silent -> return
        Alerts.State.Missing -> R.string.notify_missing
        Alerts.State.Blocked -> R.string.notify_blocked
        Alerts.State.On -> R.string.notify_on
        Alerts.State.Off -> if (offer) R.string.notify_offer else R.string.notify_hint
    }
    Words(stringResource(text))
    failure?.let { Problem(stringResource(messageFor(it)), Modifier.padding(top = 8.dp)) }
    FlowRow(Modifier.padding(top = 10.dp), Arrangement.spacedBy(10.dp), Arrangement.spacedBy(10.dp)) {
        when (alerts.state) {
            Alerts.State.Off -> {
                PushButton(
                    stringResource(R.string.notify_turn_on),
                    {
                        if (Build.VERSION.SDK_INT >= 33 && !alerts.allowed) ask.launch(Manifest.permission.POST_NOTIFICATIONS)
                        else attempt(alerts::turnOn)
                    },
                    small = true,
                )
                if (offer) PushButton(stringResource(R.string.notify_later), alerts::later, small = true)
            }
            Alerts.State.On -> PushButton(stringResource(R.string.notify_turn_off), { attempt(alerts::turnOff) }, small = true)
            Alerts.State.Blocked -> PushButton(
                stringResource(R.string.notify_settings),
                {
                    context.startActivity(
                        Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName),
                    )
                },
                small = true,
            )
            else -> {}
        }
    }
}
