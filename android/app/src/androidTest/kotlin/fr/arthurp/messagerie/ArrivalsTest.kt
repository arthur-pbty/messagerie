package fr.arthurp.messagerie

import android.Manifest
import android.graphics.Bitmap
import android.graphics.Color
import android.hardware.camera2.CameraManager
import androidx.test.platform.app.InstrumentationRegistry
import fr.arthurp.messagerie.engine.newDeviceName
import fr.arthurp.messagerie.engine.scan
import java.util.concurrent.CopyOnWriteArraySet
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test

/** Entrer dans un compte en montrant un QR code à un téléphone déjà connecté. */
class ArrivalsTest {
    private val phone = Phone()

    @get:Rule
    val rules = phone.rule
    private val automation get() = InstrumentationRegistry.getInstrumentation().uiAutomation

    private val cameras = app.getSystemService(CameraManager::class.java)

    /** Celles dont quelqu'un se sert. */
    private val busy = CopyOnWriteArraySet<String>()
    private val watch = object : CameraManager.AvailabilityCallback() {
        override fun onCameraAvailable(camera: String) {
            busy -= camera
        }

        override fun onCameraUnavailable(camera: String) {
            busy += camera
        }
    }

    @Before
    fun allow() {
        automation.grantRuntimePermission(app.packageName, Manifest.permission.CAMERA)
        cameras.registerAvailabilityCallback(app.mainExecutor, watch)
    }

    @After
    fun stopWatching() = cameras.unregisterAvailabilityCallback(watch)

    private fun read(picture: Bitmap): String? {
        val (width, height) = picture.width to picture.height
        val points = IntArray(width * height)
        picture.copy(Bitmap.Config.ARGB_8888, false).getPixels(points, 0, width, 0, 0, width, height)
        val light = ByteArray(points.size) { Color.green(points[it]).toByte() }
        return scan(light, width.toUInt(), height.toUInt(), width.toUInt())
    }

    /** Ce code, tel que la caméra le lirait. */
    private fun textOf(squares: List<List<Boolean>>): String {
        val (side, margin) = 6 to 4
        val size = (squares.size + 2 * margin) * side
        val light = ByteArray(size * size) {
            val (x, y) = it % size / side - margin to it / size / side - margin
            if (squares.getOrNull(y)?.getOrNull(x) == true) 0 else -1
        }
        return scan(light, size.toUInt(), size.toUInt(), size.toUInt())!!
    }

    private fun scanned(text: String): Boolean {
        var known = false
        phone.onMain { known = phone.session.scanned(text) }
        return known
    }

    private fun openScanner() {
        phone.tap("Connecter un appareil")
        phone.seesNamed("Image de la caméra")
    }

    @Test
    fun a_new_phone_shows_its_code_to_a_connected_one() {
        val old = Friend("Léa")
        phone.tap("J'ai déjà un compte")
        phone.tap("Me connecter avec un QR code")
        phone.seesNamed("QR code de cet appareil")
        phone.sees("Encore ")
        assertTrue("l'écran s'éteindrait", phone.staysOn())
        var text: String? = null
        phone.until("un code lisible") {
            text = read(automation.takeScreenshot())
            text != null
        }
        assertFalse(newDeviceName(text!!).isNullOrEmpty())
        // Rangé un moment : il entre en revenant.
        phone.leave()
        runBlocking { old.engine.welcome(text!!, PASSWORD) }
        phone.comeBack()
        phone.sees("Il n'y a encore personne ici.")
        assertEquals(old.id, phone.session.account!!.id)
        phone.start()
        phone.sees("Il n'y a encore personne ici.")
    }

    @Test
    fun a_scanned_device_enters_this_account_once() {
        val id = phone.signUp("Léa")
        phone.tap("Mon compte")
        openScanner()
        val new = Visitor()
        val waiting = runBlocking { new.engine.arrive() }
        val text = textOf(waiting.code())
        assertTrue(scanned(text))
        phone.sees("«\u00A0Nouveau\u00A0» pourra lire tes messages et en envoyer à ta place.")
        phone.until("capture interdite") { phone.isSecret() }
        phone.write("Mot de passe", "pas le bon du tout")
        phone.tap("Connecter")
        phone.sees("Mot de passe incorrect.")
        assertEquals(null, runBlocking { new.engine.collect(waiting) })
        phone.write("Mot de passe", PASSWORD)
        phone.tap("Connecter")
        phone.sees("«\u00A0Nouveau\u00A0» est connecté à ton compte.")
        phone.sees("Cet appareil")
        phone.sees("Déconnecter")
        assertEquals(id, runBlocking { new.engine.collect(waiting) }!!.id)

        openScanner()
        assertTrue(scanned(text))
        phone.write("Mot de passe", PASSWORD)
        phone.tap("Connecter")
        phone.sees("Ce code a expiré ou a déjà servi.")
        phone.sees("Cet appareil")
    }

    @Test
    fun the_link_of_a_friend_opens_and_other_codes_do_nothing() {
        phone.signUp("Léa")
        phone.tap("Mon compte")
        openScanner()
        for (other in listOf("https://example.org", "https://example.org/#ami/abc", "messagerie-appareil-1 abc", "")) assertFalse(other, scanned(other))
        phone.seesNamed("Image de la caméra")
        assertTrue(scanned(Friend("Tom").link()))
        phone.sees("Tom t'invite à discuter.")
        phone.until("la caméra fermée") { busy.isEmpty() }
        phone.tap("Accepter")
        phone.sees("Vous êtes amis. Écris le premier message.")
    }

    /** `android/tests.sh` met le QR code d'un autre site devant la caméra. */
    @Test
    fun the_camera_reads_codes_and_closes_with_the_screen() {
        phone.signUp("Léa")
        phone.tap("Mon compte")
        openScanner()
        phone.sees("Ce n'est pas le bon code.")
        assertEquals(1, busy.size)
        phone.leave()
        phone.away("la caméra fermée") { busy.isEmpty() }
        phone.comeBack()
        phone.sees("Ce n'est pas le bon code.")
        phone.until("la caméra rouverte") { busy.isNotEmpty() }
        assertTrue("l'écran s'éteindrait", phone.staysOn())
        phone.tap("Retour")
        phone.sees("Cet appareil")
        phone.until("la caméra fermée") { busy.isEmpty() }
    }

    /** Fermée pendant qu'elle s'ouvre, elle ne doit ni figer l'écran ni rester allumée. */
    @Test
    fun a_hesitating_person_leaves_no_camera_open() {
        phone.signUp("Léa")
        phone.tap("Mon compte")
        repeat(4) {
            phone.sees("Cet appareil")
            phone.onMain { phone.session.go(Screen.Scan) }
            Thread.sleep(120L * it)
            phone.onMain { phone.session.back() }
        }
        phone.sees("Cet appareil")
        phone.until("la caméra fermée") { busy.isEmpty() }
        openScanner()
        phone.sees("Ce n'est pas le bon code.")
        assertEquals(1, busy.size)
    }

    /** Les deux ne peuvent pas s'en servir à la fois. */
    @Test
    fun a_call_takes_the_camera_first() {
        val tom = phone.with("Tom")
        phone.tap("Retour")
        phone.tap("Mon compte")
        openScanner()
        phone.until("la caméra ouverte") { busy.isNotEmpty() }
        tom.does { call(it, false) }
        phone.sees("Termine ton appel pour utiliser la caméra ici.")
        phone.until("la caméra fermée") { busy.isEmpty() }
        phone.tap("Refuser")
        phone.seesNamed("Image de la caméra")
    }
}
