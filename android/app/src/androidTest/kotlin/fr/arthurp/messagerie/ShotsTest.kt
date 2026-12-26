package fr.arthurp.messagerie

import android.Manifest
import android.app.Activity
import android.app.Instrumentation.ActivityMonitor
import android.app.Instrumentation.ActivityResult
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.IntentFilter
import android.net.Uri
import android.os.Bundle
import android.provider.MediaStore
import androidx.core.content.IntentCompat
import androidx.exifinterface.media.ExifInterface
import androidx.test.platform.app.InstrumentationRegistry
import fr.arthurp.messagerie.engine.FileKind
import java.io.File
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test

/** Une photo ou une vidéo prise depuis une discussion. L'app photo est jouée par l'essai. */
class ShotsTest {
    private val phone = Phone()

    @get:Rule
    val rule = phone.rule
    private val tools = InstrumentationRegistry.getInstrumentation()

    /** Ce que l'app photo a reçu. */
    private var asked: Intent? = null
    private var monitors = emptyList<ActivityMonitor>()

    @Before
    fun allow() = tools.uiAutomation.grantRuntimePermission(app.packageName, Manifest.permission.CAMERA)

    @After
    fun putAway() = monitors.forEach(tools::removeMonitor)

    /** `take` fait ce que ferait l'app photo, et rend sa réponse. `null` : elle reste ouverte. */
    private fun camera(take: (Uri) -> Int?) {
        putAway()
        val answering = object : ActivityMonitor() {
            override fun onStartActivity(intent: Intent): ActivityResult? {
                if (intent.action !in CAMERA) return null
                asked = intent
                val place = IntentCompat.getParcelableExtra(intent, MediaStore.EXTRA_OUTPUT, Uri::class.java)!!
                return take(place)?.let { ActivityResult(it, null) }
            }
        }
        // La vraie ne s'ouvre jamais.
        monitors = listOf(answering) + CAMERA.map { ActivityMonitor(IntentFilter(it), null, true) }
        monitors.forEach(tools::addMonitor)
    }

    private fun Uri.fill(contents: ByteArray) = app.contentResolver.openOutputStream(this)!!.use { it.write(contents) }

    private fun lent() = File(app.cacheDir, "shots").walk().filter { it.isFile }.toList()

    private fun attach(choice: String) {
        phone.tap("Joindre")
        phone.tap(choice)
    }

    @Test
    fun a_photo_taken_now_leaves_without_its_place() {
        val tom = phone.with("Tom")
        val taken = phone.fileOf("prise.jpg", phone.asset("mer.jpg"))
        ExifInterface(taken).apply {
            setLatLong(48.85, 2.35)
            saveAttributes()
        }
        camera {
            it.fill(taken.readBytes())
            Activity.RESULT_OK
        }
        attach("Prendre une photo")
        phone.tap("Envoyer")
        val (file, bytes) = tom.file(0)
        assertTrue(file.kind is FileKind.Image)
        assertNull(ExifInterface(bytes.inputStream()).latLong)
        val both = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        assertEquals(both, asked!!.flags and both)
        phone.until("rien d'oublié") { lent().isEmpty() }
    }

    @Test
    fun a_film_made_now_leaves() {
        val tom = phone.with("Tom")
        camera {
            it.fill(phone.asset("film.mp4"))
            Activity.RESULT_OK
        }
        attach("Filmer")
        phone.tap("Envoyer")
        assertTrue(tom.file(0).first.kind is FileKind.Video)
        assertEquals(100L * 1024 * 1024, asked!!.getLongExtra(MediaStore.EXTRA_SIZE_LIMIT, 0))
        phone.until("rien d'oublié") { lent().isEmpty() }
    }

    @Test
    fun nothing_taken_changes_nothing() {
        phone.with("Tom")
        camera {
            it.fill(ByteArray(10))
            Activity.RESULT_CANCELED
        }
        attach("Prendre une photo")
        phone.until("rien d'oublié") { asked != null && lent().isEmpty() }
        assertTrue(phone.session.drafts.values.single().isEmpty)

        // Certaines apps disent oui sans rien écrire.
        asked = null
        camera { Activity.RESULT_OK }
        attach("Prendre une photo")
        phone.until("rien d'oublié") { asked != null && lent().isEmpty() }
        assertTrue(phone.session.drafts.values.single().isEmpty)

        camera { throw ActivityNotFoundException() }
        attach("Filmer")
        phone.sees("Ton téléphone n'a pas d'app pour cela.")
        assertTrue(lent().isEmpty())
    }

    @Test
    fun an_app_closed_by_android_meanwhile_finds_its_photo() {
        val tom = phone.with("Tom")
        phone.write("Ton message", "Regarde")
        camera {
            it.fill(phone.asset("mer.jpg"))
            null
        }
        attach("Prendre une photo")
        phone.until("app photo ouverte") { asked != null }
        var code = 0
        phone.activity { code = it.awaited() }
        phone.killed()
        phone.sees("Regarde")
        phone.activity { assertTrue(it.activityResultRegistry.dispatchResult(code, Activity.RESULT_OK, null)) }
        phone.tap("Envoyer")
        assertTrue(tom.file(0).first.kind is FileKind.Image)
        assertEquals("Regarde", tom.messages().last().text)
        phone.until("rien d'oublié") { lent().isEmpty() }
    }

    /** Le numéro de la réponse que cette activité attend. */
    private fun MainActivity.awaited(): Int {
        val state = Bundle().also(activityResultRegistry::onSaveInstanceState)
        val launched = state.getStringArrayList("KEY_COMPONENT_ACTIVITY_LAUNCHED_KEYS")!!.single()
        val place = state.getStringArrayList("KEY_COMPONENT_ACTIVITY_REGISTERED_KEYS")!!.indexOf(launched)
        return state.getIntegerArrayList("KEY_COMPONENT_ACTIVITY_REGISTERED_RCS")!![place]
    }

    private companion object {
        val CAMERA = listOf(MediaStore.ACTION_IMAGE_CAPTURE, MediaStore.ACTION_VIDEO_CAPTURE)
    }
}
