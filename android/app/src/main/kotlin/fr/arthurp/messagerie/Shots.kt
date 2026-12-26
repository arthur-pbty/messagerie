package fr.arthurp.messagerie

import android.app.Activity
import android.content.ClipData
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.MediaStore
import androidx.activity.result.contract.ActivityResultContract
import androidx.core.content.FileProvider
import java.io.File
import java.util.concurrent.TimeUnit

/** Ce que le moteur accepte d'envoyer. */
private const val LARGEST = 100L * 1024 * 1024

private val Context.shots get() = File(cacheDir, "shots")

/** Un fichier à prêter à l'app photo du téléphone : elle ne voit que lui, le temps de la prise. */
fun Context.lend(film: Boolean): File {
    val _ = shots.mkdirs()
    return File(shots, "${System.nanoTime()}.${if (film) "mp4" else "jpg"}")
}

/** Ceux d'une prise jamais finie. Les récents servent peut-être encore : l'app photo a pu nous faire fermer. */
fun Context.forgetShots() {
    val old = System.currentTimeMillis() - TimeUnit.DAYS.toMillis(1)
    shots.listFiles { file -> file.lastModified() < old }?.forEach { it.delete() }
}

private val File.isFilm get() = extension == "mp4"

/** Ouvre l'app photo du téléphone, qui écrit dans ce fichier. Rend `false` si la personne renonce. */
class Shoot : ActivityResultContract<File, Boolean>() {
    override fun createIntent(context: Context, input: File): Intent {
        val place = FileProvider.getUriForFile(context, "${context.packageName}.shots", input)
        val action = if (input.isFilm) MediaStore.ACTION_VIDEO_CAPTURE else MediaStore.ACTION_IMAGE_CAPTURE
        return Intent(action).apply {
            putExtra(MediaStore.EXTRA_OUTPUT, place)
            if (input.isFilm) putExtra(MediaStore.EXTRA_SIZE_LIMIT, LARGEST)
            // Android le faisait seul ; il cessera.
            clipData = ClipData.newRawUri("", place)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        }
    }

    override fun parseResult(resultCode: Int, intent: Intent?) = resultCode == Activity.RESULT_OK
}

/**
 * Ajoute ce qui vient d'être pris. L'original n'existe nulle part ailleurs : il quitte
 * l'endroit prêté à l'app photo, et reste jusqu'à ce qu'il parte ou que la personne le retire.
 */
fun Writing.take(session: Session, resolver: ContentResolver, conversation: String, shot: File) {
    val place = File(session.originals, conversation)
    val _ = place.mkdirs()
    val original = File(place, shot.name).takeIf(shot::renameTo) ?: shot
    chosen += original.chosen(session, resolver)
}

/** Reprend ce qui attendait encore quand l'app s'est fermée. */
fun Writing.recover(session: Session, resolver: ContentResolver, conversation: String) {
    if (recovered) return
    recovered = true
    val waiting = File(session.originals, conversation).listFiles().orEmpty().sorted()
    // La réponse de l'app photo peut passer devant.
    val lost = waiting - chosen.mapNotNull { it.original }.toSet()
    chosen = lost.take(MOST_AT_ONCE - chosen.size).map { it.chosen(session, resolver) } + chosen
}

private fun File.chosen(session: Session, resolver: ContentResolver) =
    Chosen(if (isFilm) "video.mp4" else "photo.jpg", session, this) {
        prepare(resolver, Uri.fromFile(this@chosen), it.name, asIs = false)
    }
