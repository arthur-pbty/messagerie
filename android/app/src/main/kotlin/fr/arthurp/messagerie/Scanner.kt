package fr.arthurp.messagerie

import android.content.Context
import fr.arthurp.messagerie.engine.scan
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.webrtc.CapturerObserver
import org.webrtc.EglBase
import org.webrtc.VideoFrame

/** Entre deux lectures, en millisecondes : le téléphone n'a pas besoin de chauffer. */
private const val REST = 100L

/** La caméra de derrière, qui lit les QR codes. À utiliser sur le fil principal, qui a les réponses. */
class Scanner(context: Context, private val scope: CoroutineScope, private val onRead: (String) -> Unit, onLost: () -> Unit) {
    val egl: EglBase
    val image = Live()
    private val camera: Camera
    private val reading = AtomicBoolean()
    private var closed = false

    init {
        loadLibrary(context)
        egl = EglBase.create()
        val lost: () -> Unit = {
            val _ = scope.launch { if (!closed) onLost() }
        }
        val frames = object : CapturerObserver {
            override fun onCapturerStarted(success: Boolean) = Unit
            override fun onCapturerStopped() = Unit
            override fun onFrameCaptured(frame: VideoFrame) {
                image.onFrame(frame)
                if (reading.compareAndSet(false, true)) read(frame)
            }
        }
        camera = Camera(context, egl, front = false, frames, lost)
        scope.launch { if (!camera.opens()) lost() }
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

    fun close() {
        closed = true
        camera.close()
        egl.release()
    }
}
