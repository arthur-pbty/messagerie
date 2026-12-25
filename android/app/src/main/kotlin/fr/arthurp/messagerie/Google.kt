package fr.arthurp.messagerie

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.content.pm.PackageManager
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.os.RemoteException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.withTimeoutOrNull

private const val SERVICES = "com.google.android.gms"

/** Le téléphone n'a pas toujours de réseau, et Google répond parfois lentement. */
private const val PATIENCE = 15_000L

/**
 * Les services de Google du téléphone, qui le réveillent pour nous. L'app s'y abonne comme
 * le ferait un navigateur, avec la clé de notre serveur : ni compte, ni bibliothèque de
 * Google. Ils n'apprennent que l'heure des réveils.
 */
class Google(private val context: Context) {
    val here: Boolean
        get() = try {
            context.packageManager.getApplicationInfo(SERVICES, 0).enabled
        } catch (_: PackageManager.NameNotFoundException) {
            false
        }

    /**
     * L'adresse où notre serveur peut réveiller cette app. `null` si Google refuse.
     * `name` ne sert qu'avec une seule clé : avec une autre, Google rend une adresse morte.
     */
    suspend fun subscribe(name: String, key: String): String? {
        val answer = ask(name, key, leaving = false)?.getString("registration_id") ?: return null
        // « numéro:sujet:jeton ». Le jeton contient lui-même « : ».
        val token = answer.split(':', limit = 3).getOrNull(2) ?: return null
        return "https://fcm.googleapis.com/fcm/send/$token"
    }

    suspend fun unsubscribe(name: String, key: String) {
        ask(name, key, leaving = true)
    }

    private suspend fun ask(name: String, key: String, leaving: Boolean): Bundle? {
        val asked = Bundle().apply {
            putString("scope", "GCM")
            for (word in listOf("sender", "subscription", "X-subscription")) putString(word, key)
            for (word in listOf("subtype", "X-subtype")) putString(word, "wp:$name")
            putString("kid", if (leaving) "2:$name" else "0:$name")
            if (leaving) putString("delete", "1")
        }
        val answer = CompletableDeferred<Bundle?>()
        val hearing = object : Handler(Looper.getMainLooper()) {
            override fun handleMessage(message: Message) {
                val _ = answer.complete(message.data.getBundle("data"))
            }
        }
        val link = object : ServiceConnection {
            override fun onServiceConnected(name: ComponentName, binder: IBinder) {
                val message = Message.obtain(null, REGISTER, 1, 0).apply {
                    replyTo = Messenger(hearing)
                    data = Bundle().apply {
                        putBoolean("oneWay", false)
                        putString("pkg", context.packageName)
                        putBundle("data", asked)
                    }
                }
                try {
                    Messenger(binder).send(message)
                } catch (_: RemoteException) {
                    val _ = answer.complete(null)
                }
            }

            override fun onServiceDisconnected(name: ComponentName) {
                val _ = answer.complete(null)
            }

            override fun onNullBinding(name: ComponentName) {
                val _ = answer.complete(null)
            }
        }
        val service = Intent("com.google.android.c2dm.intent.REGISTER").setPackage(SERVICES)
        val bound = try {
            context.bindService(service, link, Context.BIND_AUTO_CREATE)
        } catch (_: SecurityException) {
            false
        }
        return try {
            if (bound) withTimeoutOrNull(PATIENCE) { answer.await() } else null
        } finally {
            context.unbindService(link)
        }
    }

    companion object {
        const val WOKEN = "com.google.android.c2dm.intent.RECEIVE"
        private const val REGISTER = 1
    }
}
