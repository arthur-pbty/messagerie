package fr.arthurp.messagerie

import android.Manifest
import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.os.Parcelable
import android.service.notification.StatusBarNotification
import androidx.test.platform.app.InstrumentationRegistry
import fr.arthurp.messagerie.engine.Reason
import fr.arthurp.messagerie.engine.Stage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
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
        tom.does { deleteForAll(it, sent.id) }
        phone.away("sans le message effacé") { texts() == listOf("Oups") }
        phone.comeBack()
        phone.until("plus rien") { manager.activeNotifications.isEmpty() }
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
    fun nothing_shows_once_turned_off() {
        val tom = warned()
        phone.comeBack()
        phone.tap("Mon compte")
        phone.tap("Ne plus me prévenir")
        phone.sees("Même si l'app est fermée")
        phone.leave()
        tom.send("Tu dors ?")
        Thread.sleep(6_000)
        assertEquals(0, manager.activeNotifications.size)
    }
}
