package fr.arthurp.messagerie

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaDataSource
import android.media.MediaPlayer
import android.view.Surface
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.error
import fr.arthurp.messagerie.engine.Contents
import java.io.IOException

/** Un son ou une vidéo qui se joue. La session n'en garde qu'un à la fois. Sur le fil principal. */
class Sound(
    private val context: Context,
    /** Le fichier qu'il joue. */
    val id: String,
    private val contents: Contents,
    private val speech: Boolean,
    /** Ce téléphone ne sait pas le lire. */
    private val onBroken: () -> Unit,
) {
    var playing by mutableStateOf(false)
        private set

    /** En secondes. */
    var position by mutableFloatStateOf(0f)
        private set

    /** En secondes. `0` tant qu'on ne le sait pas. */
    var length by mutableFloatStateOf(0f)
        private set
    private var speed = 1f
    private var ready = false
    private var wanted = false
    private var closed = false
    private val player = MediaPlayer()
    private val manager = context.getSystemService(AudioManager::class.java)
    private val nature = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
        .setContentType(if (speech) AudioAttributes.CONTENT_TYPE_SPEECH else AudioAttributes.CONTENT_TYPE_MOVIE).build()

    /** Une autre app parle, ou un appel arrive. */
    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
        .setAudioAttributes(nature).setWillPauseWhenDucked(speech)
        .setOnAudioFocusChangeListener { if (it < 0) pause() }.build()

    /** Le casque est débranché : la suite n'est pas pour tout le monde. */
    private val unplugged = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = pause()
    }

    init {
        player.setAudioAttributes(nature)
        player.setOnPreparedListener {
            ready = true
            length = player.duration.coerceAtLeast(0) / 1_000f
            if (position > 0) seek(position)
            if (wanted) play()
        }
        player.setOnCompletionListener {
            pause()
            position = 0f
            player.seekTo(0)
        }
        player.setOnErrorListener { _, _, _ ->
            // Dans cet état, il refuserait « pause ».
            wanted = false
            if (playing) quiet()
            if (!closed) onBroken()
            true
        }
        try {
            player.setDataSource(Source(contents))
            player.prepareAsync()
        } catch (_: IOException) {
            onBroken()
        }
    }

    fun play() {
        wanted = true
        if (!ready || playing || closed) return
        if (manager.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) return
        context.registerReceiver(unplugged, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
        player.start()
        player.playbackParams = player.playbackParams.setSpeed(speed)
        playing = true
    }

    fun pause() {
        wanted = false
        if (!playing) return
        player.pause()
        position = player.currentPosition / 1_000f
        quiet()
    }

    /** Rend le son aux autres apps. */
    private fun quiet() {
        playing = false
        context.unregisterReceiver(unplugged)
        val _ = manager.abandonAudioFocusRequest(focus)
    }

    fun seek(to: Float) {
        position = to
        if (ready) player.seekTo((to * 1_000).toLong(), MediaPlayer.SEEK_CLOSEST)
    }

    fun hurry(speed: Float) {
        this.speed = speed
        // À l'arrêt, ce réglage lancerait la lecture.
        if (playing) player.playbackParams = player.playbackParams.setSpeed(speed)
    }

    /** À appeler souvent pendant la lecture. */
    fun tick() {
        if (playing) position = player.currentPosition / 1_000f
    }

    /** Où montrer l'image d'une vidéo. */
    fun show(surface: Surface?) {
        if (!closed) player.setSurface(surface)
    }

    fun close() {
        if (closed) return
        pause()
        closed = true
        player.release()
        contents.close()
    }

    private class Source(private val contents: Contents) : MediaDataSource() {
        override fun getSize(): Long = contents.size()

        override fun readAt(position: Long, buffer: ByteArray, offset: Int, size: Int): Int {
            if (size == 0) return 0
            val piece = try {
                contents.read(position, size)
            } catch (error: Exception) {
                // Refermé pendant la lecture, ou abîmé.
                throw IOException(error)
            }
            if (piece.isEmpty()) return -1
            piece.copyInto(buffer, offset)
            return piece.size
        }

        override fun close() = Unit
    }
}
