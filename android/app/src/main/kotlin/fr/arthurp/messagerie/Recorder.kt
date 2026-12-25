package fr.arthurp.messagerie

import android.Manifest
import android.content.Context
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaRecorder
import android.os.Build
import android.os.SystemClock
import androidx.annotation.RequiresPermission
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import fr.arthurp.messagerie.engine.Engine
import fr.arthurp.messagerie.engine.Failure
import java.io.File
import fr.arthurp.messagerie.engine.FileKind
import java.io.IOException
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sqrt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/** Une touche gardée enfoncée enverrait aussitôt un message vide. */
const val SHORTEST_VOICE = 0.5f

/** Combien de barres montre un message vocal. */
const val BARS = 48
private const val LONGEST_VOICE = 15 * 60
private const val TICK = 100L

/**
 * Enregistre un message vocal. Android ne sait l'écrire que dans un vrai fichier : il est en
 * clair jusqu'à `finish` ou `cancel`. Sur le fil principal.
 */
class Recorder(private val context: Context, private val file: File) {
    /** La durée enregistrée. */
    var seconds by mutableFloatStateOf(0f)
        private set

    /** Les derniers niveaux entendus, de 0 à 255. */
    var bars by mutableStateOf<List<Int>>(emptyList())
        private set

    /** Arrêté tout seul : il reste à l'envoyer ou à le jeter. */
    var full by mutableStateOf(false)
        private set

    /** Envoyé, gardé ou jeté. */
    var decided = false
        private set
    private val levels = mutableListOf<Int>()
    private var recorder: MediaRecorder? = null
    private val manager = context.getSystemService(AudioManager::class.java)

    /** Un appel arrive : le micro est à lui. Ce qui était dit reste. */
    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_EXCLUSIVE)
        .setOnAudioFocusChangeListener { if (it < 0) stop() }.build()

    /** `false` si le micro ne répond pas. Il faut déjà l'autorisation. */
    @RequiresPermission(Manifest.permission.RECORD_AUDIO)
    fun start(): Boolean {
        @Suppress("DEPRECATION")
        val made = if (Build.VERSION.SDK_INT >= 31) MediaRecorder(context) else MediaRecorder()
        recorder = made
        try {
            made.setAudioSource(MediaRecorder.AudioSource.MIC)
            made.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
            made.setAudioEncoder(MediaRecorder.AudioEncoder.AAC)
            made.setAudioChannels(1)
            made.setAudioSamplingRate(48_000)
            made.setAudioEncodingBitRate(32_000)
            made.setOutputFile(file)
            made.setOnErrorListener { _, _, _ -> stop() }
            made.prepare()
            made.start()
        } catch (_: Exception) {
            // Une autre app le tient.
            cancel()
            return false
        }
        val _ = manager.requestAudioFocus(focus)
        return true
    }

    /** Mesure le son jusqu'à l'arrêt. */
    suspend fun listen() {
        val start = SystemClock.elapsedRealtime()
        while (true) {
            delay(TICK)
            val level = recorder?.maxAmplitude ?: return
            seconds = min(LONGEST_VOICE.toFloat(), (SystemClock.elapsedRealtime() - start) / 1_000f)
            levels += levelOf(level)
            bars = levels.takeLast(BARS)
            if (seconds >= LONGEST_VOICE) stop()
        }
    }

    private fun stop() {
        val running = recorder ?: return
        recorder = null
        full = true
        try {
            running.stop()
        } catch (_: RuntimeException) {
            // Rien n'a été entendu : le fichier est vide ou abîmé.
            val _ = file.delete()
        }
        running.release()
        val _ = manager.abandonAudioFocusRequest(focus)
    }

    /** À appeler avant `finish`, tout de suite. */
    fun decide() {
        decided = true
        stop()
    }

    /** Donne le vocal au moteur, qui le chiffre, et efface le fichier en clair. */
    suspend fun finish(engine: Engine): Ready = withContext(Dispatchers.IO) {
        val length = seconds.roundToInt().coerceAtLeast(1)
        try {
            Ready(engine.keep("vocal.m4a", FileKind.Voice(length.toUInt(), summarized(levels)), file::inputStream))
        } catch (_: IOException) {
            throw Failure.Refused(BUSY)
        } finally {
            val _ = file.delete()
        }
    }

    fun cancel() {
        decide()
        val _ = file.delete()
    }

    companion object {
        /** Le micro n'a rien donné. */
        const val BUSY = "microphone_busy"
    }
}

/** De 0 à 255. L'oreille entend mieux les petits bruits que ne le dit leur mesure. */
fun levelOf(amplitude: Int): Int = min(255, (255 * 0.86f * sqrt(amplitude / 32_767f)).roundToInt())

/** Le plus fort de chaque morceau, pour que tout tienne en quelques barres. */
fun summarized(levels: List<Int>): List<Int> = List(BARS) { bar ->
    val (from, to) = bar * levels.size / BARS to (bar + 1) * levels.size / BARS
    levels.subList(min(from, levels.size), min(max(from + 1, to), levels.size)).maxOrNull() ?: 0
}
