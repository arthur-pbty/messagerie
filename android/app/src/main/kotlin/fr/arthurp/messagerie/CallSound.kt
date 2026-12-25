package fr.arthurp.messagerie

import android.annotation.SuppressLint
import android.content.Context
import android.media.AudioAttributes
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

// Un numéro qu'un vieil Android ne connaît pas ne lui arrive jamais.
@SuppressLint("InlinedApi")
private val HEADSETS = setOf(
    AudioDeviceInfo.TYPE_BLE_HEADSET, AudioDeviceInfo.TYPE_BLUETOOTH_SCO, AudioDeviceInfo.TYPE_HEARING_AID,
    AudioDeviceInfo.TYPE_WIRED_HEADSET, AudioDeviceInfo.TYPE_WIRED_HEADPHONES, AudioDeviceInfo.TYPE_USB_HEADSET,
)

/**
 * Par où sort le son, parmi ce qu'il y a. `choice` est ce que la personne a demandé : le
 * haut-parleur ou non. Sinon un casque d'abord, et le haut-parleur si on se filme.
 */
fun output(types: List<Int>, choice: Boolean?, filmed: Boolean): Int? {
    val headset = types.firstOrNull { it in HEADSETS }
    val quiet = headset ?: AudioDeviceInfo.TYPE_BUILTIN_EARPIECE.takeIf { it in types }
    val speaker = AudioDeviceInfo.TYPE_BUILTIN_SPEAKER.takeIf { it in types }
    val loud = choice ?: (filmed && headset == null)
    return if (loud) speaker ?: quiet else quiet ?: speaker
}

/**
 * Par où passe le son d'un appel : l'écouteur, le haut-parleur, ou un casque s'il y en a
 * un. Sur le fil principal.
 */
class CallSound(private val context: Context) {
    /** Le son sort par le haut-parleur. */
    var loud by mutableStateOf(false)
        private set

    /** Il y a autre chose que le haut-parleur : on peut choisir. */
    var chooses by mutableStateOf(false)
        private set
    private val manager = context.getSystemService(AudioManager::class.java)
    private var running = false
    private var filmed = false
    private var imaged = false

    /** Ce que la personne a demandé, s'il y a lieu. */
    private var choice: Boolean? = null

    /** Éteint l'écran quand le téléphone est à l'oreille. */
    private val ear: PowerManager.WakeLock? = context.getSystemService(PowerManager::class.java)
        .takeIf { it.isWakeLockLevelSupported(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK) }
        ?.newWakeLock(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK, "messagerie:appel")
        ?.apply { setReferenceCounted(false) }

    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_EXCLUSIVE)
        .setAudioAttributes(
            AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_VOICE_COMMUNICATION)
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build(),
        )
        // Un appel ordinaire passe devant : Android coupe notre micro, puis le rend.
        .setOnAudioFocusChangeListener { if (it > 0 && running) route() }.build()

    private val devices = object : AudioDeviceCallback() {
        override fun onAudioDevicesAdded(added: Array<out AudioDeviceInfo>) {
            // Un casque qu'on branche, c'est pour s'en servir.
            if (known && added.any { it.isSink && it.type in HEADSETS }) choice = null
            known = true
            route()
        }

        override fun onAudioDevicesRemoved(removed: Array<out AudioDeviceInfo>) {
            // Ce choix-là valait pour ce casque.
            if (removed.any { it.isSink && it.type in HEADSETS }) choice = null
            route()
        }
    }

    /** Android annonce d'abord tous ceux qui sont déjà là. */
    private var known = false

    /**
     * `filmed` : on se filme, le téléphone est loin de l'oreille. `images` : il y a de quoi
     * regarder, l'écran reste allumé.
     */
    fun follow(filmed: Boolean, images: Boolean) {
        if (running && filmed == this.filmed && images == imaged) return
        if (filmed && !this.filmed) choice = null
        this.filmed = filmed
        imaged = images
        if (running) route() else start()
    }

    private fun start() {
        running = true
        val _ = manager.requestAudioFocus(focus)
        manager.mode = AudioManager.MODE_IN_COMMUNICATION
        known = false
        manager.registerAudioDeviceCallback(devices, Handler(Looper.getMainLooper()))
        route()
    }

    fun choose(loud: Boolean) {
        choice = loud
        route()
    }

    fun stop() {
        if (!running) return
        running = false
        filmed = false
        imaged = false
        choice = null
        manager.unregisterAudioDeviceCallback(devices)
        if (Build.VERSION.SDK_INT >= 31) manager.clearCommunicationDevice() else old(headset = false, loud = false)
        manager.mode = AudioManager.MODE_NORMAL
        val _ = manager.abandonAudioFocusRequest(focus)
        near()
    }

    private var current: Int? = null

    private fun route() {
        if (!running) return
        val all = if (Build.VERSION.SDK_INT >= 31) manager.availableCommunicationDevices
        else manager.getDevices(AudioManager.GET_DEVICES_OUTPUTS).toList()
        val types = all.map { it.type }
        chooses = output(types, choice = false, filmed) != output(types, choice = true, filmed)
        val type = output(types, choice, filmed) ?: return
        val chosen = all.first { it.type == type }
        loud = type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER
        if (Build.VERSION.SDK_INT >= 31) {
            val _ = manager.setCommunicationDevice(chosen)
        } else old(type == AudioDeviceInfo.TYPE_BLUETOOTH_SCO, loud)
        current = type
        near()
    }

    @Suppress("DEPRECATION")
    private fun old(headset: Boolean, loud: Boolean) {
        if (headset) manager.startBluetoothSco() else manager.stopBluetoothSco()
        manager.isBluetoothScoOn = headset
        manager.isSpeakerphoneOn = loud
    }

    // Rendu à la fin de l'appel : personne ne peut dire d'avance quand.
    @SuppressLint("WakelockTimeout")
    private fun near() {
        val held = running && !imaged && current == AudioDeviceInfo.TYPE_BUILTIN_EARPIECE
        if (held) ear?.acquire()
        // L'écran attend que le téléphone quitte l'oreille.
        else if (ear?.isHeld == true) ear.release(PowerManager.RELEASE_FLAG_WAIT_FOR_NO_PROXIMITY)
    }
}
