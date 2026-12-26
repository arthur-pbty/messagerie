package fr.arthurp.messagerie.trial

import android.content.ContentValues
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import android.provider.MediaStore
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import java.io.ByteArrayOutputStream
import java.util.regex.Pattern
import org.junit.Assume.assumeTrue
import org.junit.Test

private const val APP = "fr.arthurp.messagerie.trial"
private const val LONGEST = 30_000L

/** L'app finale et le site ensemble. L'autre moitié est dans `web/tests/e2e/android.spec.ts`. */
class TrialTest {
    private val tools = InstrumentationRegistry.getInstrumentation()
    private val phone = UiDevice.getInstance(tools)
    private val here = tools.context

    /** Le lien d'ami de Zoé, que le site donne. */
    private val site = InstrumentationRegistry.getArguments().getString("site")

    @Test
    fun a_whole_evening() {
        assumeTrue(site != null)
        val _ = phone.executeShellCommand("pm clear $APP")
        for (right in listOf("RECORD_AUDIO", "CAMERA", "POST_NOTIFICATIONS")) {
            tools.uiAutomation.grantRuntimePermission(APP, "android.permission.$right")
        }
        open(Intent(Intent.ACTION_MAIN))
        tap("Créer un compte")
        write("Ton nom", "Léa")
        write("Mot de passe", "un mot de passe solide")
        tap("Créer mon compte")
        tap("J'ai noté mon ID et mon code de secours")
        tap("Continuer")
        open(Intent(Intent.ACTION_VIEW, Uri.parse("https://messagerie.arthurp.fr/$site")))
        tap("Accepter")
        sees("Bienvenue")
        write("Ton message", "Bonsoir")
        tap("Envoyer")

        val photo = photo()
        try {
            open(
                Intent(Intent.ACTION_SEND).setType("image/jpeg").putExtra(Intent.EXTRA_STREAM, photo)
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION),
            )
            sees("À qui l'envoyer")
            tap("Zoé")
            tap("Envoyer")
            sees("Belle photo")
        } finally {
            here.contentResolver.delete(photo, null, null)
        }

        tap("Visio")
        sees("Appel terminé")
        sees("Zoé t'appelle")
        tap("Répondre")
        sees("Appel terminé")

        // Fermée puis rouverte, elle relit ce qu'elle a chiffré.
        val _ = phone.executeShellCommand("am force-stop $APP")
        open(Intent(Intent.ACTION_MAIN))
        sees("Une nouvelle version de l'app est prête.")
        tap("Zoé")
        sees("Belle photo")
        sees("Bonsoir")
    }

    private fun open(intent: Intent) =
        here.startActivity(intent.setClassName(APP, "fr.arthurp.messagerie.MainActivity").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))

    /** Une photo de la galerie. */
    private fun photo(): Uri {
        val about = ContentValues().apply { put(MediaStore.MediaColumns.MIME_TYPE, "image/jpeg") }
        val place = here.contentResolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, about)!!
        val image = Bitmap.createBitmap(300, 200, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.RED) }
        here.contentResolver.openOutputStream(place)!!.use { check(image.compress(Bitmap.CompressFormat.JPEG, 90, it)) }
        return place
    }

    private fun ours() = By.pkg(APP)

    private fun find(name: String, field: Boolean = false): UiObject2 {
        val known = Pattern.compile("(?s).*${Pattern.quote(name)}.*")
        val ways = if (field) listOf(ours().clazz("android.widget.EditText").hasDescendant(By.desc(name)))
        else listOf(ours().text(known), ours().desc(known))
        val end = System.currentTimeMillis() + LONGEST
        while (System.currentTimeMillis() < end) {
            ways.firstNotNullOfOrNull { phone.wait(Until.findObject(it), 500) }?.let { return it }
        }
        val shown = ByteArrayOutputStream().also(phone::dumpWindowHierarchy).toString()
        val words = Regex("(?:text|content-desc)=\"([^\"]+)\"").findAll(shown).map { it.groupValues[1] }.toList()
        throw AssertionError("jamais vu : $name, mais $words")
    }

    private fun sees(text: String) {
        val _ = find(text)
    }

    private fun tap(name: String) = find(name).click()

    private fun write(field: String, text: String) {
        find(field, field = true).text = text
    }
}
