package fr.arthurp.messagerie

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import fr.arthurp.messagerie.engine.Content
import fr.arthurp.messagerie.engine.Failure
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.News
import fr.arthurp.messagerie.engine.Page
import fr.arthurp.messagerie.engine.Reaction
import fr.arthurp.messagerie.engine.State
import fr.arthurp.messagerie.engine.ToldChange
import fr.arthurp.messagerie.engine.What
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** `key` reste la même quand le message part : il garde sa place à l'écran. */
data class Shown(val message: Message, val key: String = message.id, val unsaved: Boolean = false)

/** Les messages d'une discussion ouverte. Sur le fil principal. */
class Discussion(
    private val id: String,
    private val scope: CoroutineScope,
    /** Ce que l'appareil a gardé, à montrer en attendant `ask`. */
    private val kept: suspend () -> Page = { Page(emptyList(), false) },
    private val ask: suspend (before: Long?) -> Page,
) {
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

    /** Une lecture à la fois : la seconde part de ce que la première a trouvé. */
    private val reading = Mutex()

    /** Ce qui est arrivé pendant cette lecture. */
    private val meanwhile = mutableListOf<News>()

    /** Ce qui a échoué, à refaire. */
    private var last: () -> Unit = ::load

    fun retry() = last()

    /** Relit tout ce qui était à l'écran. */
    fun load() = read(::load) {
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
        Page(read, page.more)
    }

    fun older() {
        val first = messages.firstOrNull()?.message?.seq ?: return
        if (!loading && more) read(::older) { ask(first) }
    }

    private fun read(again: () -> Unit, work: suspend () -> Page) {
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
    }

    fun heard(news: News) {
        if (loading) meanwhile += news
        learn(news)
        show()
        if (id in news.reload) load()
    }

    private fun learn(news: News) {
        news.messages.forEach { if (it.conversation == id) known[it.message.id] = it.message }
        news.changes.forEach { change ->
            if (change.conversation != id) return@forEach
            known.computeIfPresent(change.message) { _, message -> message.changed(change) }
        }
    }

    /** Montre le message tout de suite, même si le moteur est occupé. */
    suspend fun send(text: String, send: suspend () -> Message) {
        val key = "written-${written++}"
        val draft = Message(
            id = key, seq = null, fromMe = true, at = null, text = text.trim(), content = Content.Text,
            lasts = null, edited = false, replyTo = null, reactions = emptyList(), state = State.PENDING,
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

    private fun show() {
        val settled = known.values.sortedBy { it.seq ?: Long.MAX_VALUE }
        messages = settled.map { Shown(it, keys[it.id] ?: it.id) } + sending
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
