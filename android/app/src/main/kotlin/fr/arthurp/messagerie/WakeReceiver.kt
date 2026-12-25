package fr.arthurp.messagerie

import android.app.Activity
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.PowerManager
import android.os.Process
import android.os.SystemClock
import kotlinx.coroutines.launch

/** Android laisse dix secondes, démarrage de l'app compris. */
private const val LONGEST = 9_000L
private const val SHORTEST = 4_000L

/** Google réveille l'app : il y a du nouveau, il ne sait pas quoi. */
class WakeReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Google.WOKEN) return
        val session = (context.applicationContext as App).session
        val awake = context.getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "messagerie:reveil")
        val started = SystemClock.elapsedRealtime() - Process.getStartElapsedRealtime()
        val patience = if (started < LONGEST) maxOf(LONGEST - started, SHORTEST) else LONGEST
        // Sinon, ce n'est qu'une annonce à corriger : sans réseau, il n'y a rien à dire.
        val urgent = intent.getStringExtra("google.original_priority") != "normal"
        awake.acquire(LONGEST)
        val answers = isOrderedBroadcast
        val pending = goAsync()
        val _ = session.scope.launch { session.woken(patience, urgent) }.invokeOnCompletion {
            // Même si l'app se ferme à cet instant : sans réponse, Android dit qu'elle est bloquée.
            // Google aussi l'attend, pour savoir le réveil reçu.
            if (answers) pending.resultCode = Activity.RESULT_OK
            pending.finish()
            if (awake.isHeld) awake.release()
        }
    }
}
