package fr.arthurp.messagerie

import android.app.Activity
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.PowerManager
import kotlinx.coroutines.launch

/** Android laisse dix secondes. */
private const val LONGEST = 9_000L

/** Google réveille l'app : il y a du nouveau, il ne sait pas quoi. */
class WakeReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Google.WOKEN) return
        val session = (context.applicationContext as App).session
        val awake = context.getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "messagerie:reveil")
        awake.acquire(LONGEST)
        val answers = isOrderedBroadcast
        val pending = goAsync()
        session.scope.launch {
            try {
                session.woken(LONGEST)
            } finally {
                // Google attend cette réponse pour savoir le réveil reçu.
                if (answers) pending.resultCode = Activity.RESULT_OK
                pending.finish()
                if (awake.isHeld) awake.release()
            }
        }
    }
}
