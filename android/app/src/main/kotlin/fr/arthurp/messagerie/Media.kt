package fr.arthurp.messagerie

import android.content.Context
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.withTimeoutOrNull
import org.webrtc.AudioTrack
import org.webrtc.Camera2Enumerator
import org.webrtc.CameraVideoCapturer
import org.webrtc.CapturerObserver
import org.webrtc.DefaultVideoDecoderFactory
import org.webrtc.DefaultVideoEncoderFactory
import org.webrtc.EglBase
import org.webrtc.MediaConstraints
import org.webrtc.PeerConnectionFactory
import org.webrtc.SurfaceTextureHelper
import org.webrtc.VideoFrame
import org.webrtc.VideoSink
import org.webrtc.VideoTrack
import org.webrtc.audio.JavaAudioDeviceModule

private const val WIDTH = 1_280
private const val HEIGHT = 720
private const val PER_SECOND = 30

/** Une caméra qui ne s'ouvre pas en ce temps, en millisecondes, est prise ou en panne. */
private const val LONGEST_OPENING = 5_000L

/** Une image en direct, que l'écran peut montrer ou non à tout moment. */
class Live : VideoSink {
    @Volatile
    private var shown: VideoSink? = null

    fun showOn(sink: VideoSink) {
        shown = sink
    }

    /** Un autre écran a peut-être déjà pris la suite. */
    fun leave(sink: VideoSink) {
        if (shown == sink) shown = null
    }

    override fun onFrame(frame: VideoFrame) {
        shown?.onFrame(frame)
    }
}

/**
 * Le micro et la caméra d'un appel. Le micro ne s'ouvre que quand son son part, et se
 * referme dès qu'il est coupé. À utiliser d'un seul fil ; les pannes viennent d'un autre.
 */
class Media(private val context: Context, onMicroLost: () -> Unit, private val onCameraLost: () -> Unit) {
    val egl: EglBase = EglBase.create()
    val factory: PeerConnectionFactory
    val micro: AudioTrack
    val camera: VideoTrack

    /** Il y en a une devant et une derrière. */
    val turns: Boolean

    /** Notre image. */
    val own = Live()
    private val seen: CapturerObserver
    private val cameras = Camera2Enumerator(context)
    private var open: Camera? = null

    init {
        loadLibrary(context)
        val trouble = object : JavaAudioDeviceModule.AudioRecordErrorCallback {
            override fun onWebRtcAudioRecordInitError(error: String?) = onMicroLost()
            override fun onWebRtcAudioRecordStartError(
                code: JavaAudioDeviceModule.AudioRecordStartErrorCode?,
                error: String?,
            ) = onMicroLost()
            override fun onWebRtcAudioRecordError(error: String?) = onMicroLost()
        }
        val sound = JavaAudioDeviceModule.builder(context).setAudioRecordErrorCallback(trouble).createAudioDeviceModule()
        factory = PeerConnectionFactory.builder().setAudioDeviceModule(sound)
            .setVideoEncoderFactory(DefaultVideoEncoderFactory(egl.eglBaseContext, true, true))
            .setVideoDecoderFactory(DefaultVideoDecoderFactory(egl.eglBaseContext))
            .createPeerConnectionFactory()
        sound.release()
        micro = factory.createAudioTrack("micro", factory.createAudioSource(MediaConstraints()))
        val images = factory.createVideoSource(false)
        seen = images.capturerObserver
        val names = cameras.deviceNames
        turns = names.any(cameras::isFrontFacing) && names.any(cameras::isBackFacing)
        camera = factory.createVideoTrack("camera", images).apply { addSink(own) }
    }

    /** Remplace celle qui est ouverte. `false` si elle est prise, absente ou en panne. */
    suspend fun openCamera(front: Boolean): Boolean {
        closeCamera()
        val opening = Camera(context, egl, front, seen, onCameraLost)
        open = opening
        val works = opening.opens()
        // Refermée ou remplacée pendant ce temps.
        if (open !== opening) return false
        if (!works) closeCamera()
        return works
    }

    fun closeCamera() {
        open?.close()
        open = null
    }
}

/** À faire avant de toucher à quoi que ce soit de WebRTC. */
fun loadLibrary(context: Context) = PeerConnectionFactory.initialize(
    PeerConnectionFactory.InitializationOptions.builder(context).createInitializationOptions(),
)

/**
 * Une caméra ouverte, dont les images vont à `seen`. L'autre s'ouvre s'il n'y en a pas de
 * ce côté. `onLost` vient d'un autre fil, et seulement si elle a marché.
 */
class Camera(
    context: Context,
    egl: EglBase,
    front: Boolean,
    private val seen: CapturerObserver,
    private val onLost: () -> Unit,
) : CameraVideoCapturer.CameraEventsHandler, CapturerObserver by seen {
    private val works = CompletableDeferred<Boolean>()
    private val helper = SurfaceTextureHelper.create("camera", egl.eglBaseContext)
    private val capturer: CameraVideoCapturer?

    @Volatile
    private var closed = false

    init {
        val cameras = Camera2Enumerator(context)
        val name = cameras.deviceNames.sortedByDescending { cameras.isFrontFacing(it) == front }.firstOrNull()
        capturer = name?.let { cameras.createCapturer(it, this) }
        if (capturer == null) {
            val _ = works.complete(false)
        }
        capturer?.initialize(helper, context, this)
        capturer?.startCapture(WIDTH, HEIGHT, PER_SECOND)
    }

    /** `false` si elle est prise, absente ou en panne. */
    suspend fun opens(): Boolean = withTimeoutOrNull(LONGEST_OPENING) { works.await() } == true

    override fun onCapturerStarted(success: Boolean) {
        seen.onCapturerStarted(success)
        if (!success) {
            val _ = works.complete(false)
        }
    }

    override fun onFirstFrameAvailable() {
        val _ = works.complete(true)
    }

    private fun lost() {
        // Prise par une autre app, ou débranchée.
        if (!works.complete(false) && !closed) onLost()
    }

    override fun onCameraError(error: String?) = lost()
    override fun onCameraDisconnected() = lost()
    override fun onCameraFreezed(error: String?) = lost()
    override fun onCameraOpening(name: String?) = Unit
    override fun onCameraClosed() = Unit

    fun close() {
        closed = true
        val _ = works.complete(false)
        capturer?.stopCapture()
        capturer?.dispose()
        helper.dispose()
    }
}
