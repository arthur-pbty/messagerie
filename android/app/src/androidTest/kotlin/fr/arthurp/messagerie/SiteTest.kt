package fr.arthurp.messagerie

import android.Manifest
import androidx.test.platform.app.InstrumentationRegistry
import java.util.concurrent.atomic.AtomicInteger
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test

/** L'app et le site s'appellent. L'autre moitié est dans `web/tests/e2e/android.spec.ts`. */
class SiteTest {
    private val phone = Phone()

    @get:Rule
    val rules = phone.rule
    private val secret = InstrumentationRegistry.getArguments().getString("site")

    @Before
    fun onlyWithTheSite() = assumeTrue(secret != null)

    @Test
    fun the_app_and_the_site_call_each_other() {
        val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
        listOf(Manifest.permission.RECORD_AUDIO, Manifest.permission.CAMERA, Manifest.permission.POST_NOTIFICATIONS)
            .forEach { automation.grantRuntimePermission(app.packageName, it) }
        phone.signUp("Léa")
        phone.follow("https://messagerie.arthurp.fr/$secret")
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
