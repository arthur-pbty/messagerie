package fr.arthurp.messagerie

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Person
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import fr.arthurp.messagerie.engine.What
import androidx.annotation.RequiresApi
import fr.arthurp.messagerie.engine.Content
import fr.arthurp.messagerie.engine.Conversation
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.News

private const val CHANNEL = "messages"
private const val MESSAGES = 2
private const val VAGUE = 3

/** Plus haut dans la discussion, on ne lit plus une notification. */
private const val MOST_LINES = 6

/** Les nouveaux messages, à côté de l'heure, quand l'app n'est pas à l'écran. */
class Notices(private val context: Context) {
    private val manager = context.getSystemService(NotificationManager::class.java)

    /** Jusqu'où chaque discussion est connue : le `seq` de son dernier message, ou -1 si elle est vide. */
    private val known = mutableMapOf<String, Long>()
    private val lines = mutableMapOf<String, List<Message>>()

    /** Les discussions annoncées, même par l'app d'avant : Android l'a fermée entre-temps. */
    private val shown = manager.activeNotifications.filter { it.id == MESSAGES }.mapNotNull { it.tag }.toMutableSet()

    /** `telling` : l'app n'est pas à l'écran, et la personne veut être prévenue. */
    fun heard(news: News, telling: Boolean) {
        val arrived = news.messages.filter { !it.message.fromMe && (it.message.seq ?: -1) > (known[it.conversation] ?: -1) }
        for ((id, message) in arrived) lines[id] = (lines[id].orEmpty() + message).takeLast(MOST_LINES)
        val erased = news.changes.filter { it.what is What.Deleted }
        for (change in erased) lines.computeIfPresent(change.conversation) { _, all -> all.filter { it.id != change.message } }
        val present = news.conversations.map { it.id }.toSet()
        known.keys.retainAll(present)
        (shown + lines.keys - present).forEach(::quiet)
        for (one in news.conversations) {
            val last = one.last
            val before = known[one.id]
            val seq = last?.seq
            known[one.id] = maxOf(seq ?: -1, before ?: -1)
            // Au premier regard, on ne sait pas ce qui est nouveau, sauf ce qui arrive à l'instant.
            val new = arrived.any { it.conversation == one.id } || (before != null && seq != null && seq > before)
            when {
                // Lu ici ou sur un autre appareil, ou effacé par son auteur.
                one.unread == 0u || last == null || last.fromMe || last.content is Content.Deleted -> quiet(one.id)
                new && telling -> tell(one, last, again = false)
                one.id in shown && erased.any { it.conversation == one.id } -> tell(one, last, again = true)
            }
        }
    }

    /** L'app est sous les yeux, ou le compte est parti : il n'y a plus rien à annoncer. */
    fun seen() {
        manager.cancel(VAGUE)
        (shown + lines.keys).forEach(::quiet)
    }

    /** Réveillée, mais le serveur n'a pas répondu : on sait seulement qu'il y a du nouveau. */
    fun vague() {
        manager.notify(VAGUE, plain().setContentIntent(open(null)).build())
    }

    private fun quiet(id: String) {
        val _ = lines.remove(id)
        if (shown.remove(id)) manager.cancel(id, MESSAGES)
    }

    private fun tell(one: Conversation, last: Message, again: Boolean) {
        manager.cancel(VAGUE)
        var said = lines[one.id].orEmpty()
        // Le premier d'une discussion n'est pas annoncé à part.
        if (said.none { it.id == last.id }) said = (said + last).takeLast(MOST_LINES)
        lines[one.id] = said
        val you = context.getString(R.string.you)
        val style = if (Build.VERSION.SDK_INT >= 28) {
            val friend = person(one.shownName)
            Notification.MessagingStyle(person(you)).apply {
                said.forEach { val _ = addMessage(context.resources.summary(it), millis(it), friend) }
            }
        } else {
            @Suppress("DEPRECATION")
            Notification.MessagingStyle(you).apply {
                said.forEach { val _ = addMessage(context.resources.summary(it), millis(it), one.shownName) }
            }
        }
        val notice = Notification.Builder(context, CHANNEL).setSmallIcon(R.drawable.message)
            .setColor(context.getColor(R.color.lining)).setStyle(style).setCategory(Notification.CATEGORY_MESSAGE)
            .setContentIntent(open(one.id)).setAutoCancel(true).setOnlyAlertOnce(again).setWhen(millis(last)).setShowWhen(true)
            // Écran verrouillé, pour qui cache ses notifications.
            .setVisibility(Notification.VISIBILITY_PRIVATE).setPublicVersion(plain().build())
        // Un message éphémère ne reste pas là quand il a disparu de la discussion.
        last.lasts?.let { val _ = notice.setTimeoutAfter(it.toLong() * 1_000) }
        manager.notify(one.id, MESSAGES, notice.build())
        val _ = shown.add(one.id)
    }

    private fun millis(message: Message) = message.at?.let { it * 1_000 } ?: System.currentTimeMillis()

    private fun plain(): Notification.Builder {
        val channel =
            NotificationChannel(CHANNEL, context.getString(R.string.messages_channel), NotificationManager.IMPORTANCE_HIGH)
        manager.createNotificationChannel(channel)
        return Notification.Builder(context, CHANNEL).setSmallIcon(R.drawable.message)
            .setColor(context.getColor(R.color.lining)).setCategory(Notification.CATEGORY_MESSAGE)
            .setContentTitle(context.getString(R.string.new_message)).setAutoCancel(true)
    }

    private fun open(id: String?): PendingIntent {
        val intent = Intent(context, MainActivity::class.java).setAction(MainActivity.OPEN)
        // Dans l'adresse : sinon Android confond ces ordres et n'en garde qu'un.
        if (id != null) intent.data = Uri.fromParts("discussion", id, null)
        return PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE)
    }
}

/** Quelqu'un, dans une notification. */
@RequiresApi(28)
fun person(name: String): Person = Person.Builder().setName(name).setImportant(true).build()
