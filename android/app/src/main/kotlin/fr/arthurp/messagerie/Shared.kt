package fr.arthurp.messagerie

import android.content.ContentResolver
import android.content.Intent
import android.net.Uri
import androidx.core.content.IntentCompat

/** Ce qu'une autre app donne à envoyer. */
class Shared(val text: String, val files: List<Uri>) {
    val isEmpty get() = text.isBlank() && files.isEmpty()

    companion object {
        /** N'importe quelle app peut écrire cette demande, et y mettre n'importe quoi. */
        fun by(intent: Intent, ourselves: String): Shared? {
            val several = intent.action == Intent.ACTION_SEND_MULTIPLE
            if (!several && intent.action != Intent.ACTION_SEND) return null
            return try {
                val lent = if (several) IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java)
                else listOf(IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java))
                Shared(
                    intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString().orEmpty(),
                    lent.orEmpty().filterNotNull().filter { it.isLent(ourselves) },
                )
            } catch (_: RuntimeException) {
                Shared("", emptyList())
            }
        }

        /** Prêté par une autre app. Un chemin, ou nos propres fichiers, feraient sortir ce qui doit rester ici. */
        private fun Uri.isLent(ourselves: String): Boolean {
            // Android enlève lui aussi ce qui précède « @ » : le numéro d'un profil du téléphone.
            val lender = authority?.substringAfterLast('@') ?: return false
            return scheme == ContentResolver.SCHEME_CONTENT && !lender.startsWith(ourselves)
        }
    }
}
