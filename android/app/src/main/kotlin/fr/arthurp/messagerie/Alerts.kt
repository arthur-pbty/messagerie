package fr.arthurp.messagerie

import android.Manifest
import android.app.NotificationManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import fr.arthurp.messagerie.engine.Failure
import java.io.File
import java.util.UUID
import kotlinx.coroutines.launch

private const val NO = "non"

/** Prévenir cet appareil quand l'app est fermée. Sur le fil principal. */
class Alerts(private val context: Context, private val session: Session, dir: File) {
    enum class State {
        /** Pas encore su, ou ce serveur ne prévient pas. */
        Silent,

        /** Pas de services de Google. */
        Missing,

        /** Android ne montre pas nos notifications. */
        Blocked,
        Off,
        On,
    }

    var state by mutableStateOf(State.Silent)
        private set
    private val google = Google(context)
    private val kept = File(dir, "alerts")

    /**
     * Ce que la personne a répondu, sur cet appareil : le nom de l'abonnement chez Google,
     * un neuf à chaque accord, ou `NO`.
     */
    private var answer by mutableStateOf(if (kept.exists()) kept.readText() else null)

    /** Elle a déjà dit oui, ou « Plus tard ». */
    val answered: Boolean get() = answer != null
    val wanted: Boolean get() = answered && answer != NO
    private var key: String? = null

    /** Google ou le serveur n'a pas répondu : l'ancien abonnement ne vaut peut-être plus. */
    private var unsure = false

    val allowed: Boolean get() = context.getSystemService(NotificationManager::class.java).areNotificationsEnabled()

    /**
     * Ce qu'Android doit demander à la personne. Le micro aussi : au premier appel reçu,
     * téléphone verrouillé, il faudrait d'abord taper son code.
     */
    fun needed(): List<String> = buildList {
        if (Build.VERSION.SDK_INT >= 33) add(Manifest.permission.POST_NOTIFICATIONS)
        add(Manifest.permission.RECORD_AUDIO)
    }.filter { context.checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED }

    /** À chaque ouverture. Google change parfois l'adresse, et le serveur a pu l'oublier. */
    suspend fun open() {
        if (!google.here) {
            state = State.Missing
            return
        }
        val found = try {
            session.ask { pushKey() }
        } catch (_: Failure.Refused) {
            // Sans réseau : ce qui était en place l'est encore.
            if (wanted) state = if (allowed) State.On else State.Blocked
            return
        }
        key = found
        state = when {
            found == null -> State.Silent
            !wanted -> State.Off
            !allowed -> State.Blocked
            else -> State.On
        }
        unsure = answer?.takeIf { state == State.On }?.let { subscribe(it) } != null
    }

    /** La personne revient peut-être des réglages d'Android. */
    fun look() {
        if (session.account == null) return
        if (state == State.On && !allowed) state = State.Blocked
        // Pas encore su, faute de réseau, ou permis entre-temps.
        else if (state == State.Silent || unsure || state == State.Blocked && allowed) session.scope.launch { open() }
    }

    /** Une fois qu'Android a demandé. Rend le code de l'erreur, s'il y en a une. */
    suspend fun turnOn(): String? {
        val name = UUID.randomUUID().toString()
        val failure = if (allowed) subscribe(name) else null
        if (failure == null) {
            keep(name)
            unsure = false
            state = if (allowed) State.On else State.Blocked
        }
        return failure
    }

    suspend fun turnOff(): String? {
        val failure = session.attempt { unsubscribe() }
        if (failure != null) return failure
        val before = answer
        keep(NO)
        state = State.Off
        leave(before)
        return null
    }

    fun later() = keep(NO)

    /** Le compte n'est plus sur cet appareil : le serveur l'a déjà oublié. */
    suspend fun forget() {
        val _ = kept.delete()
        val before = answer
        answer = null
        state = State.Silent
        leave(before)
    }

    private suspend fun leave(name: String?) {
        if (name != null && name != NO) key?.let { google.unsubscribe(name, it) }
    }

    private suspend fun subscribe(name: String): String? {
        val address = google.subscribe(name, key ?: return "server") ?: return "google"
        return session.attempt { subscribe(address) }
    }

    private fun keep(answer: String) {
        kept.writeText(answer)
        this.answer = answer
    }
}
