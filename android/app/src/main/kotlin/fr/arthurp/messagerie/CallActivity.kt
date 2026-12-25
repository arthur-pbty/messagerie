package fr.arthurp.messagerie

import android.app.KeyguardManager
import android.content.Intent
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.view.KeyEvent
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import fr.arthurp.messagerie.engine.Stage
import fr.arthurp.messagerie.ui.Lined
import fr.arthurp.messagerie.ui.Theme
import fr.arthurp.messagerie.ui.colors

/**
 * L'appel seul, par-dessus l'écran verrouillé. Aucune discussion ne s'y voit : pour cela,
 * il faut déverrouiller le téléphone.
 */
class CallActivity : ComponentActivity() {
    private val session get() = (application as App).session

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT))
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= 27) {
            setShowWhenLocked(true)
            setTurnScreenOn(true)
        } else {
            @Suppress("DEPRECATION")
            window.addFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED or WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON)
        }
        if (savedInstanceState == null) follow(intent)
        setContent {
            Theme {
                val call = session.calls.now
                val friend = session.conversations.find { it.id == call?.conversation }?.friend
                Lined(friend ?: Lining.EXAMPLE_ID, Modifier.fillMaxSize().background(colors.lining))
                LaunchedEffect(call == null) { if (call == null) finish() }
                Calling(session, ::openApp)
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        follow(intent)
    }

    private fun follow(intent: Intent) {
        val call = session.calls.now ?: return
        if (intent.action == ANSWER && call.stage == Stage.RINGING) session.calls.answer(call.video)
    }

    /** La discussion, une fois le téléphone déverrouillé. */
    private fun openApp() {
        val open = {
            startActivity(Intent(this, MainActivity::class.java))
            finish()
        }
        val lock = getSystemService(KeyguardManager::class.java)
        if (!lock.isKeyguardLocked) return open()
        lock.requestDismissKeyguard(
            this,
            object : KeyguardManager.KeyguardDismissCallback() {
                override fun onDismissSucceeded() = open()

                // La personne a renoncé : l'appel reste en grand.
                override fun onDismissCancelled() {
                    session.calls.folded = false
                }
            },
        )
    }

    /** Comme pour un appel ordinaire : une touche de volume fait taire la sonnerie. */
    override fun onKeyDown(code: Int, event: KeyEvent): Boolean {
        val volume = code == KeyEvent.KEYCODE_VOLUME_DOWN || code == KeyEvent.KEYCODE_VOLUME_UP
        if (!volume || session.calls.now?.stage != Stage.RINGING) return super.onKeyDown(code, event)
        session.calls.hush()
        return true
    }

    companion object {
        const val ANSWER = "fr.arthurp.messagerie.ANSWER"
    }
}
