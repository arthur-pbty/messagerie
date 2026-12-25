package fr.arthurp.messagerie

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import java.io.File
import java.security.KeyStore
import java.security.SecureRandom
import java.security.UnrecoverableKeyException
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * La clé qui chiffre les données de l'app. Elle est elle-même chiffrée par une clé qui ne
 * sort jamais de la puce du téléphone : copier les fichiers de l'app ne sert à rien.
 */
class Vault(private val dir: File, private val alias: String = "messagerie") {
    private val file = File(dir, "key")

    /**
     * Rend la clé. Si le téléphone a perdu la sienne, les données sont illisibles pour
     * toujours : l'app repart à neuf. Une panne passagère, elle, n'efface rien.
     */
    fun key(): ByteArray {
        val kept = if (file.exists()) unwrap(file.readBytes()) else null
        return kept ?: renew()
    }

    private fun unwrap(wrapped: ByteArray): ByteArray? {
        val store = KeyStore.getInstance(STORE).apply { load(null) }
        return try {
            val key = store.getKey(alias, null) as SecretKey? ?: return null
            if (wrapped.size <= NONCE) return null
            val cipher = Cipher.getInstance(CIPHER)
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, wrapped, 0, NONCE))
            cipher.doFinal(wrapped, NONCE, wrapped.size - NONCE)
        } catch (_: KeyPermanentlyInvalidatedException) {
            null
        } catch (_: UnrecoverableKeyException) {
            null
        } catch (_: AEADBadTagException) {
            null
        }
    }

    private fun renew(): ByteArray {
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE)
        val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        generator.init(
            KeyGenParameterSpec.Builder(alias, purposes)
                .setKeySize(256)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build(),
        )
        val cipher = Cipher.getInstance(CIPHER)
        cipher.init(Cipher.ENCRYPT_MODE, generator.generateKey())
        val key = ByteArray(32).also(SecureRandom()::nextBytes)
        // En deux temps : une coupure ne laisse jamais une moitié de clé.
        val draft = File(dir, "key.new")
        draft.outputStream().use {
            it.write(cipher.iv + cipher.doFinal(key))
            it.fd.sync()
        }
        check(draft.renameTo(file)) { "la clé n'a pas pu être enregistrée" }
        return key
    }

    private companion object {
        const val STORE = "AndroidKeyStore"
        const val CIPHER = "AES/GCM/NoPadding"
        const val NONCE = 12
        const val TAG_BITS = 128
    }
}
