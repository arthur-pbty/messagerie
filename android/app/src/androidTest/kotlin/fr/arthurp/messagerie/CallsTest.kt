package fr.arthurp.messagerie

import android.Manifest
import android.app.Notification
import android.app.NotificationManager
import android.media.AudioAttributes
import android.media.AudioManager
import androidx.test.platform.app.InstrumentationRegistry
import fr.arthurp.messagerie.engine.LinkTold
import fr.arthurp.messagerie.engine.Reason
import fr.arthurp.messagerie.engine.Stage
import java.util.concurrent.atomic.AtomicInteger
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test

class CallsTest {
    private val phone = Phone()

    @get:Rule
    val rules = phone.rule
    private val calls get() = phone.session.calls

    @Before
    fun allow() {
        val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
        val needed = listOf(Manifest.permission.RECORD_AUDIO, Manifest.permission.CAMERA, Manifest.permission.POST_NOTIFICATIONS)
        needed.forEach { automation.grantRuntimePermission(app.packageName, it) }
    }

    private fun recordings() = app.getSystemService(AudioManager::class.java).activeRecordingConfigurations.size

    private fun notification(): Notification? =
        app.getSystemService(NotificationManager::class.java).activeNotifications.firstOrNull()?.notification

    @Test
    fun a_friend_calls_and_we_talk() {
        val tom = phone.with("Tom")
        tom.does { call(it, false) }
        phone.sees("Tom t'appelle")
        phone.tap("Répondre")
        phone.sees("0:0")
        tom.untilCall("la parole") { it?.stage == Stage.TALKING && it.friendMicro }
        phone.until("deux micros") { recordings() == 2 }
        phone.tap("Couper le micro")
        tom.untilCall("notre micro coupé") { it?.friendMicro == false }
        phone.until("le nôtre fermé pour de bon") { recordings() == 1 }
        tom.does { toggleMicro() }
        phone.sees("Tom a coupé son micro")
        phone.tap("Rallumer le micro")
        tom.untilCall("notre micro") { it?.friendMicro == true }
        phone.tap("Raccrocher")
        tom.untilCall("la fin") { it?.reason == Reason.ENDED }
        phone.sees("Appel terminé")
        // Il se ferme tout seul.
        phone.seesNot("Appel terminé")
        phone.sees("Appel, ")
        phone.until("plus rien d'ouvert") { recordings() == 0 }
        assertEquals(AudioManager.MODE_NORMAL, app.getSystemService(AudioManager::class.java).mode)
    }

    @Test
    fun we_call_and_see_each_other() {
        val tom = phone.with("Tom")
        phone.tap("Visio")
        phone.sees("Appel…")
        tom.untilCall("la sonnerie") { it?.stage == Stage.RINGING && it.video }
        tom.does { answerCall(true) }
        phone.seesNamed("Image de Tom")
        phone.seesNamed("Ton image")
        tom.untilCall("notre caméra") { it?.friendCamera == true }
        val before = tom.line.images.get()
        phone.until("nos images chez Tom") { tom.line.images.get() > before + 20 }
        val seen = AtomicInteger()
        phone.onMain { calls.friend.showOn { seen.incrementAndGet() } }
        phone.until("les images de Tom") { seen.get() > 10 }
        val front = calls.now!!.front
        phone.tap("Changer de caméra")
        phone.until("l'autre caméra") { calls.now?.front == !front && calls.now?.camera == true }
        val turned = tom.line.images.get()
        phone.until("ses images chez Tom") { tom.line.images.get() > turned + 20 }
        phone.tap("Éteindre la caméra")
        tom.untilCall("notre caméra éteinte") { it?.friendCamera == false }
        assertNull(calls.now!!.problem)
        tom.does { hangUp() }
        phone.sees("Appel terminé")
    }

    @Test
    fun a_call_can_be_declined_then_returned() {
        val tom = phone.with("Tom")
        tom.does { call(it, false) }
        phone.tap("Refuser")
        tom.untilCall("le refus") { it?.reason == Reason.DECLINED }
        phone.sees("Appel refusé")
        tom.does { dismissCall() }
        phone.tap("Rappeler")
        tom.untilCall("la sonnerie") { it?.stage == Stage.RINGING }
        tom.does { declineCall() }
        phone.sees("Pas de réponse")
    }

    @Test
    fun a_call_goes_on_beside_the_app() {
        val tom = phone.with("Tom")
        phone.tap("Appeler")
        tom.untilCall("la sonnerie") { it?.stage == Stage.RINGING }
        tom.does { answerCall(false) }
        phone.sees("0:0")
        phone.tap("Revenir à la discussion")
        phone.says("Je t'envoie l'adresse")
        tom.receives("Je t'envoie l'adresse")
        phone.tap("Revenir")
        phone.seesNamed("Couper le micro")
        phone.leave()
        phone.until("l'appel à côté de l'heure") { notification()?.extras?.getString(Notification.EXTRA_TITLE) == "Tom" }
        Thread.sleep(3_000)
        assertEquals(Stage.TALKING, tom.call?.stage)
        notification()!!.actions.single { it.title.toString().isNotEmpty() }.actionIntent.send()
        tom.untilCall("la fin") { it?.reason == Reason.ENDED }
        phone.until("plus rien à côté de l'heure") { notification() == null }
        phone.comeBack()
        phone.sees("Appel terminé")
    }

    @Test
    fun a_message_that_comes_under_the_call_is_not_read_yet() {
        val tom = phone.with("Tom")
        phone.tap("Appeler")
        tom.untilCall("la sonnerie") { it?.stage == Stage.RINGING }
        tom.does { answerCall(false) }
        phone.sees("0:0")
        tom.send("Tu me vois ?")
        val unread = { phone.session.conversations.single().unread }
        phone.until("le message") { phone.session.conversations.single().last?.text == "Tu me vois ?" }
        // Sans rien regarder, l'app d'essai n'avancerait pas.
        repeat(10) {
            phone.seesNamed("Couper le micro")
            Thread.sleep(200)
        }
        assertEquals(1u, unread())
        phone.tap("Revenir à la discussion")
        phone.until("lu") { unread() == 0u }
    }

    @Test
    fun a_phone_put_away_keeps_ringing_beside_the_clock() {
        val tom = phone.with("Tom")
        tom.does { call(it, false) }
        phone.sees("Tom t'appelle")
        phone.until("la sonnerie") { ringing() }
        phone.leave()
        phone.away("de quoi répondre") { notification()?.channelId == "ringing" }
        assertTrue(ringing())
        phone.comeBack()
        phone.until("plus rien à côté de l'heure") { notification() == null }
        assertTrue(ringing())
        phone.tap("Refuser")
        phone.until("le silence") { !ringing() }
    }

    private fun ringing() = app.getSystemService(AudioManager::class.java).activePlaybackConfigurations
        .any { it.audioAttributes.usage == AudioAttributes.USAGE_NOTIFICATION_RINGTONE }

    @Test
    fun a_strange_word_from_the_other_app_is_ignored() {
        assertEquals(LinkTold.Bye, Link.understood("\"bye\""))
        assertEquals(LinkTold.Media(true, false), Link.understood("{\"micro\":true,\"camera\":false}"))
        for (strange in listOf("", "{", "[]", "12", "null", "{\"micro\":true}", "{\"micro\":\"oui\",\"camera\":1}")) {
            assertNull(strange, Link.understood(strange))
        }
    }
}
