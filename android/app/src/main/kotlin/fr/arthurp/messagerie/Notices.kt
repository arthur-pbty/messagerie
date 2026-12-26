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
import androidx.core.content.edit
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

    /** Le dernier message reçu de chaque discussion, vu ou annoncé : gardé pour l'app d'après. */
    private val kept = context.getSharedPreferences("notices", Context.MODE_PRIVATE)

    /** Où en est une discussion. Les `seq` valent -1 avant son premier message. */
    private class Known(var last: Long) {
        /** Ce qui suit n'a pas encore été vu : c'est ce qu'on annonce. */
        var seen = last
        var lines = emptyList<Message>()

        /** Celles que montre la notification. */
        var said = emptyList<Message>()
    }

    /** `null` avant la première nouvelle, qui dit ce que l'app avait déjà. */
    private var known: MutableMap<String, Known>? = null

    /** Combien d'annonces ont fait du bruit. */
    var rung = 0
        private set

    /** Les discussions annoncées, même par l'app d'avant : Android l'a fermée entre-temps. */
    private val shown = manager.activeNotifications.filter { it.id == MESSAGES }.mapNotNull { it.tag }.toMutableSet()

    /** `telling` : l'app n'est pas à l'écran, et la personne veut être prévenue. */
    fun heard(news: News, telling: Boolean) {
        val before = known
        val now = before ?: mutableMapOf<String, Known>().also { known = it }
        val present = news.conversations.map { it.id }.toSet()
        now.keys.retainAll(present)
        (shown - present).forEach(::quiet)
        val gone = if (news.known) kept.all.keys - present else emptySet()
        val further = mutableMapOf<String, Long>()
        for (one in news.conversations) {
            val last = one.last
            // Le moteur dit parfois qu'il y a un message avant de dire lequel.
            val arrived = news.messages.filter { it.conversation == one.id }.map { it.message }
            val missed = news.missed.filter { it.conversation == one.id }.map { it.message }
            val told = (listOfNotNull(last) + arrived + missed).filter { !it.fromMe && it.seq != null }
            val top = told.maxOfOrNull { it.seq!! } ?: -1
            val place = now.getOrPut(one.id) { Known(kept.getLong(one.id, if (before == null) top else -1)) }
            // Arrivé après que le serveur a compté : la nouvelle suivante dira s'il est lu.
            val uncounted = one.unread == 0u && arrived.any { !it.fromMe && (it.seq ?: -1) > place.last }
            if (!uncounted && top > place.last || !kept.contains(one.id)) {
                further[one.id] = if (uncounted) place.last else maxOf(top, place.last)
            }
            // Lu, ici ou sur un autre appareil. Le serveur ne compte ni les nôtres ni les effacés.
            if (one.unread == 0u && !uncounted) {
                place.last = maxOf(place.last, top)
                quiet(one.id)
                continue
            }
            val changes = news.changes.filter { it.conversation == one.id }
            val erased = changes.filter { it.what is What.Deleted }.map { it.message }
            val edited = changes.mapNotNull { change -> (change.what as? What.Edited)?.let { change.message to it.text } }.toMap()
            // Ce qui arrive d'abord : c'est la version la plus récente.
            val lines = (told + place.lines)
                .filter { (it.seq ?: -1) > place.seen && it.id !in erased && it.content !is Content.Deleted }
                .distinctBy { it.id }.map { line -> edited[line.id]?.let { line.copy(text = it) } ?: line }
                .sortedBy { it.seq }.takeLast(MOST_LINES)
            place.lines = lines
            if (uncounted) continue
            val new = lines.any { it.seq!! > place.last }
            place.last = maxOf(place.last, top)
            val said = lines.takeLast(minOf(one.unread, MOST_LINES.toUInt()).toInt())
            val changed = said != place.said
            place.said = said
            if (said.isEmpty()) {
                // Annoncé par l'app d'avant, dont on n'a plus les lignes : l'une n'est plus vraie.
                if (one.id in shown && (changed || erased.isNotEmpty() || edited.isNotEmpty())) blur(one.id)
            } else if (telling && new || changed && one.id in shown) tell(one, said, again = !new)
        }
        if (gone.isNotEmpty() || further.isNotEmpty()) kept.edit {
            gone.forEach(::remove)
            further.forEach(::putLong)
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

    /** Le serveur a répondu : ce qu'il y avait de nouveau est annoncé, ou ne l'est plus à faire. */
    fun clear() = manager.cancel(VAGUE)

    /** Le compte est parti. */
    fun forget() {
        seen()
        kept.edit { clear() }
        known = null
    }

    /** Il reste des messages non lus, sans dire lesquels. */
    private fun blur(id: String) =
        manager.notify(id, MESSAGES, plain().setContentIntent(open(id)).setOnlyAlertOnce(true).build())

    private fun quiet(id: String) {
        known?.get(id)?.let {
            it.seen = it.last
            it.lines = emptyList()
            it.said = emptyList()
        }
        if (shown.remove(id)) manager.cancel(id, MESSAGES)
    }

    private fun tell(one: Conversation, lines: List<Message>, again: Boolean) {
        if (!again) rung++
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
            .setContentIntent(open(one.id)).setAutoCancel(true).setOnlyAlertOnce(again).setWhen(millis(lines.last())).setShowWhen(true)
            // Écran verrouillé, pour qui cache ses notifications.
            .setVisibility(Notification.VISIBILITY_PRIVATE).setPublicVersion(plain().build())
        // Un message éphémère reste là aussi : son temps ne commence qu'à la lecture.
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
