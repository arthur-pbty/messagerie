package fr.arthurp.messagerie

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.content.edit
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import fr.arthurp.messagerie.engine.CallAct
import fr.arthurp.messagerie.engine.CallNow
import fr.arthurp.messagerie.engine.CallProblem
import fr.arthurp.messagerie.engine.Engine
import fr.arthurp.messagerie.engine.LinkState
import fr.arthurp.messagerie.engine.LinkTold
import fr.arthurp.messagerie.engine.Relay
import fr.arthurp.messagerie.engine.Stage
import java.util.concurrent.Executors
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/** La bibliothèque d'appels n'aime qu'un fil, et elle fait parfois attendre. */
private val worker = Executors.newSingleThreadExecutor { Thread(it, "appels") }.asCoroutineDispatcher()

/**
 * L'appel, côté Android : le moteur décide, et ceci ouvre le micro, la caméra et la
 * liaison. Sur le fil principal, sauf ce qui est marqué `worker`.
 */
class Calls(private val context: Context, private val session: Session, private val engine: () -> Engine?) {
    var now by mutableStateOf<CallNow?>(null)
        private set

    /** L'écran d'appel laisse la place à une ligne. */
    var folded by mutableStateOf(false)

    /** Les autorisations à demander à la personne. */
    var asking by mutableStateOf<List<String>?>(null)
        private set
    val sound = CallSound(context)

    /** L'image de l'ami. */
    val friend = Live()

    /** Prêt dès le premier appel, et gardé ensuite. */
    var media by mutableStateOf<Media?>(null)
        private set
    private val scope = CoroutineScope(SupervisorJob() + worker)
    private var opening: CallAct.Open? = null
    private var ringing: Pair<Tune, Ringtone>? = null

    /** Ce qui est montré à côté de l'heure. */
    private var served: CallNow? = null

    /** Ceux de `worker`. */
    private val lines = mutableMapOf<String, Line>()

    val name: String
        get() = session.conversations.find { it.id == now?.conversation }?.shownName ?: context.getString(R.string.app_name)

    /** Un appel occupe la ligne, même s'il ne fait que sonner. */
    val busy: Boolean get() = now?.let { it.stage != Stage.OVER } ?: false

    /** L'écran d'appel cache tout le reste. */
    val covers: Boolean get() = now != null && now?.stage != Stage.RINGING && !folded

    /** À montrer à côté de l'heure : hors de l'app, ça sonne. */
    val rings: Boolean get() = now?.stage == Stage.RINGING && !visible && session.alerts.allowed

    /** La personne ne veut plus entendre la sonnerie de cet appel. */
    fun hush() {
        if (now?.stage != Stage.RINGING) return
        hushed = now?.id
        tune()
    }

    private var hushed: String? = null

    /** Nous parlons, ou nous attendons que l'ami réponde. */
    val running: Boolean get() = busy && now?.stage != Stage.RINGING && allowed(Manifest.permission.RECORD_AUDIO)

    fun start(conversation: String, video: Boolean) = tell { it.call(conversation, video) }

    fun answer(camera: Boolean) = tell { it.answerCall(camera) }

    fun decline() = tell { it.declineCall() }

    fun hangUp() = tell { it.hangUp() }

    fun dismiss() = tell { it.dismissCall() }

    fun toggleMicro() = tell { it.toggleMicro() }

    fun toggleCamera() = tell { it.toggleCamera() }

    fun switchCamera() = tell { it.switchCamera() }

    private fun tell(work: (Engine) -> Unit) {
        val engine = engine() ?: return
        try {
            work(engine)
        } catch (_: IllegalStateException) {
            // L'app se ferme.
        }
    }

    /** Le moteur dit où en est l'appel. */
    fun changed(call: CallNow?) {
        val before = now
        now = call
        if (before?.id != call?.id) {
            folded = false
            if (call != null) session.silence()
        }
        val stage = call?.stage
        if (call != null && busy && stage != Stage.RINGING) {
            sound.follow(filmed = call.video || call.camera, images = call.camera || call.friendCamera)
        } else sound.stop()
        serve()
        tune()
    }

    /** L'app est à l'écran, ou non. */
    var visible = false
        set(value) {
            field = value
            serve()
            tune()
        }

    private fun tune() = ring(
        when (now?.stage) {
            // Sans rien à l'écran, on ne pourrait pas la faire taire.
            Stage.RINGING -> Tune.Incoming.takeIf { (visible || served != null) && hushed != now?.id }
            Stage.CALLING -> Tune.Outgoing
            else -> null
        },
    )

    private fun ring(tune: Tune?) {
        if (ringing?.first == tune) return
        ringing?.second?.stop()
        ringing = tune?.let { it to Ringtone(context, it) }
    }

    private fun serve() {
        val call = now
        // Dans l'app, un panneau suffit. Ailleurs, il faut une notification qui sonne.
        if (call == null || !(running || rings)) {
            if (served != null) CallService.hide(context)
            served = null
            return
        }
        val shown = served
        served = call
        val other = shown == null || shown.camera != call.camera || (shown.stage == Stage.RINGING) != rings
        if (other) {
            if (!CallService.show(context, call, name)) served = null
        } else if (shown.since != call.since) CallService.update(context, call, name)
    }

    private fun allowed(permission: String) = context.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED

    /** Le moteur demande quelque chose. */
    fun act(act: CallAct) {
        when (act) {
            is CallAct.Open -> {
                opening = act
                val needed = listOfNotNull(
                    Manifest.permission.RECORD_AUDIO.takeIf { act.micro },
                    Manifest.permission.CAMERA.takeIf { act.camera },
                ).filterNot(::allowed)
                val all = needed + listOfNotNull(toBeSeen())
                // L'appel n'attend que ce qu'il lui faut.
                if (needed.isEmpty()) answered()
                asking = all.ifEmpty { null }
            }
            CallAct.Release -> {
                opening = null
                asking = null
                scope.launch { media?.closeCamera() }
            }
            CallAct.CloseCamera -> scope.launch { media?.closeCamera() }
            else -> scope.launch { run(act) }
        }
    }

    /** Sans cela, l'appel ne se voit pas hors de l'app. Demandé une seule fois. */
    private fun toBeSeen(): String? {
        if (Build.VERSION.SDK_INT < 33 || allowed(Manifest.permission.POST_NOTIFICATIONS)) return null
        val asked = context.getSharedPreferences("asked", Context.MODE_PRIVATE)
        if (asked.getBoolean("notifications", false)) return null
        asked.edit { putBoolean("notifications", true) }
        return Manifest.permission.POST_NOTIFICATIONS
    }

    /** La personne a répondu à Android, ou n'avait plus à le faire. */
    fun answered() {
        asking = null
        // Raccroché entre-temps.
        val wanted = opening ?: return
        opening = null
        val problem = CallProblem.MICRO_REFUSED.takeIf { wanted.micro && !allowed(Manifest.permission.RECORD_AUDIO) }
        val camera = problem == null && wanted.camera && allowed(Manifest.permission.CAMERA)
        // La caméra vient peut-être d'être permise.
        served = null
        serve()
        scope.launch {
            val open = camera && try {
                ready().openCamera(wanted.front)
            } catch (_: RuntimeException) {
                false
            }
            tell { it.mediaOpened(wanted.ask, problem, open) }
        }
    }

    /** Sur `worker`. */
    private fun ready(): Media = media ?: Media(
        context, onMicroLost = { tell { it.microLost() } }, onCameraLost = { tell { it.cameraLost() } },
    ).also { media = it }

    /** Sur `worker`. Ce qui vient ensuite n'attend pas : raccrocher coupe tout de suite. */
    private suspend fun run(act: CallAct) {
        val line = lines.getOrPut(act.call ?: return) { Line(act.call!!) }
        when (act) {
            is CallAct.Offer -> line.describe { open().offer() }
            is CallAct.Answer -> line.describe { open().answer(act.sdp) }
            is CallAct.Restart -> line.describe { open().restart() }
            is CallAct.Accept -> try {
                line.open().accept(act.sdp)
            } catch (error: Exception) {
                line.failed(error)
            }
            is CallAct.Send -> try {
                line.send(act.micro, act.camera)
            } catch (error: Exception) {
                line.failed(error)
            }
            is CallAct.Close -> {
                val _ = lines.remove(act.call)
                line.close()
            }
            else -> {}
        }
    }

    private val CallAct.call: String?
        get() = when (this) {
            is CallAct.Offer -> call
            is CallAct.Answer -> call
            is CallAct.Accept -> call
            is CallAct.Restart -> call
            is CallAct.Send -> call
            is CallAct.Close -> call
            else -> null
        }

    /** La liaison d'un appel. Sur `worker`. */
    private inner class Line(private val call: String) : Link.Listener {
        private var link: Link? = null
        private var sending: CallAct.Send? = null
        private var closed = false

        suspend fun open(): Link {
            link?.let { return it }
            val relays: List<Relay> = engine()?.relays().orEmpty()
            check(!closed)
            return Link(ready().factory, relays, friend, this).also {
                link = it
                sending?.let { send(it.micro, it.camera) }
            }
        }

        suspend fun describe(work: suspend Line.() -> String) {
            val sdp = try {
                work()
            } catch (error: Exception) {
                return failed(error)
            }
            tell { it.described(call, sdp) }
        }

        fun failed(error: Exception) {
            if (error is CancellationException) throw error
            if (!closed) tell { it.described(call, null) }
        }

        fun send(micro: Boolean, camera: Boolean) {
            sending = CallAct.Send(call, micro, camera)
            val media = ready()
            link?.send(media.micro.takeIf { micro }, media.camera.takeIf { camera })
        }

        suspend fun close() {
            closed = true
            link?.close()
        }

        override fun state(state: LinkState) = tell { it.callLink(call, state) }

        override fun told(told: LinkTold) = tell { it.callTold(call, told) }
    }

    /** Pour les essais : l'app se ferme d'un coup. */
    fun close() {
        now = null
        ring(null)
        sound.stop()
        serve()
        scope.launch {
            media?.closeCamera()
            lines.values.toList().forEach { it.close() }
            scope.cancel()
        }
    }
}
