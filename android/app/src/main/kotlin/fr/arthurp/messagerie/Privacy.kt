package fr.arthurp.messagerie

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import fr.arthurp.messagerie.engine.Engine
import fr.arthurp.messagerie.engine.Settings
import fr.arthurp.messagerie.engine.StorageUse
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** Les réglages du compte, les mêmes sur tous ses appareils. */
class Privacy(private val session: Session) {
    /** Comme sur le serveur. Absents tant qu'il n'a pas répondu. */
    var known by mutableStateOf<Settings?>(null)
        private set

    /** La place prise. Sans importance si elle manque : la liste des appareils dit déjà la panne. */
    var storage by mutableStateOf<StorageUse?>(null)
        private set

    /** La durée cochée, pas encore appliquée si elle n'est pas celle de `known`. */
    var keep by mutableStateOf<UInt?>(null)
        private set

    /** La durée vient d'être appliquée. */
    var saved by mutableStateOf(false)
        private set

    /** Le code de l'erreur. */
    var failure by mutableStateOf<String?>(null)
        private set

    /** La durée cochée ferait disparaître des messages. */
    val shortens: Boolean
        get() {
            val before = (known ?: return false).keep
            val chosen = keep ?: return false
            return before == null || chosen < before
        }

    /** La présence demandée, tant que le serveur n'a pas répondu. */
    private var asked: Boolean? = null

    /** La présence que garde le serveur. */
    private var confirmed = false

    /** Le nombre de changements de présence demandés. */
    private var changes = 0

    /** Une demande à la fois : une réponse en retard ne défait pas un choix. */
    private val turn = Mutex()

    fun choose(chosen: UInt?) {
        keep = chosen
        saved = false
    }

    /** Demande tout au serveur. Relu en revenant sur l'écran : ce qu'on savait reste s'il ne répond pas. */
    suspend fun read() {
        val error = check()
        failure = error.takeIf { known == null }
        weigh()
    }

    /** Relit les réglages : un autre appareil a pu les changer. Rend le code de l'erreur. */
    private suspend fun check(): String? = inTurn {
        val found = settings()
        confirmed = found.presence
        // Un choix en cours reste.
        if (keep == known?.keep) keep = found.keep
        known = found.copy(presence = asked ?: found.presence)
    }

    /** Se voit tout de suite, et se défait si le serveur refuse. */
    suspend fun show(presence: Boolean) {
        val before = known ?: return
        if (before.presence == presence) return
        val mine = ++changes
        asked = presence
        known = before.copy(presence = presence)
        val error = inTurn {
            showPresence(presence)
            confirmed = presence
        }
        // Un autre choix a suivi : à lui de répondre.
        if (mine != changes) return
        asked = null
        failure = error
        known = known?.copy(presence = confirmed)
    }

    /** Applique la durée cochée, sauf s'il faut d'abord demander : rend alors `true`. */
    suspend fun applyOrAsk(): Boolean {
        // Un autre appareil a pu la changer : sans le savoir, on ne dirait pas ce qui va disparaître.
        failure = check()
        if (failure != null) return false
        if (shortens) return true
        failure = apply()
        return false
    }

    /** Applique la durée cochée. Rend le code de l'erreur. */
    suspend fun apply(): String? {
        val chosen = keep
        val error = inTurn {
            keepMessages(chosen)
            known = known?.copy(keep = chosen)
            saved = keep == chosen
        }
        if (error == null) weigh()
        return error
    }

    private suspend fun inTurn(work: suspend Engine.() -> Unit): String? = turn.withLock { session.attempt(work) }

    private suspend fun weigh() {
        session.attempt { storage = storageUse() }
    }
}
