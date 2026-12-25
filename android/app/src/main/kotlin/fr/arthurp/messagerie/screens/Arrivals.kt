package fr.arthurp.messagerie.screens

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.keepScreenOn
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import fr.arthurp.messagerie.Asked
import fr.arthurp.messagerie.Notice
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Scanner
import fr.arthurp.messagerie.Screen
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.engine.Arrival as Waiting
import fr.arthurp.messagerie.engine.Failure
import fr.arthurp.messagerie.engine.newDeviceName
import fr.arthurp.messagerie.messageFor
import fr.arthurp.messagerie.remaining
import fr.arthurp.messagerie.ui.Entry
import fr.arthurp.messagerie.ui.Field
import fr.arthurp.messagerie.ui.LiveImage
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Page
import fr.arthurp.messagerie.ui.Problem
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.QrCode
import fr.arthurp.messagerie.ui.Secret
import fr.arthurp.messagerie.ui.Soft
import fr.arthurp.messagerie.ui.Submit
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.colors
import fr.arthurp.messagerie.ui.rememberForm
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Entre deux questions au serveur, en millisecondes : un téléphone nous a-t-il fait entrer ? */
private const val PAUSE = 2_000L

private class Shown(val waiting: Waiting, now: Long) {
    val squares = waiting.code()
    val until = now + 1_000 * waiting.expiresIn()
}

/** Cet appareil n'a pas de compte : il montre un QR code à un téléphone qui en a un. */
@Composable
fun Arrival(session: Session) = Page(stringResource(R.string.arrival_title), session::back) {
    var shown by remember { mutableStateOf<Shown?>(null) }
    var failure by remember { mutableStateOf<String?>(null) }
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    val scope = rememberCoroutineScope()
    val create: () -> Unit = {
        shown = null
        failure = null
        scope.launch {
            failure = session.attempt {
                val waiting = arrive()
                now = System.currentTimeMillis()
                shown = Shown(waiting, now)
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
    val made = shown
    val owner = LocalLifecycleOwner.current
    // Une fois entré, la session ouvre le compte d'elle-même.
    if (made != null) LaunchedEffect(made) {
        owner.lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (failure == null) {
                delay(PAUSE)
                // Sans réseau, le code affiché reste bon : la question suivante le dira.
                failure = session.attempt { val _ = collect(made.waiting) }.takeIf { it != "network" }
            }
        }
    }

    val problem = failure
    when {
        problem == "expired" || (problem == null && made != null && made.until <= now) -> {
            Words(stringResource(R.string.arrival_expired), Modifier.padding(bottom = 16.dp))
            PushButton(stringResource(R.string.arrival_again), create, look = Look.Primary)
        }
        problem != null -> {
            Problem(stringResource(messageFor(problem)), Modifier.padding(bottom = 16.dp))
            PushButton(stringResource(R.string.retry), create, look = Look.Primary)
        }
        made == null -> Soft(stringResource(R.string.arrival_busy))
        else -> {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                for (step in listOf(R.string.arrival_first, R.string.arrival_second, R.string.arrival_third)) Words(stringResource(step))
            }
            val centered = Modifier.align(Alignment.CenterHorizontally)
            QrCode(made.squares, stringResource(R.string.arrival_qr), centered.padding(top = 24.dp, bottom = 12.dp).keepScreenOn())
            Soft(LocalResources.current.remaining(((made.until - now + 999) / 1_000).toInt()), centered)
        }
    }
}

private fun seesThrough(context: Context) =
    context.checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED

/** Lit le QR code d'un nouvel appareil. */
@Composable
fun Scan(session: Session) = Page(stringResource(R.string.scan_title), session::back) {
    val context = LocalContext.current
    var allowed by remember { mutableStateOf(seesThrough(context)) }
    // Android ne le demande que deux fois : ensuite, il répond non tout seul.
    var asked by rememberSaveable { mutableStateOf(false) }
    var answered by remember { mutableStateOf(allowed) }
    val permission = rememberLauncherForActivityResult(RequestPermission()) {
        allowed = it
        answered = true
    }
    LaunchedEffect(Unit) {
        if (!allowed && !asked) permission.launch(Manifest.permission.CAMERA) else answered = true
        asked = true
    }
    // La personne revient peut-être des réglages.
    LifecycleStartEffect(Unit) {
        allowed = seesThrough(context)
        onStopOrDispose {}
    }

    Words(stringResource(R.string.scan_how), Modifier.padding(bottom = 16.dp))
    when {
        session.calls.now != null -> Words(stringResource(R.string.scan_calling), style = Type.strong)
        allowed -> Viewfinder(session)
        answered -> {
            Problem(stringResource(R.string.scan_refused), Modifier.padding(bottom = 16.dp))
            PushButton(stringResource(R.string.scan_settings), {
                val app = Uri.fromParts("package", context.packageName, null)
                context.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, app))
            }, look = Look.Primary)
        }
    }
}

@Composable
private fun Viewfinder(session: Session) {
    val context = LocalContext.current
    var scanner by remember { mutableStateOf<Scanner?>(null) }
    var lost by remember { mutableStateOf(false) }
    var other by remember { mutableStateOf(false) }
    var tries by remember { mutableIntStateOf(0) }
    LifecycleStartEffect(tries) {
        lost = false
        other = false
        val opened = Scanner(context, session.scope, onRead = { other = !session.scanned(it) }, onLost = { lost = true })
        scanner = opened
        onStopOrDispose {
            scanner = null
            opened.close()
        }
    }
    if (lost) {
        Problem(stringResource(R.string.scan_busy), Modifier.padding(bottom = 16.dp))
        PushButton(stringResource(R.string.retry), { tries++ }, look = Look.Primary)
        return
    }
    Box(Modifier.fillMaxWidth().aspectRatio(1f).background(colors.gum).keepScreenOn()) {
        scanner?.let {
            key(it) { LiveImage(it.egl, it.image, stringResource(R.string.scan_image), Modifier.fillMaxSize(), fills = true) }
        }
    }
    Box(Modifier.padding(top = 12.dp).semantics { liveRegion = LiveRegionMode.Polite }) {
        if (other) Words(stringResource(R.string.scan_other), style = Type.strong)
    }
}

/** Le dernier mot avant de faire entrer un appareil dans ce compte. */
@Composable
fun NewDevice(session: Session, code: String) = Page(stringResource(R.string.device_title), session::back) {
    Secret()
    val form = rememberForm(session, Asked.Password)
    val password = remember { TextFieldState() }
    val name = remember(code) { newDeviceName(code).orEmpty() }
    val submit = {
        var expired = false
        form.submit({
            try {
                welcome(code, password.said)
            } catch (failure: Failure.Refused) {
                if (failure.code != "expired") throw failure
                expired = true
            }
        }) {
            // La personne est peut-être déjà ailleurs.
            if (session.screens.last() == Screen.NewDevice(code)) session.back()
            session.notice = if (expired) Notice(R.string.scan_expired) else Notice(R.string.device_done, name)
        }
    }
    Words(stringResource(R.string.device_named, name))
    Words(stringResource(R.string.device_warning, name), Modifier.padding(top = 12.dp), Type.strong)
    Field(
        stringResource(R.string.password), password,
        error = form.errorOf(Entry.Password),
        secret = true,
        onDone = submit,
    )
    Submit(session, form, stringResource(R.string.device_submit), stringResource(R.string.device_busy), onClick = submit)
}
