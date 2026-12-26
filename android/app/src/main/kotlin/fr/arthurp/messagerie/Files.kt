package fr.arthurp.messagerie

import android.content.ContentResolver
import android.graphics.Bitmap
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.getOrNull
import fr.arthurp.messagerie.engine.Contents
import fr.arthurp.messagerie.engine.Engine
import fr.arthurp.messagerie.engine.Failure
import fr.arthurp.messagerie.engine.FileKind
import fr.arthurp.messagerie.engine.ImageFormat
import fr.arthurp.messagerie.engine.Prepared
import java.io.File
import java.io.FileNotFoundException
import java.io.InputStream
import java.io.OutputStream
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext

const val MOST_AT_ONCE = 10
private const val PIECE = 256 * 1024
private const val THUMBNAIL_SIDE = 256

/** Une grande photo prend beaucoup de mémoire, le temps de l'alléger. */
private val atOnce = Semaphore(2)

/** Un fichier prêt à partir. Le moteur le garde déjà, chiffré. */
class Ready(
    val file: Prepared,
    val thumbnail: Bitmap? = null,
    /** Une photo que ce téléphone ne sait pas lire : elle garderait son lieu. */
    val unreadable: Boolean = false,
)

/** Un fichier choisi, pas encore envoyé. */
class Chosen(
    name: String,
    private val session: Session,
    /** Pris par l'app elle-même : la personne n'en a pas d'autre exemplaire. */
    val original: File? = null,
    prepare: suspend Engine.(Chosen) -> Ready,
) {
    var name by mutableStateOf(name)
    var ready by mutableStateOf<Ready?>(null)
        private set

    /** Le code de l'erreur, s'il ne peut pas partir. */
    var failure by mutableStateOf<String?>(null)
        private set
    private val work = session.scope.launch { failure = session.attempt { ready = prepare(this@Chosen) } }

    suspend fun wait(): Ready? {
        work.join()
        return ready
    }

    /** Le moteur l'a mis dans ce qui doit partir. */
    fun sent() {
        val _ = original?.delete()
    }

    /** Il ne partira pas. */
    fun forget() {
        val _ = original?.delete()
        session.scope.launch {
            wait()?.let { session.attempt { forgetStored(it.file.stored.id) } }
        }
    }
}

/** `asIs` : sans l'alléger, ni en retirer le lieu. Rend `false` s'il y en avait trop. */
fun Writing.choose(session: Session, resolver: ContentResolver, files: List<Uri>, asIs: Boolean): Boolean {
    val room = MOST_AT_ONCE - chosen.size
    chosen += files.take(room).map { uri ->
        Chosen(uri.shortName, session) {
            // L'app qui le prête peut mettre longtemps à répondre.
            it.name = withContext(Dispatchers.IO) { nameOf(resolver, uri) }
            prepare(resolver, uri, it.name, asIs)
        }
    }
    return files.size <= room
}

private fun nameOf(resolver: ContentResolver, uri: Uri): String {
    val told = runCatching {
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { if (it.moveToFirst()) it.getString(0) else null }
    }
    return told.getOrNull() ?: uri.shortName
}

private val Uri.shortName get() = lastPathSegment?.substringAfterLast('/') ?: "fichier"

suspend fun Engine.prepare(resolver: ContentResolver, uri: Uri, name: String, asIs: Boolean): Ready =
    withContext(Dispatchers.IO) {
        atOnce.withPermit {
            try {
                val type = resolver.getType(uri) ?: typeOf(name)
                val picture = !asIs && type.startsWith("image/") && !type.startsWith("image/svg")
                val ready = when {
                    picture -> photo(resolver, uri, name)
                    !asIs && type.startsWith("video/") -> film(resolver, uri, name)
                    else -> null
                }
                ready ?: Ready(
                    keep(name, FileKind.Other) { resolver.openInputStream(uri) ?: throw FileNotFoundException() },
                    unreadable = picture,
                )
            } catch (known: Failure) {
                throw known
            } catch (_: Exception) {
                // L'app qui l'avait prêté peut le reprendre, ou se tromper de mille façons.
                throw Failure.Refused("invalid_file")
            } catch (_: OutOfMemoryError) {
                throw Failure.Refused("invalid_file")
            }
        }
    }

/** Une photo redessinée, allégée et à l'endroit. Un GIF reste tel quel, pour rester animé. */
private fun Engine.photo(resolver: ContentResolver, uri: Uri, name: String): Ready? {
    val source = ImageSource.of(resolver, uri)
    val image = decode(source, LARGEST_SIDE) ?: return null
    // Le type annoncé peut mentir.
    val gif = source.open().use { stream -> "GIF8".all { stream.read() == it.code } }
    val format = if (gif) ImageFormat.GIF else ImageFormat.JPEG
    val kind = FileKind.Image(format, image.width.toUInt(), image.height.toUInt(), image.preview())
    val file = if (gif) keep(name, kind, source.open) else keep("photo.jpg", kind) { image.jpeg().inputStream() }
    return Ready(file, image.shrunk(THUMBNAIL_SIDE))
}

/** Une vidéo telle quelle, avec sa première image pour aperçu. `null` si ce téléphone ne sait pas la lire. */
private fun Engine.film(resolver: ContentResolver, uri: Uri, name: String): Ready? {
    val reader = MediaMetadataRetriever()
    val image = try {
        resolver.openFileDescriptor(uri, "r")!!.use {
            reader.setDataSource(it.fileDescriptor)
            reader.frameAtTime
        }
    } catch (_: Exception) {
        null
    } finally {
        reader.release()
    } ?: return null
    val kind = FileKind.Video(image.width.toUInt(), image.height.toUInt(), image.preview())
    val file = keep(name, kind) { resolver.openInputStream(uri) ?: throw FileNotFoundException() }
    return Ready(file, image.shrunk(THUMBNAIL_SIDE))
}

/** Le moteur garde ce fichier, chiffré, en attendant l'envoi. */
fun Engine.keep(name: String, kind: FileKind, open: () -> InputStream): Prepared = store().use { storing ->
    open().use { stream ->
        val piece = ByteArray(PIECE)
        while (true) {
            val count = stream.read(piece)
            if (count < 0) break
            storing.write(if (count == piece.size) piece else piece.copyOf(count))
        }
    }
    Prepared(storing.finish(), name, kind)
}

/** Tout le contenu, morceau par morceau. */
fun Contents.copyTo(out: OutputStream) {
    var at = 0L
    while (true) {
        val piece = read(at, PIECE)
        if (piece.isEmpty()) return
        out.write(piece)
        at += piece.size
    }
}

/** Selon la fin de son nom. */
fun typeOf(name: String): String =
    MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase(Locale.ROOT))
        ?: "application/octet-stream"
