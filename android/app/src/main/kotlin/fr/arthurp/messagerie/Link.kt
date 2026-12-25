package fr.arthurp.messagerie

import fr.arthurp.messagerie.engine.LinkState
import fr.arthurp.messagerie.engine.LinkTold
import fr.arthurp.messagerie.engine.Relay
import java.nio.ByteBuffer
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.delay
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONException
import org.json.JSONObject
import org.json.JSONTokener
import org.webrtc.AudioTrack
import org.webrtc.DataChannel
import org.webrtc.IceCandidate
import org.webrtc.MediaStream
import org.webrtc.MediaStreamTrack
import org.webrtc.PeerConnection
import org.webrtc.PeerConnectionFactory
import org.webrtc.RtpTransceiver
import org.webrtc.SdpObserver
import org.webrtc.SessionDescription
import org.webrtc.VideoSink
import org.webrtc.VideoTrack

/** Sans réponse du relais, on part avec les adresses déjà trouvées. */
private const val LONGEST_SEARCH = 2_000L

/** Le temps que l'au revoir parte. */
private const val GOODBYE = 300L
private const val LARGEST_MESSAGE = 1_024
private const val VIDEO_BITS_PER_SECOND = 1_500_000

/** Un même flux : l'autre garde ainsi le son et l'image ensemble. */
private val TOGETHER = listOf("appel")

/**
 * La liaison entre les deux appareils d'un appel : le son, l'image, et un petit canal pour
 * dire si le micro et la caméra sont allumés. Tout y est chiffré d'un bout à l'autre, avec
 * des clés dont l'empreinte voyage dans les signaux scellés. Comme `web/src/lib/peer.ts`.
 *
 * À utiliser d'un seul fil. `on` est appelé d'un autre.
 */
class Link(factory: PeerConnectionFactory, relays: List<Relay>, private val friend: VideoSink, private val on: Listener) {
    interface Listener {
        fun state(state: LinkState)

        fun told(told: LinkTold)
    }

    private val connection: PeerConnection
    private val channel: DataChannel
    private var audio: RtpTransceiver? = null
    private var video: RtpTransceiver? = null

    /** À donner à la liaison dès qu'elle a de quoi les porter. */
    private var micro: AudioTrack? = null
    private var camera: VideoTrack? = null

    @Volatile
    private var telling: String? = null

    @Volatile
    private var searched: CompletableDeferred<Unit>? = null

    @Volatile
    private var closed = false

    init {
        val servers = relays.map {
            PeerConnection.IceServer.builder(it.urls).setUsername(it.username).setPassword(it.credential).createIceServer()
        }
        val wanted = PeerConnection.RTCConfiguration(servers).apply {
            bundlePolicy = PeerConnection.BundlePolicy.MAXBUNDLE
        }
        connection = checkNotNull(factory.createPeerConnection(wanted, Watching()))
        // Le même numéro des deux côtés : rien à annoncer.
        channel = connection.createDataChannel("", DataChannel.Init().apply {
            negotiated = true
            id = 0
        })
        channel.registerObserver(Hearing())
    }

    /** Prévoit une image dès le départ : allumer la caméra n'aura rien à renégocier. */
    suspend fun offer(): String {
        val both = RtpTransceiver.RtpTransceiverInit(RtpTransceiver.RtpTransceiverDirection.SEND_RECV, TOGETHER)
        carry(
            connection.addTransceiver(MediaStreamTrack.MediaType.MEDIA_TYPE_AUDIO, both),
            connection.addTransceiver(MediaStreamTrack.MediaType.MEDIA_TYPE_VIDEO, both),
        )
        return describe()
    }

    /** Répond à une offre, la première ou celle d'un `restart`. */
    suspend fun answer(sdp: String): String {
        done { connection.setRemoteDescription(it, SessionDescription(SessionDescription.Type.OFFER, sdp)) }
        check(!closed)
        if (audio == null) {
            // Une seule fois : demander cette liste détruit celle d'avant.
            val offered = connection.transceivers
            check(offered.map { it.mediaType } == EXPECTED) { "ce n'est pas l'offre d'un appel" }
            offered.forEach {
                val _ = it.setDirection(RtpTransceiver.RtpTransceiverDirection.SEND_RECV)
                it.sender.streams = TOGETHER
            }
            carry(offered[0], offered[1])
        }
        return describe()
    }

    /** La réponse à notre offre. */
    suspend fun accept(sdp: String) =
        done { connection.setRemoteDescription(it, SessionDescription(SessionDescription.Type.ANSWER, sdp)) }

    /** Le réseau a changé : une nouvelle offre, sans rien perdre du reste. */
    suspend fun restart(): String {
        connection.restartIce()
        return describe()
    }

    /** Ce qui part, et ce que l'ami en sait. `null` : rien. */
    fun send(micro: AudioTrack?, camera: VideoTrack?) {
        if (closed) return
        this.micro = micro
        this.camera = camera
        load()
        // Sans piste, la bibliothèque écouterait encore, pour rien.
        connection.setAudioRecording(micro != null)
        telling = JSONObject().put("micro", micro != null).put("camera", camera != null).toString()
        say(telling)
    }

    /** Dit au revoir, puis ferme. */
    suspend fun close() {
        if (closed) return
        say(BYE)
        closed = true
        val _ = audio?.sender?.setTrack(null, false)
        val _ = video?.sender?.setTrack(null, false)
        delay(GOODBYE)
        channel.unregisterObserver()
        channel.dispose()
        connection.dispose()
    }

    private fun carry(audio: RtpTransceiver, video: RtpTransceiver) {
        this.audio = audio
        this.video = video
        (video.receiver.track() as VideoTrack).addSink(friend)
        load()
    }

    private fun load() {
        if (closed) return
        val _ = audio?.sender?.setTrack(micro, false)
        val _ = video?.sender?.setTrack(camera, false)
    }

    private suspend fun describe(): String {
        check(!closed)
        // Avant de chercher : après une relance, l'état affiche encore la recherche passée.
        val search = CompletableDeferred<Unit>().also { searched = it }
        done { connection.setLocalDescription(it) }
        check(!closed)
        withTimeoutOrNull(LONGEST_SEARCH) { search.await() }
        check(!closed)
        limit()
        return connection.localDescription.description
    }

    /** Une image plus lourde étoufferait le son sur un réseau faible. */
    private fun limit() {
        val sender = video?.sender ?: return
        val parameters = sender.parameters
        parameters.encodings.forEach { it.maxBitrateBps = VIDEO_BITS_PER_SECOND }
        // Refusée, il garde sa propre limite.
        val _ = sender.setParameters(parameters)
    }

    private fun say(text: String?) {
        if (text == null || closed || channel.state() != DataChannel.State.OPEN) return
        val _ = channel.send(DataChannel.Buffer(ByteBuffer.wrap(text.encodeToByteArray()), false))
    }

    /** Attend la réponse, et lance ce qui a raté. */
    private suspend fun done(work: (SdpObserver) -> Unit) = suspendCancellableCoroutine { waiting ->
        work(object : SdpObserver {
            override fun onSetSuccess() = waiting.resume(Unit)
            override fun onSetFailure(error: String?) = waiting.resumeWithException(IllegalStateException(error))
            override fun onCreateSuccess(description: SessionDescription?) = Unit
            override fun onCreateFailure(error: String?) = waiting.resumeWithException(IllegalStateException(error))
        })
    }

    private inner class Watching : PeerConnection.Observer {
        private var connected = false

        override fun onConnectionChange(state: PeerConnection.PeerConnectionState) {
            if (closed) return
            when (state) {
                PeerConnection.PeerConnectionState.CONNECTED -> {
                    connected = true
                    on.state(LinkState.CONNECTED)
                }
                PeerConnection.PeerConnectionState.FAILED -> on.state(LinkState.LOST)
                PeerConnection.PeerConnectionState.CLOSED -> {}
                else -> if (connected) on.state(LinkState.INTERRUPTED)
            }
        }

        override fun onIceGatheringChange(state: PeerConnection.IceGatheringState) {
            if (state == PeerConnection.IceGatheringState.COMPLETE) {
                val _ = searched?.complete(Unit)
            }
        }

        override fun onSignalingChange(state: PeerConnection.SignalingState) = Unit
        override fun onIceConnectionChange(state: PeerConnection.IceConnectionState) = Unit
        override fun onIceConnectionReceivingChange(receiving: Boolean) = Unit
        override fun onIceCandidate(candidate: IceCandidate) = Unit
        override fun onIceCandidatesRemoved(candidates: Array<out IceCandidate>) = Unit
        override fun onAddStream(stream: MediaStream) = Unit
        override fun onRemoveStream(stream: MediaStream) = Unit
        override fun onDataChannel(channel: DataChannel) = Unit
        override fun onRenegotiationNeeded() = Unit
    }

    private inner class Hearing : DataChannel.Observer {
        override fun onStateChange() {
            if (closed) return
            when (channel.state()) {
                DataChannel.State.OPEN -> say(telling)
                // Son app s'est fermée sans rien dire.
                DataChannel.State.CLOSED -> on.told(LinkTold.Bye)
                else -> {}
            }
        }

        override fun onMessage(buffer: DataChannel.Buffer) {
            if (closed || buffer.binary || buffer.data.remaining() > LARGEST_MESSAGE) return
            val bytes = ByteArray(buffer.data.remaining()).also { buffer.data.get(it) }
            understood(bytes.decodeToString())?.let(on::told)
        }

        override fun onBufferedAmountChange(before: Long) = Unit
    }

    companion object {
        private const val BYE = "\"bye\""
        private val EXPECTED =
            listOf(MediaStreamTrack.MediaType.MEDIA_TYPE_AUDIO, MediaStreamTrack.MediaType.MEDIA_TYPE_VIDEO)

        /** L'app de l'autre peut raconter n'importe quoi. */
        fun understood(text: String): LinkTold? = try {
            when (val told = JSONTokener(text).nextValue()) {
                "bye" -> LinkTold.Bye
                is JSONObject -> {
                    val (micro, camera) = told.opt("micro") to told.opt("camera")
                    if (micro is Boolean && camera is Boolean) LinkTold.Media(micro, camera) else null
                }
                else -> null
            }
        } catch (_: JSONException) {
            null
        }
    }
}
