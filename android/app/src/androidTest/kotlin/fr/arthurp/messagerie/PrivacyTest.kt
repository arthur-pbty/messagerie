package fr.arthurp.messagerie

import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

class PrivacyTest {
    private val phone = Phone()

    @get:Rule
    val rules = phone.rule

    private fun does(work: suspend Privacy.() -> Unit) = runBlocking(Dispatchers.Main) { privacy.work() }
    private val privacy by lazy { Privacy(phone.session) }

    /** Tous partent au même instant, dans cet ordre. */
    private suspend fun together(vararg works: suspend () -> Unit) = coroutineScope {
        works.forEach { launch(start = CoroutineStart.UNDISPATCHED) { it() } }
    }

    @Test
    fun another_device_kept_everything_meanwhile() {
        phone.signUp("Léa")
        phone.does { keepMessages(7u * 86_400u) }
        phone.openAccount()
        phone.tap("30\u00A0jours")
        // Plus long que 7 jours, mais plus court que toujours.
        phone.does { keepMessages(null) }
        phone.tap("Appliquer")
        phone.sees("Garder tes messages 30\u00A0jours seulement")
        phone.tap("Effacer les anciens")
        phone.sees("C'est fait.")
        assertEquals(30u * 86_400u, phone.does { settings() }.keep)
        // Plus longtemps : rien à perdre, rien à demander.
        phone.tap("Toujours")
        phone.tap("Appliquer")
        phone.sees("C'est fait.")
        assertNull(phone.does { settings() }.keep)
    }

    @Test
    fun the_last_choice_wins() {
        phone.signUp("Léa")
        does { read() }
        // Relu pendant que le choix part : la réponse d'avant ne le défait pas.
        does { together({ read() }, { show(false) }, { read() }) }
        assertFalse(privacy.known!!.presence)
        assertFalse(phone.does { settings() }.presence)
        does { together({ show(true) }, { show(false) }, { show(true) }) }
        assertTrue(privacy.known!!.presence)
        assertTrue(phone.does { settings() }.presence)
        does { together({ read() }, { show(false) }) }
        assertFalse(privacy.known!!.presence)
    }

    @Test
    fun what_is_refused_comes_back() {
        phone.signUp("Léa")
        does { read() }
        assertNull(privacy.failure)
        runBlocking(Dispatchers.Main) { phone.session.attempt { phone.session.leaving { logout() } } }
        // Refusés l'un après l'autre : comme sur le serveur.
        does { together({ show(false) }, { show(true) }) }
        assertTrue(privacy.known!!.presence)
        assertNotNull(privacy.failure)
        does { together({ show(false) }, { show(true) }, { show(false) }) }
        assertTrue(privacy.known!!.presence)
        does { choose(86_400u) }
        assertNotNull(runBlocking(Dispatchers.Main) { privacy.apply() })
        assertNull(privacy.known!!.keep)
        assertFalse(privacy.saved)
    }
}
