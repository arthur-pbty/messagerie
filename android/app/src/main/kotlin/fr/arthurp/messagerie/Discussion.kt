package fr.arthurp.messagerie

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import fr.arthurp.messagerie.engine.Content
import fr.arthurp.messagerie.engine.Failure
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.News
import fr.arthurp.messagerie.engine.Outgoing
import fr.arthurp.messagerie.engine.Page
import fr.arthurp.messagerie.engine.Posted
import fr.arthurp.messagerie.engine.Reaction
import fr.arthurp.messagerie.engine.State
import fr.arthurp.messagerie.engine.Told
import fr.arthurp.messagerie.engine.ToldChange
import fr.arthurp.messagerie.engine.What
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** `key` reste la même quand le message part : il garde sa place à l'écran. */
data class Shown(
    val message: Message,
    val key: String = message.id,
    /** Pas encore enregistré par le moteur. */
    val unsaved: Boolean = false,
    /** Il attend l'envoi d'un fichier. */
    val outgoing: Outgoing? = null,
)

/** Montre ce qui attend l'envoi d'un fichier comme un message de plus. */
fun Outgoing.shown() = Shown(
    Message(
        id = id, seq = null, fromMe = true, at = null, text = text,
        content = file?.let { Content.File(it) } ?: Content.Text, lasts = null, edited = false,
        replyTo = replyTo, reactions = emptyList(), state = State.PENDING,
    ),
    outgoing = this,
)

/** Les messages d'une discussion ouverte. Sur le fil principal. */
class Discussion(
    private val id: String,
    private val scope: CoroutineScope,
    /** Ce que l'appareil a gardé, à montrer en attendant `ask`. */
    private val kept: suspend () -> Page = { Page(emptyList(), false) },
    /** Ceux de ces messages qui existent encore. */
    private val find: suspend (List<String>) -> List<Message> = { emptyList() },
    private val ask: suspend (before: Long?) -> Page,
) : Session.Ear {
    /** Dans l'ordre, ceux qui attendent en dernier. */
    var messages by mutableStateOf<List<Shown>>(emptyList())
        private set

    /** Il en reste de plus anciens. */
    var more by mutableStateOf(false)
        private set

    /** Le code de l'erreur, si la discussion n'a pas pu être lue. */
    var failure by mutableStateOf<String?>(null)
        private set
    var loading by mutableStateOf(true)
        private set

    /** Ce que le moteur en sait. */
    private val known = mutableMapOf<String, Message>()
    private val keys = mutableMapOf<String, String>()

    /** Écrits à l'instant, pas encore enregistrés par le moteur. */
    private var sending = emptyList<Shown>()
    private var written = 0

    /** Décidés à l'instant, pas encore enregistrés par le moteur. */
    private var acting = emptyList<ToldChange>()

    /** Cités, mais pas à l'écran. `null` : introuvable. */
    private var quotes by mutableStateOf<Map<String, Message?>>(emptyMap())

    /** Déjà demandés. */
    private val wanted = mutableSetOf<String>()

    /** Celui auquel la personne est en train de répondre. */
    private var answered: String? = null

    /** Une lecture à la fois : la seconde part de ce que la première a trouvé. */
    private val reading = Mutex()

    /** Ce qui est arrivé pendant cette lecture. */
    private val meanwhile = mutableListOf<News>()

    /** Ce qui a échoué, à refaire. */
    private var last: () -> Unit = ::load

    fun retry() = last()

    /** Relit tout ce qui était à l'écran. */
    fun load() {
        read(::load, ::reread)
    }

    private suspend fun reread(): Page {
        val count = messages.size
        if (count == 0) {
            kept().messages.forEach { known[it.id] = it }
            meanwhile.forEach(::learn)
            show()
        }
        val oldest = messages.firstOrNull()?.message?.seq ?: Long.MAX_VALUE
        var page = ask(null)
        var read = page.messages
        while (page.more && read.size < count + PAGE && (read.firstOrNull()?.seq ?: 0) > oldest) {
            page = ask(read.first().seq)
            read = page.messages + read
        }
        known.clear()
        quotes = emptyMap()
        return Page(read, page.more)
    }

    fun older() {
        if (!loading) before()
    }

    private fun before(): Job? {
        val first = messages.firstOrNull()?.message?.seq
        return if (more && first != null) read(::older) { ask(first) } else null
    }

    /** Lit les pages d'avant jusqu'à ce message. `false` s'il n'y est pas. */
    suspend fun reach(message: String): Boolean {
        reading.withLock {}
        while (message !in known) {
            val first = messages.firstOrNull()?.message?.seq
            before()?.join() ?: return false
            if (messages.firstOrNull()?.message?.seq == first) return false
        }
        return true
    }

    private fun read(again: () -> Unit, work: suspend () -> Page): Job =
        scope.launch {
            reading.withLock {
                loading = true
                last = again
                failure = null
                meanwhile.clear()
                try {
                    val page = work()
                    page.messages.forEach { known[it.id] = it }
                    meanwhile.forEach(::learn)
                    more = page.more
                    show()
                } catch (refused: Failure.Refused) {
                    failure = refused.code
                } finally {
                    loading = false
                }
            }
        }

    override fun heard(news: News) {
        if (loading) meanwhile += news
        learn(news)
        show()
        if (id in news.reload) load()
    }

    /** Un fichier est parti : son message prend la place de l'envoi. */
    override fun posted(posted: Posted) {
        // Programmé, il n'est pas encore dans la discussion.
        if (posted.conversation != id || posted.message.at != null) return
        keys[posted.message.id] = posted.outgoing
        heard(News(null, true, emptyList(), listOf(Told(id, posted.message)), emptyList(), emptyList(), emptyList(), emptyList(), true))
    }

    private fun learn(news: News) {
        news.messages.forEach { if (it.conversation == id) known[it.message.id] = it.message }
        news.changes.forEach { change ->
            if (change.conversation != id) return@forEach
            apply(change)
        }
    }

    private fun apply(change: ToldChange) {
        known.computeIfPresent(change.message) { _, message -> message.changed(change) }
        quotes[change.message]?.let { quotes += it.id to it.changed(change) }
    }

    /** Montre ce changement tout de suite, et le défait s'il n'a pas pu être enregistré. */
    suspend fun change(message: String, what: What, save: suspend () -> Unit) {
        val change = ToldChange(id, message, true, what)
        acting += change
        show()
        try {
            save()
            apply(change)
        } finally {
            acting = acting.filter { it !== change }
            show()
        }
    }

    /** Montre le message tout de suite, même si le moteur est occupé. */
    suspend fun send(text: String, replyTo: String? = null, send: suspend () -> Message) {
        val key = "written-${written++}"
        val draft = Message(
            id = key, seq = null, fromMe = true, at = null, text = text.trim(), content = Content.Text,
            lasts = null, edited = false, replyTo = replyTo, reactions = emptyList(), state = State.PENDING,
        )
        sending += Shown(draft, key, unsaved = true)
        show()
        try {
            val message = send()
            keys[message.id] = key
            // Le moteur a pu dire entre-temps qu'il était arrivé.
            known.putIfAbsent(message.id, message)
        } finally {
            sending = sending.filter { it.key != key }
            show()
        }
    }

    fun forget(message: String) {
        known -= message
        show()
    }

    /** Le message cité. `null` : pas trouvé, ou pas encore. */
    fun quoted(message: String): Message? =
        messages.find { it.message.id == message }?.message ?: quotes[message]

    /** Cité, mais introuvable. */
    fun isLost(message: String): Boolean = message in quotes && quotes[message] == null

    /** La personne répond à ce message, ou à aucun. */
    fun answers(message: String?) {
        answered = message
        findQuoted()
    }

    private fun findQuoted() {
        val cited = messages.mapNotNull { it.message.replyTo } + listOfNotNull(answered)
        val missing = cited.distinct().filter { it !in known && it !in quotes && it !in wanted }
        if (missing.isEmpty()) return
        wanted += missing
        scope.launch {
            try {
                val found = find(missing).associateBy { it.id }
                quotes += missing.associateWith { found[it] }
            } catch (_: Failure.Refused) {
                // Un nouvel essai viendra avec la prochaine nouveauté.
            } finally {
                wanted -= missing.toSet()
            }
        }
    }

    private fun show() {
        val settled = known.values.sortedBy { it.seq ?: Long.MAX_VALUE }
        messages = settled.map { Shown(acting.fold(it, Message::changed), keys[it.id] ?: it.id) } + sending
        findQuoted()
    }

    private companion object {
        /** Une relecture reprend tout ce qui était à l'écran, et jusqu'à autant de nouveaux. */
        const val PAGE = 50
    }
}

/**
 * Ce que `Change::apply` fait en Rust, pour les messages déjà à l'écran. On ne modifie et ne
 * supprime que ce qu'on a écrit.
 */
fun Message.changed(change: ToldChange): Message {
    if (id != change.message || content is Content.Deleted) return this
    val what = change.what
    if (what is What.Reaction) {
        val others = reactions.filter { it.fromMe != change.fromMe }
        val now = listOfNotNull(what.emoji?.let { Reaction(change.fromMe, it) })
        // L'ami d'abord.
        return copy(reactions = (others + now).sortedBy { it.fromMe })
    }
    if (fromMe != change.fromMe) return this
    return when (what) {
        is What.Edited -> copy(text = what.text, content = Content.Text, edited = true)
        else -> copy(
            text = "", content = Content.Deleted, lasts = null, edited = false, replyTo = null,
            reactions = emptyList(),
        )
    }
}
