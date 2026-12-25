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

    /** Où en est une discussion. Les `seq` valent -1 avant son premier message. */
    private class Known(var last: Long) {
        /** Ce qui suit n'a pas encore été vu : c'est ce qu'on annonce. */
        var seen = last
        var lines = emptyList<Message>()
    }

    /** `null` avant la première nouvelle, qui dit ce que l'app avait déjà. */
    private var known: MutableMap<String, Known>? = null

    /** Les discussions annoncées, même par l'app d'avant : Android l'a fermée entre-temps. */
    private val shown = manager.activeNotifications.filter { it.id == MESSAGES }.mapNotNull { it.tag }.toMutableSet()

    /** `telling` : l'app n'est pas à l'écran, et la personne veut être prévenue. */
    fun heard(news: News, telling: Boolean) {
        val before = known
        val now = before ?: mutableMapOf<String, Known>().also { known = it }
        val present = news.conversations.map { it.id }.toSet()
        now.keys.retainAll(present)
        (shown - present).forEach(::quiet)
        for (one in news.conversations) {
            val last = one.last
            val seq = last?.seq ?: -1
            val place = now.getOrPut(one.id) { Known(if (before == null) seq else -1) }
            val new = seq > place.last
            place.last = maxOf(place.last, seq)
            // Lu ici ou sur un autre appareil, ou effacé par son auteur.
            if (one.unread == 0u || last == null || last.fromMe || last.content is Content.Deleted) {
                quiet(one.id)
                continue
            }
            // Le moteur dit parfois qu'il y a un message avant de dire lequel.
            val erased = news.changes.filter { it.what is What.Deleted }.map { it.message }
            val told = news.messages.filter { it.conversation == one.id }.map { it.message } + last
            val lines = (place.lines + told).filter { !it.fromMe && (it.seq ?: -1) > place.seen && it.id !in erased }
                .distinctBy { it.id }.sortedBy { it.seq }.takeLast(MOST_LINES)
            val changed = lines != place.lines
            place.lines = lines
            if (telling && new || changed && one.id in shown) tell(one, last, lines, again = !new)
        }
    }

    /** L'app est sous les yeux, ou le compte est parti : il n'y a plus rien à annoncer. */
    fun seen() {
        manager.cancel(VAGUE)
        (shown + known.orEmpty().keys).forEach(::quiet)
    }

    /** Réveillée, mais le serveur n'a pas répondu : on sait seulement qu'il y a du nouveau. */
    fun vague() {
        manager.notify(VAGUE, plain().setContentIntent(open(null)).build())
    }

    private fun quiet(id: String) {
        known?.get(id)?.let {
            it.seen = it.last
            it.lines = emptyList()
        }
        if (shown.remove(id)) manager.cancel(id, MESSAGES)
    }

    private fun tell(one: Conversation, last: Message, lines: List<Message>, again: Boolean) {
        manager.cancel(VAGUE)
        val you = context.getString(R.string.you)
        val style = if (Build.VERSION.SDK_INT >= 28) {
            val friend = person(one.shownName)
            Notification.MessagingStyle(person(you)).apply {
                lines.forEach { val _ = addMessage(context.resources.summary(it), millis(it), friend) }
            }
        } else {
            @Suppress("DEPRECATION")
            Notification.MessagingStyle(you).apply {
                lines.forEach { val _ = addMessage(context.resources.summary(it), millis(it), one.shownName) }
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
