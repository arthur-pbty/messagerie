package fr.arthurp.messagerie.screens

import android.app.DatePickerDialog
import android.app.TimePickerDialog
import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.capitalized
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.momentOf
import fr.arthurp.messagerie.suggestions
import fr.arthurp.messagerie.ui.Actions
import fr.arthurp.messagerie.ui.Field
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Problem
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Window
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.rememberNow
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZonedDateTime
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

private const val FURTHEST_SECONDS = 366 * 24 * 3_600

private fun here(at: Long) = Instant.ofEpochSecond(at).atZone(ZoneId.systemDefault())

/** Choisir quand un message partira. */
@Composable
fun Schedule(
    scope: CoroutineScope,
    /** Déjà programmé : son texte peut changer aussi. */
    message: Message? = null,
    onClose: () -> Unit,
    /** `at` est en secondes depuis 1970. Rend pourquoi c'est impossible, ou rien. */
    onConfirm: suspend (at: Long, written: String) -> String?,
) {
    val context = LocalContext.current
    val resources = LocalResources.current
    val now = rememberNow()
    val suggested = remember { suggestions(ZonedDateTime.now()) }
    var at by rememberSaveable {
        mutableStateOf(message?.at?.takeIf { it > now } ?: suggested.first().second.toEpochSecond())
    }
    val written = rememberTextFieldState(message?.text.orEmpty())
    var failure by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    LaunchedEffect(at, written.text) { failure = null }

    fun submit() {
        if (busy) return
        val ahead = at - System.currentTimeMillis() / 1_000
        failure = when {
            ahead <= 0 -> resources.getString(R.string.past)
            ahead > FURTHEST_SECONDS -> resources.getString(R.string.too_far)
            else -> null
        }
        if (failure != null) return
        busy = true
        scope.launch {
            val refused = onConfirm(at, written.text.toString())
            busy = false
            failure = refused
            if (refused == null) onClose()
        }
    }

    Window(stringResource(R.string.schedule), { if (!busy) onClose() }) {
        if (message != null) Field(stringResource(R.string.schedule_message), written, lines = 4)
        Column(Modifier.padding(top = 12.dp), Arrangement.spacedBy(4.dp)) {
            for ((label, moment) in suggested) {
                val chosen = moment.toEpochSecond() == at
                PushButton(
                    stringResource(label), { at = moment.toEpochSecond() },
                    Modifier.semantics { selected = chosen },
                    look = if (chosen) Look.Primary else Look.Plain,
                    small = true,
                )
            }
        }
        Words(stringResource(R.string.schedule_when), Modifier.padding(top = 16.dp), Type.strong)
        PushButton(resources.momentOf(at, now).capitalized(), { pick(context, here(at)) { at = it } }, small = true)
        failure?.let { Problem(it, Modifier.padding(top = 12.dp)) }
        Actions {
            val moment = resources.momentOf(at, now)
            PushButton(stringResource(R.string.schedule_for, moment), ::submit, look = Look.Primary)
            PushButton(stringResource(R.string.cancel), { if (!busy) onClose() })
        }
    }
}

/** Le calendrier puis l'horloge du téléphone, que la personne connaît déjà. */
private fun pick(context: Context, from: ZonedDateTime, onPick: (Long) -> Unit) {
    val time = { day: LocalDate ->
        val chosen = TimePickerDialog.OnTimeSetListener { _, hour, minute ->
            onPick(day.atTime(LocalTime.of(hour, minute)).atZone(from.zone).toEpochSecond())
        }
        TimePickerDialog(context, chosen, from.hour, from.minute, true).show()
    }
    val chosen = DatePickerDialog.OnDateSetListener { _, year, month, day -> time(LocalDate.of(year, month + 1, day)) }
    DatePickerDialog(context, chosen, from.year, from.monthValue - 1, from.dayOfMonth).apply {
        val now = System.currentTimeMillis()
        datePicker.minDate = now
        datePicker.maxDate = now + FURTHEST_SECONDS * 1_000L
    }.show()
}
