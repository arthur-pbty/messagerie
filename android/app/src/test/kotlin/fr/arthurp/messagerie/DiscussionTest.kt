package fr.arthurp.messagerie

import fr.arthurp.messagerie.engine.Content
import fr.arthurp.messagerie.engine.Failure
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.News
import fr.arthurp.messagerie.engine.Page
import fr.arthurp.messagerie.engine.State
import fr.arthurp.messagerie.engine.Told
import fr.arthurp.messagerie.engine.ToldChange
import fr.arthurp.messagerie.engine.What
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DiscussionTest {
    private val scope = CoroutineScope(Dispatchers.Unconfined)

    private fun message(seq: Long?, text: String = "m$seq", fromMe: Boolean = false, id: String = "id$seq") =
        Message(
            id, seq, fromMe, seq, text, Content.Text, null, false, null, emptyList(),
            if (seq == null) State.PENDING else State.SENT,
        )

    private fun news(
        vararg messages: Message,
        changes: List<ToldChange> = emptyList(),
        reload: List<String> = emptyList(),
    ) = News(null, true, emptyList(), messages.map { Told("d", it) }, changes, reload, emptyList(), true)

    private fun Discussion.texts() = messages.map { it.message.text }

    /** Des pages de 50, comme le moteur. */
    private fun pages(count: () -> Int): suspend (Long?) -> Page = { before ->
        val last = (before ?: (count() + 1L)) - 1
        val first = maxOf(1, last - 49)
        Page((first..last).map { message(it) }, first > 1)
    }

    @Test
    fun readsPageByPage() {
        val one = Discussion("d", scope, ask = pages { 120 })
        one.load()
        assertEquals("m71" to "m120", one.texts().first() to one.texts().last())
        assertTrue(one.more)
        one.older()
        one.older()
        assertEquals(120, one.messages.size)
        assertFalse(one.more)
    }

    @Test
    fun rereadingKeepsWhatWasShown() {
        var count = 120
        val one = Discussion("d", scope, ask = pages { count })
        one.load()
        one.older()
        count = 125
        one.heard(news(reload = listOf("d")))
        // La page qui contient le plus ancien, m21, revient en entier.
        assertEquals("m1" to "m125", one.texts().first() to one.texts().last())
    }

    @Test
    fun aFailureWaitsForThePerson() {
        val all = pages { 120 }
        var asked = 0
        var broken = false
        val one = Discussion("d", scope) {
            asked++
            if (broken) throw Failure.Refused("network") else all(it)
        }
        one.load()
        broken = true
        one.older()
        assertEquals("network", one.failure)
        assertEquals("m71" to 2, one.texts().first() to asked)
        broken = false
        one.retry()
        assertNull(one.failure)
        assertEquals("ce sont les anciens qui manquaient", "m21", one.texts().first())
    }

    @Test
    fun showsWhatThePhoneKeptAtOnce() {
        val answer = CompletableDeferred<Page>()
        val kept = Page(listOf(message(1), message(2)), false)
        val one = Discussion("d", scope, { kept }) { answer.await() }
        one.load()
        one.heard(news(message(4)))
        assertEquals(listOf("m1", "m2", "m4"), one.texts())
        // Le premier a été effacé depuis.
        answer.complete(Page(listOf(message(2), message(3)), false))
        assertEquals(listOf("m2", "m3", "m4"), one.texts())
    }

    @Test
    fun whatArrivesDuringAReadingIsKept() {
        val answer = CompletableDeferred<Page>()
        val one = Discussion("d", scope) { answer.await() }
        one.load()
        one.heard(news(message(3)))
        answer.complete(Page(listOf(message(1), message(2)), false))
        assertEquals(listOf("m1", "m2", "m3"), one.texts())
    }

    @Test
    fun aSentMessageKeepsItsPlace() {
        val one = Discussion("d", scope) { Page(listOf(message(1)), false) }
        one.load()
        val saved = CompletableDeferred<Message>()
        scope.launch { one.send(" Salut ") { saved.await() } }
        assertEquals(listOf("m1", "Salut"), one.texts())
        assertTrue(one.messages.last().unsaved)
        val key = one.messages.last().key
        // Le moteur annonce l'envoi avant de répondre.
        one.heard(news(message(2, "Salut", fromMe = true, id = "x")))
        saved.complete(message(null, "Salut", fromMe = true, id = "x"))
        assertEquals(listOf("m1", "Salut"), one.texts())
        assertEquals(key, one.messages.last().key)
        assertEquals(State.SENT, one.messages.last().message.state)
    }

    @Test
    fun aFailedReadingSaysWhy() {
        var broken = true
        val one = Discussion("d", scope) {
            if (broken) throw Failure.Refused("network")
            Page(listOf(message(1)), false)
        }
        one.load()
        assertEquals("network", one.failure)
        broken = false
        one.load()
        assertNull(one.failure)
        assertEquals(listOf("m1"), one.texts())
    }

    @Test
    fun onlyTheAuthorEditsOrDeletes() {
        val one = Discussion("d", scope) { Page(listOf(message(1), message(2, fromMe = true)), false) }
        one.load()
        val edit = { id: String, fromMe: Boolean -> ToldChange("d", id, fromMe, What.Edited("x")) }
        one.heard(news(changes = listOf(edit("id1", true), edit("id2", true))))
        assertEquals(listOf("m1", "x"), one.texts())
        one.heard(news(changes = listOf(ToldChange("d", "id1", false, What.Deleted))))
        assertEquals(Content.Deleted, one.messages.first().message.content)
        val love = ToldChange("d", "id2", false, What.Reaction("❤️"))
        one.heard(news(changes = listOf(love)))
        assertEquals("❤️", one.messages.last().message.reactions.single().emoji)
    }
}
