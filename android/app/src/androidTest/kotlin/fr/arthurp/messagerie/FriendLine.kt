package fr.arthurp.messagerie

import fr.arthurp.messagerie.engine.CallAct
import fr.arthurp.messagerie.engine.Engine
import fr.arthurp.messagerie.engine.LinkState
import fr.arthurp.messagerie.engine.LinkTold
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.launch
import org.webrtc.JavaI420Buffer
import org.webrtc.VideoFrame
import org.webrtc.VideoSink

/** Le micro, la caméra et la liaison de l'ami. Sa caméra filme un mur gris. */
class FriendLine(private val engine: () -> Engine) {
    private val scope = CoroutineScope(Executors.newSingleThreadExecutor().asCoroutineDispatcher())
    private val media by lazy { Media(app, onMicroLost = {}, onCameraLost = {}) }
    private val wall by lazy { media.factory.createVideoSource(false) }
    private val wallTrack by lazy { media.factory.createVideoTrack("mur", wall) }

    @Volatile
    private var filming = false
    private var link: Link? = null
    private var sending = false to false

    /** Les images reçues, et la taille de la dernière. */
    val images = AtomicInteger()

    @Volatile
    var wide = 0
        private set
    private val sink = VideoSink {
        images.incrementAndGet()
        wide = it.rotatedWidth
    }

    fun act(act: CallAct) {
        scope.launch {
            when (act) {
                is CallAct.Open -> {
                    if (act.camera) film()
                    engine().mediaOpened(act.ask, null, act.camera)
                }
                CallAct.CloseCamera, CallAct.Release -> filming = false
                is CallAct.Offer -> engine().described(act.call, open(act.call).offer())
                is CallAct.Answer -> engine().described(act.call, open(act.call).answer(act.sdp))
                is CallAct.Accept -> open(act.call).accept(act.sdp)
                is CallAct.Restart -> engine().described(act.call, open(act.call).restart())
                is CallAct.Send -> {
                    sending = act.micro to act.camera
                    send()
                }
                is CallAct.Close -> {
                    link?.close()
                    link = null
                }
            }
        }
    }

    private suspend fun open(call: String): Link = link ?: Link(
        media.factory, engine().relays(), sink,
        object : Link.Listener {
            override fun state(state: LinkState) = engine().callLink(call, state)
            override fun told(told: LinkTold) = engine().callTold(call, told)
        },
    ).also {
        link = it
        send()
    }

    private fun send() {
        val (micro, camera) = sending
        link?.send(media.micro.takeIf { micro }, wallTrack.takeIf { camera })
    }

    private fun film() {
        if (filming) return
        filming = true
        wall.capturerObserver.onCapturerStarted(true)
        val _ = thread {
            while (filming) {
                val grey = JavaI420Buffer.allocate(640, 480)
                for (plane in listOf(grey.dataY, grey.dataU, grey.dataV)) while (plane.hasRemaining()) plane.put(120)
                val frame = VideoFrame(grey, 0, System.nanoTime())
                wall.capturerObserver.onFrameCaptured(frame)
                frame.release()
                Thread.sleep(66)
            }
        }
    }
}
