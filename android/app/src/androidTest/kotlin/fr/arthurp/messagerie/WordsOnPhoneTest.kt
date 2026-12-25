package fr.arthurp.messagerie

import androidx.test.platform.app.InstrumentationRegistry
import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Les phrases qui dépendent des ressources du téléphone. */
class WordsOnPhoneTest {
    private val resources = InstrumentationRegistry.getInstrumentation().targetContext.resources

    private fun at(text: String) = LocalDateTime.parse(text).atZone(ZoneId.systemDefault()).toEpochSecond()

    @Test
    fun knowsAnEmoji() {
        for (emoji in listOf("👍", "🦊", "❤️", "👨‍👩‍👧", "1️⃣", "🇫🇷", "👩🏼")) assertTrue(emoji, isEmoji(emoji))
        for (text in listOf("", "a", "👍👍", "1")) assertFalse(text, isEmoji(text))
    }

    @Test
    fun saysMomentsAndSizes() {
        val now = at("2026-12-25T23:30")
        val moment = { text: String -> resources.momentOf(at(text), now) }
        assertEquals("aujourd'hui à\u00A023:59", moment("2026-12-25T23:59"))
        assertEquals("demain à\u00A08:05", moment("2026-12-26T08:05"))
        assertEquals("hier à\u00A00:00", moment("2026-12-24T00:00"))
        assertEquals("le lundi 28 décembre à\u00A08:00", moment("2026-12-28T08:00"))
        assertEquals("le vendredi 1 janvier 2027 à\u00A08:00", moment("2027-01-01T08:00"))
        val sizes = listOf(0L, 1L, 999L, 1_024L, 1_048_575L, 1_258_291L, 104_857_600L, 2_147_483_648L)
        assertEquals(
            listOf("0 octet", "1 octet", "999 octets", "1 Ko", "1 Mo", "1,2 Mo", "100 Mo", "2 Go"),
            sizes.map { resources.sizeOf(it).replace('\u00A0', ' ') },
        )
    }
}
