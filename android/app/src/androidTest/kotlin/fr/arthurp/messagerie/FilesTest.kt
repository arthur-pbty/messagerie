package fr.arthurp.messagerie

import android.content.ContentProvider
import android.content.ContentResolver
import android.content.ContentValues
import android.database.Cursor
import android.database.MatrixCursor
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.net.Uri
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import android.provider.OpenableColumns
import androidx.exifinterface.media.ExifInterface
import androidx.test.platform.app.InstrumentationRegistry
import fr.arthurp.messagerie.engine.FileKind
import fr.arthurp.messagerie.engine.ImageFormat
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicBoolean
import java.util.zip.CRC32
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** Les photos, les vidéos et les fichiers. */
class FilesTest {
    private val phone = Phone()

    @get:Rule
    val rule = phone.rule

    /** Rouge à gauche, bleue à droite. */
    private fun picture(width: Int, height: Int): ByteArray {
        val image = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        image.eraseColor(Color.BLUE)
        android.graphics.Canvas(image).clipRect(0, 0, width / 2, height)
        val left = IntArray(width / 2 * height) { Color.RED }
        image.setPixels(left, 0, width / 2, 0, 0, width / 2, height)
        return ByteArrayOutputStream().apply { check(image.compress(Bitmap.CompressFormat.JPEG, 90, this)) }.toByteArray()
    }

    @Test
    fun aPhotoLeavesUprightLighterAndWithoutItsPlace() {
        val tom = phone.with("Tom")
        val photo = phone.fileOf("IMG_1.jpg", picture(3_000, 2_000))
        ExifInterface(photo).apply {
            setAttribute(ExifInterface.TAG_ORIENTATION, "${ExifInterface.ORIENTATION_ROTATE_90}")
            setLatLong(48.85, 2.35)
            saveAttributes()
        }
        assertTrue(phone.choose(photo))
        phone.write("Ton message", "Regarde")
        phone.tap("Envoyer")
        phone.seesNamed("Toi\u00A0: Photo")
        val (file, bytes) = tom.file(0)
        val kind = file.kind as FileKind.Image
        assertEquals(ImageFormat.JPEG, kind.format)
        assertEquals("photo.jpg", file.name)
        assertEquals(1_707u to 2_560u, kind.width to kind.height)
        assertNull(ExifInterface(bytes.inputStream()).latLong)
        val seen = BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
        assertEquals(1_707 to 2_560, seen.width to seen.height)
        // Tournée d'un quart de tour : la gauche est en haut.
        assertTrue(Color.red(seen.getPixel(800, 200)) > 200)
        assertTrue(Color.blue(seen.getPixel(800, 2_300)) > 200)
        assertEquals("Regarde", tom.messages().last().text)

        phone.tap("Toi\u00A0: Photo")
        phone.tap("Fermer")
    }

    @Test
    fun aGifStaysTheSameAndSeveralFilesLeaveInOrder() {
        val tom = phone.with("Tom")
        val gif = phone.asset("anime.gif")
        val note = phone.fileOf("note.txt", "bonjour".toByteArray())
        val extra = phone.fileOf("non.txt", "non".toByteArray())
        assertTrue(phone.choose(phone.fileOf("drôle.gif", gif)))
        assertTrue(phone.choose(note, extra, phone.fileOf("vide.bin", ByteArray(0)), asIs = true))
        phone.tap("Retirer non.txt")
        phone.write("Ton message", "Voilà")
        phone.tap("Envoyer")
        tom.receives("Voilà")
        val (first, bytes) = tom.file(0)
        assertEquals(ImageFormat.GIF, (first.kind as FileKind.Image).format)
        assertArrayEquals(gif, bytes)
        assertEquals("note.txt", tom.file(1).first.name)
        assertEquals("bonjour", String(tom.file(1).second))
        assertEquals(0L, tom.file(2).first.size)
        assertEquals(listOf("", "", "", "Voilà"), tom.messages().map { it.text })
        phone.seesNamed("note.txt")
    }

    @Test
    fun aSlowFileLeavesOnceWithAllThatWasWritten() {
        val tom = phone.with("Tom")
        val ready = CompletableDeferred<Unit>()
        phone.onMain {
            val session = phone.session
            session.drafts.values.single().chosen += Chosen("lent.txt", session) {
                ready.await()
                Ready(keep("lent.txt", FileKind.Other) { "lent".byteInputStream() })
            }
        }
        phone.write("Ton message", "Avant")
        phone.tap("Envoyer")
        phone.until("rien à toucher") { !phone.isEnabled("Envoyer") }
        phone.write("Ton message", "Avant et après")
        phone.tap("Retour")
        phone.tapText("Tom")
        phone.sees("lent.txt")
        assertFalse(phone.isEnabled("Envoyer"))
        val _ = ready.complete(Unit)
        tom.receives("Avant et après")
        assertEquals("lent.txt", tom.file(0).first.name)
        phone.until("plus rien d'écrit") { phone.session.drafts.values.single().isEmpty }

        // Un second envoi, une fois le premier parti, à côté de lui.
        phone.choose(phone.fileOf("suite.txt", ByteArray(3)), asIs = true)
        phone.tap("Envoyer")
        assertEquals("suite.txt", tom.file(1).first.name)
        phone.seesNamed("lent.txt")
        phone.seesNamed("suite.txt")
        assertEquals(2, tom.messages().size)
    }

    @Test
    fun aVideoIsVisibleAfterAVoice() {
        val tom = phone.with("Tom")
        val film = phone.asset("film.mp4")
        tom.sendFile("vocal.m4a", FileKind.Voice(3u, emptyList()), film)
        phone.tap("Écouter")
        phone.until("la voix") { phone.session.sound?.playing == true }
        val voice = phone.session.sound!!.id
        tom.sendFile("film.mp4", FileKind.Video(320u, 240u, ""), film)
        phone.tap("Tom\u00A0: Vidéo")
        phone.until("le film") { phone.session.sound.let { it != null && it.id != voice && it.position > 0.5f } }
        // Sur un téléphone très occupé, l'image arrive un peu après le son.
        phone.until("l'image du film") {
            val seen = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
            (1..9).map { seen.getPixel(seen.width * it / 10, seen.height * 45 / 100) }.toSet().size > 3
        }
    }

    /** L'app qui le prête peut mettre longtemps à répondre : la nôtre se figerait. */
    @Test
    fun theNameOfAFileIsAskedAside() {
        val tom = phone.with("Tom")
        val note = phone.fileOf("vrai.txt", "bonjour".toByteArray())
        val froze = AtomicBoolean()
        val slow = ContentResolver.wrap(object : ContentProvider() {
            override fun query(uri: Uri, columns: Array<String>?, what: String?, with: Array<String>?, order: String?): Cursor {
                if (Looper.getMainLooper().isCurrentThread) froze.set(true)
                return MatrixCursor(arrayOf(OpenableColumns.DISPLAY_NAME)).apply { addRow(arrayOf("note.txt")) }
            }

            override fun openFile(uri: Uri, mode: String) = ParcelFileDescriptor.open(note, ParcelFileDescriptor.MODE_READ_ONLY)
            override fun onCreate() = true
            override fun getType(uri: Uri) = "text/plain"
            override fun insert(uri: Uri, values: ContentValues?) = null
            override fun delete(uri: Uri, what: String?, with: Array<String>?) = 0
            override fun update(uri: Uri, values: ContentValues?, what: String?, with: Array<String>?) = 0
        })
        phone.onMain {
            val _ = phone.session.drafts.values.single().choose(phone.session, slow, listOf(Uri.parse("content://lent/1")), asIs = true)
        }
        phone.sees("note.txt")
        phone.tap("Envoyer")
        val (file, bytes) = tom.file(0)
        assertEquals("note.txt", file.name)
        assertEquals("bonjour", String(bytes))
        assertFalse(froze.get())
    }

    @Test
    fun tooManyTooHeavyOrUnreadable() {
        phone.with("Tom")
        val notes = Array(11) { phone.fileOf("$it.txt", ByteArray(1)) }
        assertFalse(phone.choose(*notes, asIs = true))
        phone.sees("9.txt")
        phone.seesNot("10.txt")
        repeat(10) { phone.tap("Retirer $it.txt") }

        val heavy = File(phone.fileOf("lourd.bin", ByteArray(0)).path)
        java.io.RandomAccessFile(heavy, "rw").use { it.setLength(101L * 1024 * 1024) }
        phone.choose(heavy, asIs = true)
        phone.sees("Ce fichier est trop lourd")
        phone.seesNot("lourd.bin")

        phone.choose(phone.fileOf("vieille.heic", ByteArray(500) { 1 }))
        phone.sees("Ton téléphone ne sait pas lire la photo vieille.heic")
        phone.tap("Envoyer")
        phone.seesNamed("vieille.heic")
    }

    @Test
    fun aReceivedPhotoIsShownAndATrappedOneIsNot() {
        val tom = phone.with("Tom")
        val kind = FileKind.Image(ImageFormat.JPEG, 400u, 300u, "")
        tom.sendFile("photo.jpg", kind, picture(400, 300), "La mer")
        phone.until("la photo dessinée") { phone.session.pictures.size() > 0 }
        phone.tap("Tom\u00A0: Photo")
        phone.tap("Enregistrer")
        phone.sees("Enregistré dans ta galerie.")
        phone.tap("Fermer")

        // 30 000 pixels de côté dans quelques octets.
        tom.sendFile("piège.png", FileKind.Image(ImageFormat.PNG, 100u, 100u, "AAAA"), trap())
        phone.sees("Ton téléphone ne sait pas montrer cette image.")
        phone.seesNamed("Enregistrer piège.png")
    }

    private fun trap(): ByteArray {
        val out = ByteArrayOutputStream()
        out.write(byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A))
        fun chunk(type: String, data: ByteArray) {
            val named = type.toByteArray() + data
            val sum = CRC32().apply { update(named) }.value.toInt()
            out.write(ByteBuffer.allocate(4).putInt(data.size).array() + named + ByteBuffer.allocate(4).putInt(sum).array())
        }
        chunk("IHDR", ByteBuffer.allocate(13).putInt(30_000).putInt(30_000).put(byteArrayOf(8, 2, 0, 0, 0)).array())
        chunk("IDAT", ByteArrayOutputStream().apply { java.util.zip.DeflaterOutputStream(this).use { it.write(ByteArray(100)) } }.toByteArray())
        chunk("IEND", ByteArray(0))
        return out.toByteArray()
    }

    @Test
    fun aFileIsSavedOnThePhone() {
        val tom = phone.with("Tom")
        val name = "papier ${System.nanoTime()}.txt"
        tom.sendFile(name, FileKind.Other, "important".toByteArray())
        phone.tap("Enregistrer $name, 9\u00A0octets")
        phone.sees("Enregistré dans tes téléchargements.")
        val resolver = app.contentResolver
        val found = resolver.query(
            MediaStore.Downloads.EXTERNAL_CONTENT_URI, arrayOf(MediaStore.MediaColumns._ID),
            "${MediaStore.MediaColumns.DISPLAY_NAME} = ?", arrayOf(name), null,
        )!!.use {
            assertTrue(it.moveToFirst())
            android.content.ContentUris.withAppendedId(MediaStore.Downloads.EXTERNAL_CONTENT_URI, it.getLong(0))
        }
        assertEquals("important", resolver.openInputStream(found)!!.use { String(it.readBytes()) })
        assertEquals(1, resolver.delete(found, null, null))
    }

    @Test
    fun aVideoIsSentAndPlayed() {
        val tom = phone.with("Tom")
        val film = phone.asset("film.mp4")
        phone.choose(phone.fileOf("vacances.mp4", film))
        phone.tap("Envoyer")
        val (file, bytes) = tom.file(0)
        val kind = file.kind as FileKind.Video
        assertEquals(160u to 120u, kind.width to kind.height)
        assertTrue(kind.preview.isNotEmpty())
        assertArrayEquals(film, bytes)

        tom.sendFile("film.mp4", FileKind.Video(160u, 120u, kind.preview), film, "Le mien")
        phone.tap("Tom\u00A0: Vidéo")
        phone.until("la vidéo avance") { (phone.session.sound?.position ?: 0f) > 0.5f }
        phone.tap("Pause")
        phone.tap("Fermer")
        phone.until("plus de son") { phone.session.sound == null }
    }

    @Test
    fun anOutgoingFileIsCancelledAndGivesItsTextBack() {
        val tom = phone.with("Tom")
        phone.offline {
            phone.sees("Pas de connexion")
            phone.choose(phone.fileOf("note.txt", ByteArray(3)), asIs = true)
            phone.write("Ton message", "Avec ça")
            phone.tap("Envoyer")
            phone.sees("Partira dès que")
            phone.tap("Annuler")
            phone.until("le texte rendu") { phone.value("Ton message") == "Avec ça" }
            phone.seesNot("note.txt")
        }
        phone.seesNot("Pas de connexion")
        phone.says("Après")
        tom.receives("Après")
        assertEquals(1, tom.messages().size)
    }
}
