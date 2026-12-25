package fr.arthurp.messagerie

import android.content.ContentResolver
import android.content.ContentValues
import android.graphics.Bitmap
import android.graphics.drawable.Drawable
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import androidx.annotation.RequiresApi
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.input.insert
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.error
import fr.arthurp.messagerie.engine.Contents
import fr.arthurp.messagerie.engine.Failure
import fr.arthurp.messagerie.engine.File
import fr.arthurp.messagerie.engine.FileKind
import fr.arthurp.messagerie.engine.ImageFormat
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.screens.Moving
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Au-delà, elle remplirait la mémoire : elle s'enregistre. */
private const val LARGEST_DRAWN = 40L * 1024 * 1024

/** Le fichier d'un message à l'écran : à demander, en route, ou là. */
class Shelved(
    private val session: Session,
    private val conversation: String,
    private val message: Message,
    val file: File,
) {
    var arriving by mutableStateOf(false)
        private set

    /** Le code de l'erreur. */
    var failure by mutableStateOf<String?>(null)
        private set

    /** Annuler le travail qui l'appelle arrête le transfert, qui reprendra au même endroit. */
    suspend fun load(): Boolean {
        if (here()) return true
        arriving = true
        try {
            failure = session.attempt { download(conversation, message) }
        } finally {
            arriving = false
            session.progress -= file.id
        }
        return failure == null
    }

    private suspend fun here(): Boolean = open()?.close() != null

    /** De quoi le lire, à refermer. `null` : il n'est pas ici. */
    suspend fun open(): Contents? = withContext(Dispatchers.IO) { session.ask { contents(file) } }

    /** Ce qu'il montre, s'il est ici. */
    suspend fun drawn(side: Int): Drawn {
        val moving = (file.kind as? FileKind.Image)?.format == ImageFormat.GIF
        val contents = open() ?: return Drawn.Absent
        return withContext(Dispatchers.IO) {
            contents.use {
                if (it.size() > LARGEST_DRAWN) return@use Drawn.Broken
                val bytes = try {
                    ByteArrayOutputStream(it.size().toInt()).apply { it.copyTo(this) }.toByteArray()
                } catch (_: Failure.Refused) {
                    return@use Drawn.Broken
                } catch (_: OutOfMemoryError) {
                    return@use Drawn.Broken
                }
                val source = ImageSource.of(bytes)
                (if (moving) decodeMoving(source)?.let(Drawn::Moving) else null)
                    ?: decode(source, side, MOST_PIXELS)?.let(Drawn::Still)
                    ?: Drawn.Broken
            }
        }
    }
}

sealed interface Drawn {
    /** Pas encore sur ce téléphone. */
    data object Absent : Drawn

    /** Ce téléphone ne sait pas la montrer, ou elle est piégée. */
    data object Broken : Drawn

    class Still(val image: Bitmap) : Drawn

    class Moving(val image: Drawable) : Drawn
}

/** Où le trouver ensuite. */
enum class Kept { Gallery, Downloads }

/** Écrit ce fichier hors de l'app, où les autres apps le voient. */
@RequiresApi(Build.VERSION_CODES.Q)
fun export(resolver: ContentResolver, contents: Contents, file: File): Kept {
    val (place, folder) = when (file.kind) {
        is FileKind.Image -> MediaStore.Images.Media.EXTERNAL_CONTENT_URI to Environment.DIRECTORY_PICTURES
        is FileKind.Video -> MediaStore.Video.Media.EXTERNAL_CONTENT_URI to Environment.DIRECTORY_MOVIES
        else -> MediaStore.Downloads.EXTERNAL_CONTENT_URI to Environment.DIRECTORY_DOWNLOADS
    }
    val gallery = file.kind is FileKind.Image || file.kind is FileKind.Video
    val told = ContentValues().apply {
        put(MediaStore.MediaColumns.DISPLAY_NAME, file.name)
        put(MediaStore.MediaColumns.MIME_TYPE, fileType(file))
        put(MediaStore.MediaColumns.RELATIVE_PATH, if (gallery) "$folder/Messagerie" else folder)
        put(MediaStore.MediaColumns.IS_PENDING, 1)
    }
    val uri = try {
        resolver.insert(place, told)
    } catch (_: IllegalStateException) {
        // Android renonce après trop de fichiers du même nom.
        told.put(MediaStore.MediaColumns.DISPLAY_NAME, "${System.currentTimeMillis()}-${file.name}")
        resolver.insert(place, told)
    } ?: throw IOException()
    try {
        write(resolver, contents, uri)
        told.clear()
        told.put(MediaStore.MediaColumns.IS_PENDING, 0)
        val _ = resolver.update(uri, told, null, null)
    } catch (error: Throwable) {
        val _ = resolver.delete(uri, null, null)
        throw error
    }
    return if (gallery) Kept.Gallery else Kept.Downloads
}

fun write(resolver: ContentResolver, contents: Contents, uri: Uri) =
    (resolver.openOutputStream(uri) ?: throw IOException()).use(contents::copyTo)

/** Le nom vient de l'ami : il ne doit pas faire passer autre chose pour une image. */
fun fileType(file: File): String = when (val kind = file.kind) {
    is FileKind.Image -> "image/${kind.format.name.lowercase(Locale.ROOT)}"
    is FileKind.Video -> typeOf(file.name).takeIf { it.startsWith("video/") } ?: "video/mp4"
    is FileKind.Voice -> typeOf(file.name).takeIf { it.startsWith("audio/") } ?: "audio/mp4"
    is FileKind.Other -> typeOf(file.name)
}
