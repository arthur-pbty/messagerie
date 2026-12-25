package fr.arthurp.messagerie

import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SuggestionsTest {
    private val paris = ZoneId.of("Europe/Paris")

    private fun at(text: String) =
        suggestions(LocalDateTime.parse(text).atZone(paris)).map { (label, at) -> label to "${at.toLocalDateTime()}" }

    @Test
    fun suggestsNearAndUsefulTimes() {
        val tonight = R.string.tonight
        val tomorrow = R.string.tomorrow
        // Vendredi.
        assertEquals(
            listOf(tonight to "2026-12-25T20:00", tomorrow to "2026-12-26T08:00", R.string.monday to "2026-12-28T08:00"),
            at("2026-12-25T19:30"),
        )
        assertEquals(listOf(tomorrow, R.string.monday), at("2026-12-25T19:31").map { it.first })
        assertEquals(
            listOf(R.string.this_morning to "2026-12-25T08:00", tonight to "2026-12-25T20:00", R.string.monday to "2026-12-28T08:00"),
            at("2026-12-25T04:59"),
        )
        assertEquals("dimanche", listOf(tonight, tomorrow), at("2026-12-27T10:00").map { it.first })
        assertEquals("lundi", R.string.next_monday to "2027-01-04T08:00", at("2026-12-28T10:00").last())
        // La nuit où l'heure change, 8:00 reste 8:00.
        assertEquals(tomorrow to "2027-03-28T08:00", at("2027-03-27T10:00")[1])
    }

    @Test
    fun oneEmojiAndOnlyOne() {
        for (emoji in listOf("👍", "❤️", "👨‍👩‍👧", "1️⃣", "🇫🇷", "👩🏼")) assertTrue(emoji, isEmoji(emoji))
        for (text in listOf("", "a", "ok", "👍👍", "👍 ", "1", "é")) assertFalse(text, isEmoji(text))
    }
}
