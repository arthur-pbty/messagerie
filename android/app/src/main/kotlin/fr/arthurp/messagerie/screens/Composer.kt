package fr.arthurp.messagerie.screens

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.pm.PackageManager
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.activity.result.contract.ActivityResultContracts.OpenMultipleDocuments
import androidx.activity.result.contract.ActivityResultContracts.PickMultipleVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.foundation.Image
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.Chosen
import fr.arthurp.messagerie.Discussion
import fr.arthurp.messagerie.MOST_AT_ONCE
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Recorder
import fr.arthurp.messagerie.SHORTEST_VOICE
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.Shoot
import fr.arthurp.messagerie.Writing
import fr.arthurp.messagerie.choose
import fr.arthurp.messagerie.engine.Conversation
import fr.arthurp.messagerie.engine.Draft
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.Post
import fr.arthurp.messagerie.engine.What
import fr.arthurp.messagerie.lend
import fr.arthurp.messagerie.messageFor
import fr.arthurp.messagerie.recover
import fr.arthurp.messagerie.shownName
import fr.arthurp.messagerie.sizeOf
import fr.arthurp.messagerie.summary
import fr.arthurp.messagerie.take
import fr.arthurp.messagerie.typeOf
import fr.arthurp.messagerie.ui.Choice
import fr.arthurp.messagerie.ui.Corner
import fr.arthurp.messagerie.ui.Icon
import fr.arthurp.messagerie.ui.IconButton
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Problem
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.Sheet
import fr.arthurp.messagerie.ui.TextLink
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.colors
import fr.arthurp.messagerie.write
import java.io.File
import java.io.IOException
import kotlin.math.max
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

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
    val context = LocalContext.current

    fun choose(files: List<Uri>, asIs: Boolean) {
        if (files.isEmpty()) return
        onStopEditing()
        val all = writing.choose(session, context.contentResolver, files, asIs)
        onFailure(if (all) null else resources.getString(R.string.too_many_files))
    }
    val pictures = rememberLauncherForActivityResult(PickMultipleVisualMedia(MOST_AT_ONCE)) { choose(it, asIs = false) }
    val anything = rememberLauncherForActivityResult(OpenMultipleDocuments()) { choose(it, asIs = true) }

    LaunchedEffect(writing) { writing.recover(session, context.contentResolver, id) }
    // Android ferme parfois l'app pendant la prise : elle doit retrouver le fichier.
    var shot by rememberSaveable { mutableStateOf<String?>(null) }
    var film by rememberSaveable { mutableStateOf(false) }
    val shoot = rememberLauncherForActivityResult(remember { Shoot() }) { taken ->
        val file = shot?.let(::File) ?: return@rememberLauncherForActivityResult
        shot = null
        if (taken && file.length() > 0) {
            onStopEditing()
            writing.take(session, context.contentResolver, id, file)
            onFailure(null)
        } else {
            val _ = file.delete()
            // Certaines apps disent oui sans rien écrire.
            if (taken) onFailure(resources.getString(R.string.shot_empty))
        }
    }

    fun shoot(allowed: Boolean) {
        val call = session.calls.now
        val refusal = when {
            !allowed -> R.string.scan_refused
            call != null && (film || call.camera) -> R.string.scan_calling
            writing.chosen.size >= MOST_AT_ONCE -> R.string.too_many_files
            else -> null
        }
        if (refusal != null) return onFailure(resources.getString(refusal))
        session.silence()
        val file = context.lend(film)
        shot = file.path
        try {
            shoot.launch(file)
            onFailure(null)
        } catch (_: ActivityNotFoundException) {
            shot = null
            onFailure(resources.getString(R.string.attach_no_app))
        }
    }
    // Android refuse d'ouvrir l'app photo à qui déclare la caméra sans y avoir droit.
    val camera = rememberLauncherForActivityResult(RequestPermission(), ::shoot)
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

    /**
     * Un seul fichier part avec le texte. Plusieurs partent un par un, puis le texte. Rend
     * pourquoi c'est impossible, ou rien.
     */
    suspend fun sendFiles(at: Long?): String? {
        if (writing.leaving) return resources.getString(R.string.files_preparing)
        val files = writing.chosen
        val warned = files.filter { it.ready?.unreadable == true }
        writing.leaving = true
        val ready = try {
            files.map { it.wait() }
        } finally {
            writing.leaving = false
        }
        // Entre-temps, un fichier refusé ou retiré : la personne décide à nouveau. Ou elle
        // n'a pas pu lire l'avertissement avant de toucher « Envoyer ».
        val changed = writing.chosen != files || ready.any { it == null }
        if (changed || files.any { it.ready?.unreadable == true && it !in warned }) {
            return files.firstNotNullOfOrNull { told(it.failure) } ?: resources.getString(R.string.files_changed)
        }
        // Lu seulement maintenant : elle a pu écrire pendant la préparation.
        val written = writing.text.text.trim().toString()
        if (written.codePointCount(0, written.length) > LONGEST) return told("invalid_message")
        val replyTo = writing.replyTo
        writing.chosen = emptyList()
        writing.text.clearText()
        writing.replyTo = null
        val alone = ready.size == 1
        val posts = ready.mapIndexed { place, one ->
            Post(if (alone) written else "", one!!.file, replyTo.takeIf { place == 0 }, at)
        } + listOfNotNull(Post(written, null, null, at).takeIf { !alone && written.isNotEmpty() })
        val error = session.attempt { post(id, posts) }
        if (error != null) {
            // Rien n'est parti : tout revient, devant la suite.
            writing.chosen = files + writing.chosen
            writing.giveBack(written)
            writing.replyTo = writing.replyTo ?: replyTo
            return told(error)
        }
        files.forEach(Chosen::sent)
        session.sent(id)
        return null
    }

    fun send() {
        if (writing.chosen.isNotEmpty()) {
            session.scope.launch { onFailure(sendFiles(null)) }
            return
        }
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
        val files = writing.chosen.size
        val count = max(1, files) + if (files > 1 && writing.text.text.isNotBlank()) 1 else 0
        if (session.conversations.sumOf { it.scheduled.toInt() } + count > MOST_SCHEDULED) {
            return resources.getString(R.string.schedule_too_many)
        }
        if (files > 0) return sendFiles(at)
        val written = writing.text.text.toString()
        val error = session.attempt { send(id, Draft(written, null, writing.replyTo, at)) }
        if (error != null) return told(error)
        writing.text.clearText()
        writing.replyTo = null
        return null
    }

    var recorder by remember { mutableStateOf<Recorder?>(null) }

    fun record() {
        val allowed = context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
        if (!allowed) return onFailure(resources.getString(R.string.microphone_refused))
        val made = session.recorder()
        if (made.start()) recorder = made
        onFailure(if (recorder == null) told(Recorder.BUSY) else null)
    }
    val permission = rememberLauncherForActivityResult(RequestPermission()) { record() }

    recorder?.let { recording ->
        Recording(
            recording,
            onSend = {
                val answered = writing.replyTo
                recording.decide()
                recorder = null
                writing.replyTo = null
                session.scope.launch {
                    onFailure(told(session.attempt { post(id, listOf(Post("", recording.finish(this).file, answered, null))) }))
                }
            },
            onCancel = {
                recording.cancel()
                recorder = null
            },
            onLeave = {
                if (recording.seconds < SHORTEST_VOICE) recording.cancel()
                else {
                    recording.decide()
                    val name = resources.getString(R.string.message_voice)
                    writing.chosen += Chosen(name, session) { recording.finish(this) }
                }
                recorder = null
            },
        )
        return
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
        if (editing == null && writing.chosen.isNotEmpty()) {
            Selection(writing.chosen) { one, code ->
                writing.chosen -= one
                one.forget()
                onFailure(told(code))
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.Bottom) {
            if (editing == null) IconButton(Icon.Plus, stringResource(R.string.attach), { menu = true })
            val text = editing?.text ?: writing.text
            Written(text, Modifier.weight(1f).focusRequester(focus))
            // Rien d'écrit ni de choisi : autant parler.
            if (editing == null && writing.isEmpty) {
                IconButton(Icon.Micro, stringResource(R.string.voice_record), {
                    permission.launch(Manifest.permission.RECORD_AUDIO)
                })
            } else PushButton(
                stringResource(if (editing == null) R.string.send else R.string.friend_save),
                { if (editing == null) send() else save(editing) },
                look = Look.Primary,
                small = true,
                enabled = if (editing == null) !writing.isEmpty && !writing.leaving else text.text.isNotBlank(),
            )
        }
    }
    if (menu) {
        Sheet({ menu = false }) {
            Choice(stringResource(R.string.attach_pictures), {
                menu = false
                pictures.launch(PickVisualMediaRequest(PickVisualMedia.ImageAndVideo))
            })
            if (context.packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY)) {
                for ((name, films) in listOf(R.string.attach_shoot to false, R.string.attach_film to true)) {
                    Choice(stringResource(name), {
                        menu = false
                        film = films
                        camera.launch(Manifest.permission.CAMERA)
                    })
                }
            }
            Choice(stringResource(R.string.attach_files), {
                menu = false
                anything.launch(arrayOf("*/*"))
            })
            Choice(stringResource(R.string.schedule), {
                menu = false
                scheduling = !writing.isEmpty
                onFailure(if (scheduling) null else resources.getString(R.string.schedule_no_message))
            })
        }
    }
    if (scheduling) Schedule(session.scope, onClose = { scheduling = false }) { at, _ -> schedule(at) }
}

private const val MOST_SCHEDULED = 100

/** Ce que le moteur accepte dans un message. */
private const val LONGEST = 4_000

/** Les fichiers choisis, l'un à côté de l'autre. */
@Composable
private fun Selection(chosen: List<Chosen>, onRemove: (Chosen, code: String?) -> Unit) {
    for (one in chosen) if (one.original != null) key(one) { one.failure?.let { Unsendable(one, it) { onRemove(one, null) } } }
    chosen.find { it.ready?.unreadable == true }?.let {
        Problem(stringResource(R.string.unreadable_photo, it.name), Modifier.padding(bottom = 8.dp))
    }
    val title = stringResource(R.string.chosen_files)
    Row(
        Modifier.semantics { contentDescription = title }.horizontalScroll(rememberScrollState()).padding(bottom = 10.dp),
        Arrangement.spacedBy(12.dp),
    ) {
        for (one in chosen) key(one) {
            // Trop lourd, ou repris par l'app qui l'avait prêté.
            LaunchedEffect(one.failure) { if (one.original == null) one.failure?.let { onRemove(one, it) } }
            Row(
                Modifier.border(1.dp, colors.line, RoundedCornerShape(Corner)).padding(start = 8.dp),
                Arrangement.spacedBy(6.dp),
                Alignment.CenterVertically,
            ) {
                val ready = one.ready
                val thumbnail = ready?.thumbnail
                if (thumbnail != null) {
                    Image(
                        thumbnail.asImageBitmap(), one.name,
                        Modifier.padding(vertical = 8.dp).size(56.dp), contentScale = ContentScale.Crop,
                    )
                } else {
                    Column(Modifier.widthIn(max = 180.dp).padding(vertical = 8.dp)) {
                        Words(one.name, style = Type.strong, maxLines = 1)
                        val size = ready?.file?.stored?.size
                        if (one.failure == null) Words(
                            if (size == null) stringResource(R.string.preparing) else LocalResources.current.sizeOf(size),
                            style = Type.small, color = colors.inkSoft,
                        )
                    }
                }
                IconButton(Icon.Cross, stringResource(R.string.remove_file, one.name), { onRemove(one, null) })
            }
        }
    }
}

/** Pris ici, et qui ne peut pas partir. Il n'existe nulle part ailleurs : à la personne de décider. */
@Composable
private fun Unsendable(one: Chosen, code: String, onSaved: () -> Unit) {
    val scope = rememberCoroutineScope()
    val resolver = LocalContext.current.contentResolver
    var saving by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf(false) }
    val picker = rememberLauncherForActivityResult(CreateDocument(typeOf(one.name))) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        failed = false
        saving = true
        scope.launch {
            try {
                withContext(Dispatchers.IO) {
                    (resolver.openOutputStream(uri) ?: throw IOException()).use { out -> one.original!!.inputStream().use { it.copyTo(out) } }
                }
                onSaved()
            } catch (_: IOException) {
                failed = true
            } catch (_: SecurityException) {
                failed = true
            }
            saving = false
        }
    }
    Column(Modifier.padding(bottom = 8.dp)) {
        Problem(stringResource(if (failed) R.string.save_failed else if (code == "invalid_file") R.string.shot_unreadable else messageFor(code)))
        if (saving) Words(stringResource(R.string.saving)) else TextLink(stringResource(R.string.shot_save), { picker.launch(one.name) })
    }
}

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
