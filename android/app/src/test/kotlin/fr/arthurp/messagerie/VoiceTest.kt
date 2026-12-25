package fr.arthurp.messagerie

import org.junit.Assert.assertEquals
import org.junit.Test

class VoiceTest {
    @Test
    fun aVoiceFitsInFewBars() {
        assertEquals(List(BARS) { 0 }, summarized(emptyList()))
        assertEquals(List(BARS) { 7 }, summarized(listOf(7)))
        val long = List(BARS * 10) { if (it % 10 == 3) it / 10 else 0 }
        assertEquals(List(BARS) { it }, summarized(long))
        assertEquals(BARS, summarized(List(100) { 1 }).size)
    }

    @Test
    fun aLevelStaysWithinBounds() {
        assertEquals(0, levelOf(0))
        assertEquals(219, levelOf(32_767))
    }
}
