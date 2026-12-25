package fr.arthurp.messagerie

import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class WordsTest {
    private val near = NearDays("Aujourd'hui", "Hier")

    private fun at(text: String) =
        LocalDateTime.parse(text).atZone(ZoneId.systemDefault()).toEpochSecond()

    @Test
    fun daysCountMidnights() {
        val now = at("2026-12-25T00:30")
        assertEquals("Aujourd'hui", dayOf(at("2026-12-25T00:10"), now, near))
        assertEquals("Hier", dayOf(at("2026-12-24T23:50"), now, near))
        assertEquals("Mardi", dayOf(at("2026-12-22T12:00"), now, near))
        assertEquals("Mardi 1 décembre", dayOf(at("2026-12-01T12:00"), now, near))
        assertEquals("31 décembre 2025", dayOf(at("2025-12-31T12:00"), now, near))
        // L'horloge de l'autre téléphone avance un peu.
        assertEquals("Aujourd'hui", dayOf(at("2026-12-26T00:01"), now, near))
    }

    @Test
    fun theListIsShorter() {
        val now = at("2026-12-25T12:00")
        assertEquals("09:05", shortDate(at("2026-12-25T09:05"), now, "hier"))
        assertEquals("hier", shortDate(at("2026-12-24T09:05"), now, "hier"))
        assertEquals("mardi", shortDate(at("2026-12-22T09:05"), now, "hier"))
        assertEquals("1 nov.", shortDate(at("2026-11-01T09:05"), now, "hier"))
        assertEquals("31/12/2025", shortDate(at("2025-12-31T09:05"), now, "hier"))
    }

    @Test
    fun lengths() {
        assertEquals("45\u00A0s", lengthOf(45))
        assertEquals("12\u00A0min", lengthOf(12 * 60 + 30))
        assertEquals("1\u00A0h\u00A005", lengthOf(3_600 + 5 * 60))
    }

    @Test
    fun linksWithoutTheirPunctuation() {
        val found = { text: String -> links(text).map { text.substring(it) } }
        assertEquals(listOf("https://a.fr/b"), found("Regarde (https://a.fr/b)."))
        assertEquals(listOf("https://a.fr/b_(c)"), found("https://a.fr/b_(c) !"))
        assertEquals(listOf("http://a.fr", "https://b.fr?x=1"), found("http://a.fr, https://b.fr?x=1…"))
        assertEquals(emptyList<String>(), found("xhttps://a.fr https:// javascript:alert(1)"))
        assertEquals(listOf("https://a.fr/"), found("https://a.fr/\u202Egnp.exe"))
    }

    @Test
    fun invitations() {
        assertEquals("abc", invitationSecret("https://messagerie.arthurp.fr/#ami/abc"))
        assertNull(invitationSecret("https://messagerie.arthurp.fr/"))
        assertNull(invitationSecret("https://messagerie.arthurp.fr/#ami/"))
        assertNull(invitationSecret(null))
    }
}
