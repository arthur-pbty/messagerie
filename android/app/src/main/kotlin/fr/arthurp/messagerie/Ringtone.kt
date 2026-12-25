package fr.arthurp.messagerie

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioTrack
import android.os.Build
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import kotlin.math.PI
import kotlin.math.pow
import kotlin.math.sin

private const val RATE = 22_050

private class Note(val hertz: Int, val at: Double, val lasts: Double)

/** Les mêmes airs que ceux du site. */
enum class Tune(internal val every: Double, internal val volume: Double, private vararg val notes: Note) {
    /** Quelqu'un nous appelle. */
    Incoming(2.6, 0.5, Note(659, 0.0, 0.5), Note(880, 0.18, 0.5), Note(1_109, 0.36, 0.9), Note(880, 0.9, 0.9)),

    /** Ça sonne chez l'autre. */
    Outgoing(4.0, 0.12, Note(440, 0.0, 1.4));

    /** Un tour de cet air, de -1 à 1 au plus. */
    fun samples(): ShortArray {
        val all = DoubleArray((every * RATE).toInt())
        for (note in notes) {
            val start = (note.at * RATE).toInt()
            for (place in 0 until (note.lasts * RATE).toInt()) {
                if (start + place >= all.size) break
                val at = place.toDouble() / RATE
                // Monte vite, puis s'éteint comme une cloche.
                val level = if (at < RISE) at / RISE else 0.0005.pow((at - RISE) / (note.lasts - RISE))
                all[start + place] += volume * level * sin(2 * PI * note.hertz * at)
            }
        }
        return ShortArray(all.size) { (all[it].coerceIn(-1.0, 1.0) * Short.MAX_VALUE).toInt().toShort() }
    }

    private companion object {
        const val RISE = 0.02
    }
}

/** Le moteur arrête un appel entrant après ce temps, en millisecondes. Sinon, ceci. */
const val RINGS_FOR = 46_000L

/** Attendre, vibrer, attendre… */
private val BEAT = longArrayOf(0, 500, 300, 500, 1_300, 0)

/** La sonnerie d'un appel, jusqu'à `stop`. Suit le mode silencieux du téléphone. */
class Ringtone(context: Context, tune: Tune) {
    private val vibrator = if (Build.VERSION.SDK_INT >= 31) {
        context.getSystemService(VibratorManager::class.java).defaultVibrator
    } else {
        @Suppress("DEPRECATION")
        context.getSystemService(Vibrator::class.java)
    }
    private val track: AudioTrack

    init {
        val samples = tune.samples()
        val incoming = tune == Tune.Incoming
        val usage =
            if (incoming) AudioAttributes.USAGE_NOTIFICATION_RINGTONE else AudioAttributes.USAGE_VOICE_COMMUNICATION_SIGNALLING
        val nature = AudioAttributes.Builder().setUsage(usage)
            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build()
        track = AudioTrack.Builder().setAudioAttributes(nature)
            .setAudioFormat(
                AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_16BIT).setSampleRate(RATE)
                    .setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build(),
            )
            .setTransferMode(AudioTrack.MODE_STATIC).setBufferSizeInBytes(samples.size * 2).build()
        val _ = track.write(samples, 0, samples.size)
        val _ = track.setLoopPoints(0, samples.size, if (incoming) (RINGS_FOR * RATE / 1_000 / samples.size).toInt() else -1)
        val mode = context.getSystemService(AudioManager::class.java).ringerMode
        if (!incoming || mode == AudioManager.RINGER_MODE_NORMAL) track.play()
        if (incoming && mode != AudioManager.RINGER_MODE_SILENT) vibrate(nature)
    }

    private fun vibrate(nature: AudioAttributes) {
        val beat = VibrationEffect.createWaveform(LongArray(BEAT.size * (RINGS_FOR / BEAT.sum()).toInt()) { BEAT[it % BEAT.size] }, -1)
        if (Build.VERSION.SDK_INT >= 33) {
            vibrator.vibrate(beat, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_RINGTONE))
        } else {
            @Suppress("DEPRECATION")
            vibrator.vibrate(beat, nature)
        }
    }

    fun stop() {
        vibrator.cancel()
        track.release()
    }
}
