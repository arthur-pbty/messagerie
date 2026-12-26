package fr.arthurp.messagerie

import android.Manifest
import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.os.Parcelable
import android.service.notification.StatusBarNotification
import androidx.test.platform.app.InstrumentationRegistry
import fr.arthurp.messagerie.engine.Draft
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.News
import fr.arthurp.messagerie.engine.Reason
import fr.arthurp.messagerie.engine.Stage
import fr.arthurp.messagerie.engine.Told
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test

/** Les réveils passent vraiment par Google : ces essais ont besoin d'Internet. */
class AlertsTest {
    private val phone = Phone()

    @get:Rule
    val rules = phone.rule
    private val manager get() = app.getSystemService(NotificationManager::class.java)

    @Before
    fun allow() {
        val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
        val needed = listOf(Manifest.permission.RECORD_AUDIO, Manifest.permission.POST_NOTIFICATIONS)
        needed.forEach { automation.grantRuntimePermission(app.packageName, it) }
        manager.cancelAll()
    }

    private fun shown(category: String): StatusBarNotification? =
        manager.activeNotifications.find { it.notification.category == category }

    private fun texts(): List<String> {
        val extras = shown(Notification.CATEGORY_MESSAGE)?.notification?.extras ?: return emptyList()
        val all = extras.getParcelableArray(Notification.EXTRA_MESSAGES, Parcelable::class.java)
        return Notification.MessagingStyle.Message.getMessagesFromBundleArray(all).map { it.text.toString() }
    }

    /** Un ami, et la personne veut être prévenue. Son téléphone est rangé. */
    private fun warned(): Friend {
        val tom = phone.with("Tom")
        phone.onMain { phone.session.back() }
        phone.sees("Être prévenu quand un ami")
        phone.reachable()
        phone.tap("Me prévenir sur cet appareil")
        phone.seesNot("Être prévenu quand un ami")
        assertEquals(Alerts.State.On, phone.session.alerts.state)
        phone.leave()
        return tom
    }

    @Test
    fun a_message_shows_while_the_app_is_away() {
        val tom = warned()
        tom.send("Tu es là ?")
        phone.away("la notification") { texts() == listOf("Tu es là ?") }
        val public = shown(Notification.CATEGORY_MESSAGE)!!.notification.publicVersion
        assertEquals("Nouveau message", public.extras.getString(Notification.EXTRA_TITLE))
        assertFalse(public.extras.toString().contains("Tu es là"))
        val sent = tom.message("Tu es là ?")
        tom.send("Oups")
        phone.away("les deux") { texts() == listOf("Tu es là ?", "Oups") }
        // Le réveil est fini : il en faut un autre pour l'apprendre.
        Thread.sleep(6_000)
        tom.does { deleteForAll(it, sent.id) }
        phone.away("sans le message effacé") { texts() == listOf("Oups") }
        phone.comeBack()
        phone.until("plus rien") { manager.activeNotifications.isEmpty() }
    }

    @Test
    fun my_own_message_does_not_hide_the_friend_s() {
        val tom = warned()
        tom.send("Tu viens ?")
        phone.away("la notification") { texts() == listOf("Tu viens ?") }
        // D'un autre appareil, ou parti seulement maintenant.
        val id = phone.session.conversations.single().id
        phone.does { send(id, Draft("J'arrive", null, null, null)) }
        tom.receives("J'arrive")
        tom.send("Super")
        phone.away("les siens seulement", { texts() }) { texts() == listOf("Tu viens ?", "Super") }
    }

    /** Sans réponse au bout de dix secondes, Android dit que l'app ne répond plus. */
    @Test
    fun a_wake_is_answered_even_while_the_app_closes() {
        val tom = warned()
        val before = stuck()
        phone.reborn {
            tom.send("Tu es là ?")
            Thread.sleep(16_000)
        }
        assertEquals(before, stuck())
    }

    private fun stuck(): Int = phone.told("dumpsys dropbox data_app_anr").lines().count { "data_app_anr (" in it }

    @Test
    fun a_vanishing_message_rings_only_once() {
        val tom = warned()
        tom.does { setTimer(it, 3_600u) }
        tom.send("Secret")
        phone.away("la notification") { "Secret" in texts() }
        val first = shown(Notification.CATEGORY_MESSAGE)!!
        assertEquals(0, first.notification.timeoutAfter)
        phone.reborn {}
        Thread.sleep(4_000)
        assertEquals(first.postTime, shown(Notification.CATEGORY_MESSAGE)!!.postTime)
    }

    @Test
    fun starting_over_forgets_the_agreement() {
        val _ = warned()
        phone.comeBack()
        assertTrue(phone.session.alerts.wanted)
        phone.onMain { phone.session.startOver() }
        phone.sees("Créer un compte")
        phone.until("l'accord oublié") { !phone.session.alerts.answered }
    }

    @Test
    fun a_message_shows_when_the_app_has_to_start_for_it() {
        val tom = warned()
        tom.send("Zéro")
        phone.away("la première") { texts() == listOf("Zéro") }
        phone.reborn {
            tom.send("Un")
            tom.send("Deux")
        }
        phone.away("les deux", { texts() }) { texts() == listOf("Un", "Deux") }
        // Ce qui est déjà annoncé ne l'est pas une deuxième fois.
        val first = shown(Notification.CATEGORY_MESSAGE)!!.postTime
        phone.reborn {}
        Thread.sleep(4_000)
        assertEquals(first, shown(Notification.CATEGORY_MESSAGE)!!.postTime)
    }

    @Test
    fun the_first_messages_of_a_friend_all_show() {
        val tom = warned()
        phone.reborn {
            tom.send("Un")
            tom.send("Deux")
            // Arrivés chez le serveur tous les deux : l'app ne les voit pas venir un par un.
            tom.until { news -> news.conversations.single().last.let { it?.text == "Deux" && it.seq != null } }
        }
        phone.away("les deux", { texts() }) { texts() == listOf("Un", "Deux") }
    }

    /** Le serveur compte les non lus, et le moteur dit parfois un message avant d'avoir le compte. */
    @Test
    fun only_what_is_not_read_shows_and_nothing_is_lost() {
        val tom = phone.with("Tom")
        tom.send("Zéro")
        phone.sees("Zéro")
        val model = phone.session.conversations.single()
        val zero = model.last!!
        phone.onMain { phone.session.close() }
        phone.onMain {
            val notices = Notices(app)
            fun says(unread: Int, last: Message?, vararg arrived: Message) {
                val one = model.copy(id = "essai", unread = unread.toUInt(), last = last)
                notices.heard(
                    News(null, false, listOf(one), arrived.map { Told("essai", it) }, emptyList(), emptyList(), emptyList(), emptyList(), true),
                    telling = true,
                )
            }
            val (un, deux, trois) = listOf("Un", "Deux", "Trois").mapIndexed { rank, text ->
                zero.copy(id = text, seq = 10L + rank, text = text)
            }
            says(0, null)
            assertEquals(emptyList<String>(), texts())
            says(0, un, un)
            assertEquals(emptyList<String>(), texts())
            says(1, un)
            assertEquals(listOf("Un"), texts())
            says(1, deux, deux)
            assertEquals(listOf("Deux"), texts())
            says(2, deux)
            assertEquals(listOf("Un", "Deux"), texts())
            assertEquals(2, notices.rung)
            // Les deux premiers viennent d'être lus sur un autre appareil.
            says(1, trois, trois)
            assertEquals(listOf("Trois"), texts())
            says(0, trois)
            assertEquals(emptyList<String>(), texts())
        }
    }

    @Test
    fun a_call_rings_while_the_app_is_away_and_can_be_declined() {
        val tom = warned()
        tom.does { call(it, false) }
        phone.away("l'appel") { shown(Notification.CATEGORY_CALL)?.notification?.channelId == "ringing" }
        val notification = shown(Notification.CATEGORY_CALL)!!.notification
        assertEquals("Tom", notification.extras.getString(Notification.EXTRA_TITLE))
        notification.extras.getParcelable(Notification.EXTRA_DECLINE_INTENT, PendingIntent::class.java)!!.send()
        tom.untilCall("le refus") { it?.reason == Reason.DECLINED }
        phone.away("plus de sonnerie") { shown(Notification.CATEGORY_CALL) == null }
    }

    @Test
    fun a_call_that_stops_no_longer_rings() {
        val tom = warned()
        tom.does { call(it, false) }
        phone.away("l'appel") { shown(Notification.CATEGORY_CALL) != null }
        tom.does { hangUp() }
        phone.away("plus de sonnerie") { shown(Notification.CATEGORY_CALL) == null }
        phone.away("l'appel manqué") { texts() == listOf("Appel manqué") }
    }

    @Test
    fun a_call_is_answered_from_its_notification() {
        val tom = warned()
        tom.does { call(it, false) }
        phone.away("l'appel") { shown(Notification.CATEGORY_CALL) != null }
        shown(Notification.CATEGORY_CALL)!!.notification.extras
            .getParcelable(Notification.EXTRA_ANSWER_INTENT, PendingIntent::class.java)!!.send()
        tom.untilCall("la parole") { it?.stage == Stage.TALKING && it.friendMicro }
        phone.away("l'appel en cours") { shown(Notification.CATEGORY_CALL)?.notification?.channelId == "calls" }
        phone.tap("Raccrocher")
        tom.untilCall("la fin") { it?.reason == Reason.ENDED }
        phone.away("l'écran d'appel fermé") { phone.session.calls.now == null }
        phone.away("plus rien") { shown(Notification.CATEGORY_CALL) == null }
        // Hors du verrou, la personne rouvre l'app d'elle-même.
        phone.shell("am start -n ${app.packageName}/fr.arthurp.messagerie.MainActivity")
        phone.sees("Mon compte")
    }

    @Test
    fun a_locked_phone_talks_without_showing_the_conversations() {
        val tom = warned()
        phone.locked {
            tom.does { call(it, false) }
            phone.away("l'appel") { shown(Notification.CATEGORY_CALL) != null }
            phone.sees("Tom t'appelle")
            // Sans elle, les discussions seraient derrière.
            assertFalse(phone.session.calls.visible)
            phone.tap("Répondre")
            tom.untilCall("la parole") { it?.stage == Stage.TALKING && it.friendMicro }
            phone.tap("Revenir à la discussion")
            Thread.sleep(2_000)
            assertFalse("le code d'abord", phone.session.calls.visible)
            phone.shell("input keyevent KEYCODE_BACK")
            phone.away("l'appel de nouveau") { !phone.session.calls.folded }
            tom.does { hangUp() }
            phone.away("l'écran d'appel fermé") { phone.session.calls.now == null }
        }
        phone.shell("am start -n ${app.packageName}/fr.arthurp.messagerie.MainActivity")
        phone.sees("Tom")
    }

    @Test
    fun nothing_shows_once_turned_off() {
        val tom = warned()
        phone.comeBack()
        phone.openAccount()
        phone.tap("Ne plus me prévenir")
        phone.sees("Même si l'app est fermée")
        phone.leave()
        tom.send("Tu dors ?")
        Thread.sleep(6_000)
        assertEquals(0, manager.activeNotifications.size)
    }
}
