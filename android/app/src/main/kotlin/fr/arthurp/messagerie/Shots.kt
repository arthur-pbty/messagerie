package fr.arthurp.messagerie

import android.app.Activity
import android.content.ClipData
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

/** Ajoute ce qui vient d'être pris. Le moteur en garde une copie chiffrée, et l'original s'efface. */
fun Writing.take(session: Session, context: Context, shot: File) {
    val name = if (shot.isFilm) "video.mp4" else "photo.jpg"
    chosen += Chosen(name, session) {
        try {
            prepare(context.contentResolver, Uri.fromFile(shot), name, asIs = false)
        } finally {
            val _ = shot.delete()
        }
    }
}
