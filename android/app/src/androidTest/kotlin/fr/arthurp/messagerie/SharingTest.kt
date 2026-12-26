package fr.arthurp.messagerie

import android.content.ContentValues
import android.content.Intent
import android.net.Uri
import android.provider.MediaStore
import androidx.core.content.FileProvider
import androidx.exifinterface.media.ExifInterface
import fr.arthurp.messagerie.engine.FileKind
import java.io.File
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** Ce qu'une autre app donne à envoyer. */
class SharingTest {
    private val phone = Phone()

    @get:Rule
    val rule = phone.rule
    private val lent = mutableListOf<Uri>()

    @After
    fun takeBack() = lent.forEach { app.contentResolver.delete(it, null, null) }

    /** Un fichier d'une autre app. */
    private fun other(name: String, type: String, contents: ByteArray): Uri {
        val about = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, name)
            put(MediaStore.MediaColumns.MIME_TYPE, type)
        }
        val place = app.contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, about)!!
        lent += place
        app.contentResolver.openOutputStream(place)!!.use { it.write(contents) }
        return place
    }

    private fun text(text: String) = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text)

    private fun file(place: Uri, type: String = "*/*") =
        Intent(Intent.ACTION_SEND).setType(type).putExtra(Intent.EXTRA_STREAM, place)

    private fun written() = phone.session.drafts.values.single().text.text.toString()

    @Test
    fun a_link_waits_for_a_friend_then_for_a_yes() {
        val tom = phone.with("Tom")
        phone.write("Ton message", "Regarde")
        phone.share(text("https://exemple.fr/recette"))
        phone.sees("À qui l'envoyer\u00A0?")
        phone.tapText("Tom")
        phone.until("les deux") { written() == "Regarde\nhttps://exemple.fr/recette" }
        assertTrue(tom.messages().isEmpty())
        phone.tap("Envoyer")
        tom.receives("Regarde\nhttps://exemple.fr/recette")
    }

    @Test
    fun photos_and_files_leave_as_if_chosen_here() {
        val tom = phone.with("Tom")
        val photo = phone.fileOf("plage.jpg", phone.asset("mer.jpg"))
        ExifInterface(photo).apply {
            setLatLong(48.85, 2.35)
            saveAttributes()
        }
        val both = arrayListOf(
            other("plage.jpg", "image/jpeg", photo.readBytes()), other("note.txt", "text/plain", "bonjour".toByteArray()),
        )
        phone.share(Intent(Intent.ACTION_SEND_MULTIPLE).setType("*/*").putParcelableArrayListExtra(Intent.EXTRA_STREAM, both))
        phone.tapText("Tom")
        phone.tap("Envoyer")
        val (sent, bytes) = tom.file(0)
        assertTrue(sent.kind is FileKind.Image)
        assertNull(ExifInterface(bytes.inputStream()).latLong)
        assertEquals("bonjour", String(tom.file(1).second))
    }

    @Test
    fun only_what_another_app_lends_is_read() {
        phone.with("Tom")
        val shot = app.lend(film = false).apply { writeBytes(ByteArray(3)) }
        val ours = FileProvider.getUriForFile(app, "${app.packageName}.shots", shot)
        val hidden = File(app.noBackupFilesDir, "key")
        val disguised = listOf("0@", "0%40").map { Uri.parse("content://$it${ours.authority}${ours.path}") }
        for (trap in listOf(ours, Uri.fromFile(hidden)) + disguised) {
            phone.share(file(trap))
            phone.sees("Messagerie ne peut pas lire ce que l'autre app lui a donné.")
            phone.seesNamed("Ton message")
            phone.onMain { phone.session.notice = null }
        }
        // Rien du tout, ou n'importe quoi.
        phone.share(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_STREAM, "pas une adresse"))
        phone.sees("Messagerie ne peut pas lire ce que l'autre app lui a donné.")
        assertTrue(phone.session.drafts.values.single().isEmpty)
        assertTrue(shot.delete())
    }

    @Test
    fun too_many_files_are_said() {
        phone.with("Tom")
        val note = other("note.txt", "text/plain", "bonjour".toByteArray())
        val many = ArrayList(List(11) { note })
        phone.share(Intent(Intent.ACTION_SEND_MULTIPLE).setType("text/plain").putParcelableArrayListExtra(Intent.EXTRA_STREAM, many))
        phone.tapText("Tom")
        phone.sees("10 fichiers à la fois, pas plus.")
        assertEquals(10, phone.session.drafts.values.single().chosen.size)
    }

    @Test
    fun a_friend_touched_twice_gets_it_once() {
        phone.with("Tom")
        phone.share(text("Une fois"))
        phone.sees("À qui l'envoyer\u00A0?")
        phone.onMain {
            val shared = (phone.session.screens.last() as Screen.Share).given!!
            repeat(2) { phone.session.give(shared, phone.session.conversations.single().id) }
        }
        assertEquals("Une fois", written())
    }

    @Test
    fun going_back_forgets_it() {
        phone.with("Tom")
        phone.share(text("Oublie"))
        phone.sees("À qui l'envoyer\u00A0?")
        phone.tap("Retour")
        phone.seesNamed("Ton message")
        assertEquals("", written())

        // Fermée par Android sur cet écran : ce que l'autre app prêtait n'est plus à nous.
        phone.share(text("Oublie aussi"))
        phone.sees("À qui l'envoyer\u00A0?")
        phone.killed()
        phone.sees("Tom")
        phone.seesNot("À qui l'envoyer\u00A0?")
    }

    @Test
    fun alone_or_without_an_account() {
        phone.share(text("Bonjour"))
        phone.sees("Connecte-toi, puis partage-le de nouveau.")
        phone.tap("Créer un compte")
        phone.write("Ton nom", "Léa")
        phone.write("Mot de passe", PASSWORD)
        phone.tap("Créer mon compte")
        // Le code de secours passe avant tout.
        phone.sees("Note ton ID et ton code de secours")
        phone.share(text("Bonjour"))
        phone.tap("J'ai noté mon ID et mon code de secours")
        phone.tap("Continuer")
        phone.sees("À qui l'envoyer\u00A0?")
        phone.sees("Ajoute d'abord un ami.")
        phone.tap("Ajouter un ami")
        val tom = Friend("Tom")
        tom.accept(phone.value("Ton lien"))
        phone.sees("Vous êtes amis. Écris le premier message.")
    }

    @Test
    fun an_app_opened_to_share_shows_the_friends_at_once() {
        val tom = phone.with("Tom")
        phone.start(text("Bonjour"))
        phone.tapText("Tom")
        phone.tap("Envoyer")
        tom.receives("Bonjour")
    }
}
