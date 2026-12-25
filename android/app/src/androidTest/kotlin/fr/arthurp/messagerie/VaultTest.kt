package fr.arthurp.messagerie

import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.security.KeyStore
import java.security.UnrecoverableKeyException
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Test

class VaultTest {
    private val dir = File(InstrumentationRegistry.getInstrumentation().targetContext.cacheDir, "coffre")
        .apply { deleteRecursively(); mkdirs() }
    private val vault = Vault(dir, "coffre")

    @Test
    fun theKeyStaysTheSame() {
        val key = vault.key()
        assertEquals(32, key.size)
        assertArrayEquals(key, Vault(dir, "coffre").key())
        // Elle n'est jamais écrite telle quelle.
        val written = File(dir, "key").readBytes().toList()
        assertFalse(written.windowed(8).any { it == key.toList().take(8) })
    }

    @Test
    fun aBusyChipErasesNothing() {
        val key = vault.key()
        val busy = Vault(dir, "coffre") { throw UnrecoverableKeyException() }
        assertThrows(UnrecoverableKeyException::class.java) { busy.key() }
        assertArrayEquals(key, vault.key())
    }

    @Test
    fun aLostKeyIsReplaced() {
        val key = vault.key()
        KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.deleteEntry("coffre")
        val other = vault.key()
        assertFalse(key.contentEquals(other))
        assertArrayEquals(other, vault.key())
        File(dir, "key").writeBytes(ByteArray(5))
        assertEquals(32, vault.key().size)
    }
}
