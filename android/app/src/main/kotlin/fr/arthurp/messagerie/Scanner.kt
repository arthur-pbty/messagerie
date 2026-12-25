package fr.arthurp.messagerie

import android.content.Context
import fr.arthurp.messagerie.engine.scan
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.webrtc.CapturerObserver
import org.webrtc.EglBase
import org.webrtc.VideoFrame

/** Entre deux lectures, en millisecondes : le téléphone n'a pas besoin de chauffer. */
private const val REST = 100L

/**
 * Fermer une caméra attend qu'elle ait fini de s'ouvrir : jamais sur le fil de l'écran. Un
 * seul fil, pour qu'une caméra soit fermée avant que la suivante s'ouvre.
 */
private val worker = CoroutineScope(
    SupervisorJob() + Executors.newSingleThreadExecutor { Thread(it, "lecteur") }.asCoroutineDispatcher(),
)

/** La caméra de derrière, qui lit les QR codes. À utiliser sur le fil principal, qui a les réponses. */
class Scanner(
    context: Context,
    private val scope: CoroutineScope,
    private val onRead: (String) -> Unit,
    private val onLost: () -> Unit,
) {
    val egl: EglBase
    val image = Live()

    /** `null` si Android n'a rien voulu savoir. */
    private val camera = CompletableDeferred<Camera?>()
    private val reading = AtomicBoolean()
    private var closed = false

    init {
        loadLibrary(context)
        egl = EglBase.create()
        val frames = object : CapturerObserver {
            override fun onCapturerStarted(success: Boolean) = Unit
            override fun onCapturerStopped() = Unit
            override fun onFrameCaptured(frame: VideoFrame) {
                image.onFrame(frame)
                if (reading.compareAndSet(false, true)) read(frame)
            }
        }
        worker.launch {
            val opening = try {
                Camera(context, egl, front = false, frames, onLost = { val _ = scope.launch { lost() } })
            } catch (_: RuntimeException) {
                null
            }
            val _ = camera.complete(opening)
        }
        scope.launch {
            // La précédente ne se ferme peut-être pas.
            if (withTimeoutOrNull(LONGEST_OPENING) { camera.await()?.opens() } != true) lost()
        }
    }

    /** Une seule image à la fois : les suivantes ne font que s'afficher. */
    private fun read(frame: VideoFrame) {
        val picture = frame.buffer.toI420()
        val light = picture?.dataY?.let { luma -> ByteArray(luma.remaining()).also { luma.get(it) } }
        val (width, height, stride) = Triple(picture?.width ?: 0, picture?.height ?: 0, picture?.strideY ?: 0)
        picture?.release()
        scope.launch(Dispatchers.Default) {
            val text = light?.let { scan(it, width.toUInt(), height.toUInt(), stride.toUInt()) }
            if (text != null) withContext(Dispatchers.Main) { if (!closed) onRead(text) }
            delay(REST)
            reading.set(false)
        }
    }

    /** Elle pourrait encore s'ouvrir plus tard, et rester allumée derrière le message. */
    private fun lost() {
        if (closed) return
        close()
        onLost()
    }

    fun close() {
        if (closed) return
        closed = true
        worker.launch {
            camera.await()?.close()
            egl.release()
        }
    }
}
