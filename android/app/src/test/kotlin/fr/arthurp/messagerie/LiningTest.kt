package fr.arthurp.messagerie

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

class LiningTest {
    @Test
    fun eachIdHasItsOwn() {
        val tiles = Lining.tiles("23ZZ-2222")
        assertEquals(Lining.ROWS * Lining.COLUMNS, tiles.size)
        assertEquals(List(5) { false }, tiles.take(5))
        assertEquals(listOf(true, false, false, false, false), tiles.subList(5, 10))
        // Z vaut 29, soit 11101.
        assertEquals(listOf(true, false, true, true, true), tiles.subList(10, 15))
        assertNotEquals(tiles, Lining.tiles("32ZZ-2222"))
    }
}
