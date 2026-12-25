package fr.arthurp.messagerie

import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class RingtoneTest {
    @Test
    fun a_tune_starts_and_ends_quietly_so_that_it_can_repeat() {
        for (tune in Tune.entries) {
            val samples = tune.samples()
            assertEquals(0, samples.first().toInt())
            assertTrue(samples.takeLast(200).all { abs(it.toInt()) < 40 })
            assertTrue(samples.any { abs(it.toInt()) > 2_000 })
            // Écrêté, il grésillerait.
            assertTrue(samples.count { abs(it.toInt()) == Short.MAX_VALUE.toInt() } < 3)
        }
    }
}
