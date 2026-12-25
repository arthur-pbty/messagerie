package fr.arthurp.messagerie

import android.Manifest
import androidx.test.platform.app.InstrumentationRegistry
import java.util.concurrent.atomic.AtomicInteger
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test

/** L'app et le site ensemble. L'autre moitié est dans `web/tests/e2e/android.spec.ts`. */
class SiteTest {
    private val phone = Phone()

    @get:Rule
    val rules = phone.rule

    /** Ce que dit le site, s'il est là. */
    private val site = InstrumentationRegistry.getArguments().getString("site")

    @Before
    fun onlyWithTheSite() {
        assumeTrue(site != null)
        val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
        listOf(Manifest.permission.RECORD_AUDIO, Manifest.permission.CAMERA, Manifest.permission.POST_NOTIFICATIONS)
            .forEach { automation.grantRuntimePermission(app.packageName, it) }
    }

    /** Le site a mis son QR code devant la caméra. */
    @Test
    fun the_app_lets_the_site_in() {
        phone.signUp("Léa")
        phone.tap("Mon compte")
        phone.tap("Connecter un appareil")
        phone.sees("«\u00A0Chrome sur Linux\u00A0» pourra lire tes messages")
        phone.write("Mot de passe", PASSWORD)
        phone.tap("Connecter")
        phone.sees("«\u00A0Chrome sur Linux\u00A0» est connecté à ton compte.")
    }

    @Test
    fun the_app_and_the_site_call_each_other() {
        phone.signUp("Léa")
        phone.follow("https://messagerie.arthurp.fr/$site")
        phone.tap("Accepter")
        phone.tap("Visio")
        phone.seesNamed("Image de Zoé")
        val seen = AtomicInteger()
        phone.onMain { phone.session.calls.friend.showOn { seen.incrementAndGet() } }
        phone.until("les images de Zoé") { seen.get() > 30 }
        // Le temps que le site ait compté notre son et nos images.
        Thread.sleep(4_000)
        phone.tap("Couper le micro")
        Thread.sleep(3_000)
        phone.tap("Raccrocher")
        phone.sees("Appel terminé")
        // Il se ferme tout seul.
        phone.seesNot("Appel terminé")
        phone.sees("Zoé t'appelle")
        phone.tap("Répondre")
        phone.sees("0:0")
        phone.sees("Appel terminé")
    }
}
