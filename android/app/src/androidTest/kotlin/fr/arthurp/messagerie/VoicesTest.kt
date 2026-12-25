package fr.arthurp.messagerie

import android.Manifest
import androidx.test.platform.app.InstrumentationRegistry
import fr.arthurp.messagerie.engine.FileKind
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** Les messages vocaux. */
class VoicesTest {
    private val phone = Phone()

    @get:Rule
    val rule = phone.rule

    private fun allow() = InstrumentationRegistry.getInstrumentation().uiAutomation
        .grantRuntimePermission(app.packageName, Manifest.permission.RECORD_AUDIO)

    /** Rien n'est resté en clair. */
    private fun clean() = phone.until("plus de vocal en clair") {
        phone.files().none { it.name.endsWith(".m4a") }
    }

    /** Un seul essai : une autorisation donnée ne se reprend pas sans fermer l'app. */
    @Test
    fun aVoiceIsRecordedAndSent() {
        val tom = phone.with("Tom")
        if (!allowed()) {
            phone.shell("pm set-permission-flags ${app.packageName} ${Manifest.permission.RECORD_AUDIO} user-fixed")
            phone.tap("Message vocal")
            phone.sees("L'app n'a pas accès au micro")
            phone.shell("pm clear-permission-flags ${app.packageName} ${Manifest.permission.RECORD_AUDIO} user-fixed")
        }
        allow()
        phone.tap("Message vocal")
        phone.until("deux secondes") { phone.shown("Enregistrement") == "0:02" }
        phone.tap("Envoyer")
        val (file, bytes) = tom.file(0)
        val voice = file.kind as FileKind.Voice
        assertTrue("${voice.seconds}", voice.seconds in 1u..4u)
        assertEquals(BARS, voice.bars.size)
        assertEquals("ftyp", String(bytes, 4, 4))
        phone.seesNamed("Toi\u00A0: Message vocal, 0:0")
        clean()

        phone.tap("Message vocal")
        phone.until("une seconde") { phone.shown("Enregistrement") == "0:01" }
        phone.tap("Annuler")
        phone.seesNamed("Ton message")
        clean()

        // Partir sans décider : le vocal attend.
        phone.tap("Message vocal")
        phone.until("une seconde") { phone.shown("Enregistrement") == "0:01" }
        phone.leave()
        phone.comeBack()
        phone.sees("Message vocal")
        clean()
        phone.tap("Envoyer")
        assertEquals("vocal.m4a", tom.file(1).first.name)
    }

    private fun allowed() = app.checkSelfPermission(Manifest.permission.RECORD_AUDIO) ==
        android.content.pm.PackageManager.PERMISSION_GRANTED

    @Test
    fun voicesPlayOneAtATime() {
        val tom = phone.with("Tom")
        val sound = phone.asset("film.mp4")
        tom.sendFile("vocal.m4a", FileKind.Voice(3u, List(BARS) { it * 5 }), sound)
        phone.seesNamed("Tom\u00A0: Message vocal, 0:03")
        phone.tap("Écouter")
        phone.until("le son avance") { (phone.session.sound?.position ?: 0f) > 0.4f }
        phone.tap("Vitesse 1×")
        phone.seesNamed("Vitesse 1,5×")
        phone.tap("Pause")
        phone.reach("Avancer", 2f)
        phone.until("plus loin") { (phone.session.sound?.position ?: 0f) >= 2f }
        val first = phone.session.sound!!.id

        tom.sendFile("vocal.m4a", FileKind.Voice(3u, emptyList()), sound)
        phone.tapLast("Écouter", 2)
        phone.until("le second") { phone.session.sound.let { it != null && it.id != first && it.playing } }
        phone.until("la fin") { phone.session.sound?.playing == false }
        phone.tap("Retour")
        phone.until("plus de son") { phone.session.sound == null }
    }

    @Test
    fun aBrokenVoiceIsAFile() {
        val tom = phone.with("Tom")
        tom.sendFile("vocal.m4a", FileKind.Voice(3u, emptyList()), ByteArray(2_000) { 9 })
        phone.tap("Écouter")
        phone.sees("Ton téléphone ne sait pas lire ce message vocal.")
        phone.seesNamed("Enregistrer vocal.m4a")
    }

    @Test
    fun aVoiceLeftByAClosedAppIsErased() {
        val left = phone.fileOf("vocal-1.m4a", ByteArray(10))
        phone.start()
        phone.sees("Créer un compte")
        assertTrue(!File(left.path).exists())
    }
}
