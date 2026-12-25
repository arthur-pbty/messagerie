package fr.arthurp.messagerie.screens

import android.content.res.Resources
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.Kept
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.Shelved
import fr.arthurp.messagerie.engine.Contents
import fr.arthurp.messagerie.engine.Outgoing
import fr.arthurp.messagerie.export
import fr.arthurp.messagerie.fileType
import fr.arthurp.messagerie.sizeOf
import fr.arthurp.messagerie.ui.Drawing
import fr.arthurp.messagerie.ui.Icon
import fr.arthurp.messagerie.ui.LocalInk
import fr.arthurp.messagerie.ui.TextLink
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.write
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Enregistre un fichier reçu hors de l'app. */
class Saving(private val scope: CoroutineScope, private val shelved: Shelved, private val resources: Resources) {
    /** Ce qu'il faut en dire, et si c'est un échec. */
    var told by mutableStateOf<Pair<String, Boolean>?>(null)
        private set
    private var work: Job? = null

    /** Une fois ici, `write` l'écrit où il faut, et rend où. */
    fun start(write: suspend (Contents) -> Kept?) {
        if (work?.isActive == true) return
        told = null
        work = scope.launch {
            if (!shelved.load()) {
                told = shelved.failure?.let { resources.getString(downloadFailure(it)) to true }
                return@launch
            }
            val kept = try {
                shelved.open()?.use { write(it) }
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                told = resources.getString(R.string.save_failed) to true
                return@launch
            }
            told = when (kept) {
                Kept.Gallery -> resources.getString(R.string.saved_gallery) to false
                Kept.Downloads -> resources.getString(R.string.saved_downloads) to false
                null -> null
            }
        }
    }

    fun cancel() {
        work?.cancel()
    }
}

/** Le second est ce que fait le bouton « Enregistrer ». */
@Composable
fun rememberSaving(shelved: Shelved): Pair<Saving, () -> Unit> {
    val scope = rememberCoroutineScope()
    val resources = LocalResources.current
    val resolver = LocalContext.current.contentResolver
    val saving = remember(shelved) { Saving(scope, shelved, resources) }
    if (Build.VERSION.SDK_INT >= 29) {
        return saving to {
            saving.start { contents -> withContext(Dispatchers.IO) { export(resolver, contents, shelved.file) } }
        }
    }
    // Avant Android 10, il faudrait l'accès à tous les fichiers : la personne choisit plutôt où.
    val picker = rememberLauncherForActivityResult(CreateDocument(fileType(shelved.file))) { uri ->
        if (uri != null) saving.start { contents ->
            withContext(Dispatchers.IO) { write(resolver, contents, uri) }
            null
        }
    }
    return saving to { picker.launch(shelved.file.name) }
}

/** Un fichier à enregistrer. */
@Composable
fun FileCard(session: Session, shelved: Shelved, outgoing: Outgoing?, onActions: (() -> Unit)?, onCancel: () -> Unit) {
    val file = shelved.file
    val ink = LocalInk.current
    val (saving, save) = rememberSaving(shelved)
    val size = LocalResources.current.sizeOf(file.size)
    val done = session.progress[file.id] ?: 0f
    val said = if (shelved.arriving) percent(done) else size
    val aloud = stringResource(R.string.save_named, file.name, said)
    val touched = if (outgoing != null) Modifier else Modifier.combinedClickable(
        role = Role.Button,
        onLongClickLabel = stringResource(R.string.actions).takeIf { onActions != null },
        onLongClick = onActions,
        onClick = save,
    ).clearAndSetSemantics { contentDescription = aloud }
    Row(Modifier.padding(vertical = 3.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Row(
            Modifier.weight(1f, fill = false).heightIn(min = 48.dp).then(touched),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            Drawing(Icon.File, ink, 28.dp)
            Column {
                Words(file.name, style = Type.strong, maxLines = 3)
                if (outgoing == null || outgoing.failure != null) Words(said, style = Type.small)
                else Transfer(done, ink, onCancel)
            }
        }
        if (shelved.arriving) TextLink(stringResource(R.string.cancel), saving::cancel, color = ink)
    }
    saving.told?.let { (told, _) -> Words(told, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, Type.small) }
}
