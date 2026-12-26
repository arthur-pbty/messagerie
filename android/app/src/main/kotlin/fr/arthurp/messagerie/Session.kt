package fr.arthurp.messagerie

import android.content.Context
import android.graphics.Bitmap
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import android.util.LruCache
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.error
import fr.arthurp.messagerie.engine.Account
import fr.arthurp.messagerie.engine.CallAct
import fr.arthurp.messagerie.engine.CallNow
import fr.arthurp.messagerie.engine.Content
import fr.arthurp.messagerie.engine.Contents
import fr.arthurp.messagerie.engine.Conversation
import fr.arthurp.messagerie.engine.Engine
import fr.arthurp.messagerie.engine.Failure
import fr.arthurp.messagerie.engine.Friendship
import fr.arthurp.messagerie.engine.Invited
import fr.arthurp.messagerie.engine.Listener
import fr.arthurp.messagerie.engine.News
import fr.arthurp.messagerie.engine.Opened
import fr.arthurp.messagerie.engine.Outgoing
import fr.arthurp.messagerie.engine.Posted
import fr.arthurp.messagerie.engine.newDeviceName
import java.io.File
import java.security.GeneralSecurityException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/** Un lien d'ami reçu. */
sealed interface Invitation {
    data object Opening : Invitation

    data class Open(val from: Invited, val error: String? = null) : Invitation

    data class Failed(val secret: String, val error: String) : Invitation
}

/** Une phrase à montrer en haut de l'écran, une fois. */
data class Notice(val text: Int, val argument: String? = null)

/** L'app ouverte : ce que les écrans montrent, et ce qu'ils demandent. Sur le fil principal. */
class Session(
    private val context: Context,
    private val dir: File,
    private val server: String,
    private val vault: Vault = Vault(dir),
) {
    enum class Stage { Opening, Ready, Unavailable }

    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    var stage by mutableStateOf(Stage.Opening)
        private set
    var account by mutableStateOf<Account?>(null)
        private set
    var conversations by mutableStateOf<List<Conversation>>(emptyList())
        private set
    /** `false` : la liste des amis n'est pas encore connue. */
    var known by mutableStateOf(false)
        private set
    var online by mutableStateOf(true)
        private set

    /** Ce que l'appareil garde est illisible, plusieurs fois de suite. */
    var stuck by mutableStateOf(false)
        private set

    /** La dernière version de l'app que le site propose. 0 : pas encore su. */
    var newest by mutableIntStateOf(0)
        internal set
    private var askedNewest = 0L

    /** Les discussions où l'ami est en train d'écrire. */
    val typing = mutableStateMapOf<String, Job>()

    var invitation by mutableStateOf<Invitation?>(null)
        private set
    var accepting by mutableStateOf(false)
        private set
    var notice by mutableStateOf<Notice?>(null)

    /** Un formulaire attend sa réponse. */
    var busy by mutableStateOf(false)
        private set

    /** Les écrans ouverts, le dernier au-dessus. Le premier dépend du compte. */
    val screens = mutableStateListOf<Screen>(Screen.Welcome)

    /** Les photos et vidéos prises ici et pas encore parties, par discussion. */
    val originals = File(dir, "shots")

    /** Les messages commencés, par discussion. */
    val drafts = mutableMapOf<String, Writing>()

    /** Ce qui attend l'envoi d'un fichier, dans l'ordre. */
    var leaving by mutableStateOf<List<Outgoing>>(emptyList())
        private set

    /** Les fichiers qui partent ou arrivent, de 0 à 1. */
    val progress = mutableStateMapOf<String, Float>()

    /** Les images déjà dessinées, pour les revoir sans attendre. */
    val pictures = object : LruCache<String, Bitmap>((Runtime.getRuntime().maxMemory() / 8).toInt()) {
        override fun sizeOf(key: String, value: Bitmap) = value.allocationByteCount
    }

    /** Un seul son à la fois dans toute l'app. */
    var sound by mutableStateOf<Sound?>(null)
        private set

    @Volatile
    private var engine: Engine? = null

    val calls = Calls(context, this) { engine }
    val alerts = Alerts(context, this, dir)
    private val notices = Notices(context)
    /** Le dernier essai n'a pas pu lire ce que l'appareil garde. */
    private var unreadable = false
    private var active = false
    private val listeners = mutableSetOf<Ear>()

    /** Déconnexion demandée ici : elle n'est pas une surprise. */
    private var departing = false
    private var linked: String? = null

    /** Une discussion demandée avant l'ouverture. */
    var wanted: String? = null

    /** Ce qu'une autre app a donné avant l'ouverture. */
    private var given: Shared? = null
    private val told = mutableMapOf<String, Long>()

    fun open() {
        stage = Stage.Opening
        scope.launch {
            try {
                start()
                stuck = false
                unreadable = false
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                // Faute de place, par exemple, tout effacer ne réparerait rien.
                val again = unreadable
                unreadable = error is GeneralSecurityException || (error as? Failure.Refused)?.code == "unreadable"
                stuck = again && unreadable
                stage = Stage.Unavailable
            }
        }
    }

    /** Efface ce que l'appareil garde, quand il n'arrive plus à le lire. */
    fun startOver() {
        scope.launch {
            val done = withContext(Dispatchers.IO) {
                runCatching {
                    vault.forget()
                    dir.listFiles { file -> file.name.startsWith(DATA) }?.forEach { it.delete() }
                }
            }
            if (done.isSuccess) open()
        }
    }

    private suspend fun start() {
        val main = Handler(Looper.getMainLooper())
        // Dans l'ordre où le moteur les dit. Ses réponses, elles, peuvent passer devant.
        val listener = object : Listener {
            override fun news(news: News) {
                main.post { heard(news) }
            }

            override fun leaving(leaving: List<Outgoing>, posted: Posted?) {
                main.post { moved(leaving, posted) }
            }

            override fun progress(file: String, done: Float) {
                main.post { progress[file] = done }
            }

            override fun call(call: CallNow?) {
                main.post { calls.changed(call) }
            }

            override fun act(act: CallAct) {
                main.post { calls.act(act) }
            }
        }
        val key = withContext(Dispatchers.IO) {
            // L'app s'est fermée pendant un enregistrement.
            dir.listFiles { file -> file.name.startsWith(VOICE) }?.forEach { it.delete() }
            context.forgetShots()
            vault.key()
        }
        val opened = Engine.open(dir.path, key, server, deviceName(), listener)
        key.fill(0)
        engine = opened
        opened.setActive(active)
        val kept = opened.pendingInvitation()
        // Peut passer devant la nouvelle qui le dit.
        account = opened.account()
        val secret = linked
        invitation = kept?.let { Invitation.Open(it) }
        if ((account == null) != (screens.first() == Screen.Welcome)) home()
        wanted?.let { if (account != null) openConversation(it) }
        wanted = null
        stage = Stage.Ready
        forgetGone()
        if (active) lookForNewer()
        given?.let(::share)
        if (account != null) scope.launch { alerts.open() }
        else {
            // Déconnecté pendant que l'app était fermée, ou reparti de zéro : l'accord valait
            // pour ce compte-là.
            notices.forget()
            if (alerts.answered) alerts.forget()
        }
        if (secret != null) openLink(secret) else if (kept != null) reopen(kept)
    }

    /** Pour les essais : une app qu'on ferme ne garde rien en marche. */
    fun close() {
        silence()
        calls.close()
        scope.cancel()
        engine?.destroy()
        engine = null
    }

    fun play(id: String, contents: Contents, speech: Boolean, onBroken: () -> Unit) {
        silence()
        sound = Sound(context, id, contents, speech, onBroken).also {
            if (speech) it.hurry(speed)
            it.play()
        }
    }

    /** La même pour tous les messages vocaux. */
    var speed by mutableFloatStateOf(1f)
        private set

    fun hurry(speed: Float) {
        this.speed = speed
        sound?.hurry(speed)
    }

    /** Un micro prêt à enregistrer un vocal. */
    fun recorder(): Recorder {
        silence()
        return Recorder(context, File(dir, "$VOICE${System.nanoTime()}.m4a"))
    }

    fun silence() {
        sound?.close()
        sound = null
    }

    fun setActive(active: Boolean) {
        this.active = active
        calls.visible = active
        if (active) {
            notices.seen()
            alerts.look()
            lookForNewer()
        }
        engine?.setActive(active)
    }

    /** Une fois par jour : l'app ne vient d'aucun magasin, personne d'autre ne le dira. */
    private fun lookForNewer() {
        val now = SystemClock.elapsedRealtime()
        if (engine == null || newest > 0 && now - askedNewest < BETWEEN_VERSIONS) return
        askedNewest = now
        scope.launch { attempt { newest()?.let { newest = it.toInt() } } }
    }

    /** Google nous a réveillés. `patience` : le temps qu'Android laisse, en millisecondes. */
    suspend fun woken(patience: Long, urgent: Boolean) {
        if (active) return
        val before = notices.rung
        val done = withTimeoutOrNull(patience) {
            // L'app vient peut-être de démarrer pour cela.
            while (stage == Stage.Opening) delay(GLANCE)
            account == null || engine?.wake((patience - OPENING).toULong()) == true
        }
        if (done == true) notices.clear()
        // Rien à dire non plus si le message est arrivé, et que seule la suite a manqué.
        else if (urgent && notices.rung == before && account != null && alerts.wanted && !active) notices.vague()
    }

    fun networkChanged() {
        engine?.networkChanged()
    }

    /** Une discussion ouverte. */
    interface Ear {
        fun heard(news: News)

        fun posted(posted: Posted)
    }

    fun listen(ear: Ear): () -> Unit {
        listeners += ear
        return { listeners -= ear }
    }

    private fun moved(now: List<Outgoing>, posted: Posted?) {
        // Le message d'abord : il prend la place de l'envoi sans disparaître un instant.
        // Son fichier change de nom, pas d'image.
        val before = leaving.find { it.id == posted?.outgoing }?.file
        val sent = (posted?.message?.content as? Content.File)?.file
        if (before != null && sent != null) pictures[before.id]?.let { pictures.put(sent.id, it) }
        posted?.let { listeners.toList().forEach { ear -> ear.posted(it) } }
        val files = { all: List<Outgoing> -> all.mapNotNull { it.file?.id }.toSet() }
        (files(leaving) - files(now)).forEach(progress::remove)
        leaving = now
    }

    private fun heard(news: News) {
        known = news.known
        conversations = news.conversations
        online = news.online
        news.typing.forEach(::showTyping)
        // Ce qu'il écrivait est arrivé.
        news.messages.forEach { if (!it.message.fromMe) hideTyping(it.conversation) }
        val before = account
        account = news.account
        if (stage == Stage.Ready) {
            if (before == null && news.account != null) entered()
            if (before != null && news.account == null) left()
        }
        listeners.toList().forEach { it.heard(news) }
        // Même avant que l'app soit prête : c'est peut-être pour ce message qu'elle s'ouvre.
        notices.heard(news, telling = !active && alerts.wanted)
        if (stage == Stage.Ready) forgetGone()
    }

    private var lately: List<String>? = null

    /** Ferme les écrans des discussions retirées, d'ici ou d'un autre appareil. */
    private fun forgetGone() {
        if (!known && account != null) return
        val open = conversations.map { it.id }
        screens.removeAll { it is Screen.OfFriend && it.id !in open }
        if (open == lately) return
        lately = open
        scope.launch(Dispatchers.IO) {
            originals.listFiles { one -> one.name !in open }?.forEach { it.deleteRecursively() }
        }
    }

    private fun entered() {
        scope.launch { alerts.open() }
        val open = invitation is Invitation.Open
        home()
        if (open) {
            screens += Screen.Invited
            accept(joining = true)
        }
    }

    private fun left() {
        scope.launch { alerts.forget() }
        notices.forget()
        silence()
        pictures.evictAll()
        drafts.clear()
        leaving = emptyList()
        progress.clear()
        typing.values.forEach { it.cancel() }
        typing.clear()
        told.clear()
        home()
        if (!departing) {
            screens += Screen.Login
            notice = Notice(R.string.error_session_revoked)
        }
        departing = false
    }

    /** Ferme tout, sauf le premier écran. */
    fun home() {
        screens.clear()
        screens += if (account == null) Screen.Welcome else Screen.Conversations
    }

    fun go(screen: Screen) {
        notice = null
        if (screens.last() != screen) screens += screen
    }

    fun back() {
        notice = null
        if (screens.size > 1) screens.removeAt(screens.lastIndex)
    }

    fun openConversation(id: String) {
        home()
        screens += Screen.Conversation(id)
    }

    /** Une autre app donne quelque chose à envoyer. Reste à dire à qui. */
    fun share(shared: Shared) {
        if (stage != Stage.Ready) {
            given = shared
            return
        }
        given = null
        screens.removeAll { it is Screen.Share }
        // L'appel en cours cacherait la question.
        calls.folded = true
        if (account != null && !shared.isEmpty) go(Screen.Share(shared))
        else notice = Notice(if (account == null) R.string.share_no_account else R.string.share_nothing)
    }

    /** L'ajoute à ce qui était commencé avec cet ami. */
    fun give(shared: Shared, id: String) {
        // Touché deux fois.
        if (screens.last() !is Screen.Share) return
        notice = null
        openConversation(id)
        val writing = drafts.getOrPut(id) { Writing() }
        writing.follow(shared.text)
        val all = writing.choose(this, context.contentResolver, shared.files, asIs = false)
        if (!all) notice = Notice(R.string.too_many_files)
    }

    /** Ce que fait un formulaire. Rend le code de l'erreur, s'il y en a une. */
    suspend fun submit(work: suspend Engine.() -> Unit): String? {
        if (busy) return null
        busy = true
        return try {
            attempt(work)
        } finally {
            busy = false
        }
    }

    /** Fait ce travail et rend le code de l'erreur, s'il y en a une. */
    suspend fun attempt(work: suspend Engine.() -> Unit): String? = try {
        ask(work)
        null
    } catch (failure: Failure.Refused) {
        failure.code
    }

    /** Demande quelque chose au moteur. Lance `Failure.Refused` s'il ne peut pas. */
    suspend fun <T> ask(work: suspend Engine.() -> T): T =
        (engine ?: throw Failure.Refused("server")).work()

    /**
     * Le compte va disparaître de cet appareil, et la personne l'a voulu. La réponse
     * peut passer devant la nouvelle : c'est `left` qui clôt un départ réussi.
     */
    suspend fun leaving(work: suspend () -> Unit) {
        departing = true
        try {
            work()
        } catch (error: Throwable) {
            departing = false
            throw error
        }
    }

    /** Un lien ouvert depuis une autre app. */
    fun openLink(secret: String) {
        // Avant l'ouverture, ou pendant que la personne note son code.
        if (stage != Stage.Ready) {
            linked = secret
            return
        }
        linked = null
        invitation = Invitation.Opening
        // Déjà ouvert plus bas, il y serait deux fois.
        screens.removeAll { it == Screen.Invited }
        go(Screen.Invited)
        scope.launch {
            val error = attempt {
                when (val opened = openInvitation(secret)) {
                    is Opened.Invited -> invitation = Invitation.Open(opened.from)
                    is Opened.AlreadyFriends -> {
                        closeInvitation(opened.conversation)
                        notice = Notice(R.string.error_already_friends)
                    }
                }
            }
            if (error != null) invitation = Invitation.Failed(secret, error)
        }
    }

    /** La caméra a lu un QR code. `false` s'il ne vient pas d'ici. */
    fun scanned(text: String): Boolean {
        // L'écran s'en va, et une dernière image arrive.
        if (screens.last() != Screen.Scan) return true
        val secret = invitationSecret(text).takeIf { text.startsWith("${BuildConfig.SERVER}/#") }
        if (secret == null && newDeviceName(text) == null) return false
        // Revenir en arrière ne doit pas le lire encore.
        val _ = screens.removeAt(screens.lastIndex)
        if (secret != null) openLink(secret) else go(Screen.NewDevice(text))
        return true
    }

    /** Au lancement, un lien gardé qui ne marche plus est oublié sans rien dire. */
    private fun reopen(kept: Invited) {
        val before = invitation
        scope.launch {
            var opened: Opened? = null
            val error = attempt { opened = openInvitation(kept.secret) }
            // La personne a déjà répondu.
            if (invitation != before) return@launch
            when (val found = opened) {
                is Opened.AlreadyFriends -> closeInvitation(found.conversation)
                is Opened.Invited -> if (screens.size == 1) go(Screen.Invited)
                null -> if (isGone(error)) refuse()
            }
        }
    }

    /** `joining` : la personne vient d'ouvrir son compte pour cela. */
    fun accept(joining: Boolean = false) {
        val from = (invitation as? Invitation.Open)?.from ?: return
        if (accepting) return
        accepting = true
        scope.launch {
            val error = attempt { closeInvitation(acceptInvitation()) }
            accepting = false
            when {
                error == null -> {}
                joining && error == "expired_invitation" -> {
                    closeInvitation(null)
                    notice = Notice(R.string.invited_too_late, from.name)
                }
                isGone(error) -> invitation = Invitation.Failed(from.secret, error)
                else -> invitation = Invitation.Open(from, error)
            }
        }
    }

    /** Le lien reste valable : il peut être rouvert plus tard. */
    fun refuse() {
        closeInvitation(null)
        scope.launch { attempt { forgetInvitation() } }
    }

    private fun closeInvitation(conversation: String?) {
        invitation = null
        // Ailleurs, la personne fait déjà autre chose.
        val here = screens.last() == Screen.Invited
        screens.removeAll { it == Screen.Invited }
        if (screens.isEmpty()) home()
        if (here && conversation != null) openConversation(conversation)
    }

    /** À appeler à chaque touche. */
    fun wrote(id: String) {
        val now = System.nanoTime() / 1_000_000
        if (now - (told[id] ?: -TOLD_EVERY) < TOLD_EVERY) return
        told[id] = now
        scope.launch { attempt { typing(id) } }
    }

    /** Le message est parti : la suite est un nouveau message. */
    fun sent(id: String) {
        told -= id
    }

    private fun showTyping(id: String) {
        typing[id]?.cancel()
        typing[id] = scope.launch {
            delay(TYPING_SHOWN)
            typing -= id
        }
    }

    private fun hideTyping(id: String) {
        typing.remove(id)?.cancel()
    }

    /** Celui que la personne a donné à son téléphone, ou son modèle. */
    private fun deviceName(): String {
        val given = Settings.Global.getString(context.contentResolver, Settings.Global.DEVICE_NAME)
        return given?.takeIf(String::isNotBlank)
            ?: "${Build.MANUFACTURER.replaceFirstChar(Char::uppercase)} ${Build.MODEL}"
    }

    private companion object {
        /** Le nom de la base du moteur, et de ses fichiers voisins. */
        const val DATA = "messagerie.db"

        /** Le début du nom d'un vocal en cours d'enregistrement. */
        const val VOICE = "vocal-"

        /** Le temps qu'on montre « Écrit… » sans nouveau signe de l'ami, en millisecondes. */
        const val TYPING_SHOWN = 6_000L

        /** Moins que ce temps : tant qu'on écrit, l'ami le voit sans interruption. */
        const val TOLD_EVERY = 4_000L
        const val GLANCE = 50L
        const val BETWEEN_VERSIONS = 24 * 3_600_000L

        /** Le temps de démarrer, gardé sur celui du réveil. */
        const val OPENING = 1_500L
    }
}

/** Réessayer n'y changera rien. */
fun isGone(error: String?): Boolean = error == "expired_invitation" || error == "own_invitation"

/** Le nom sous lequel la personne connaît son ami. */
val Conversation.shownName: String get() = nickname ?: name

val Conversation.friends: Boolean get() = friendship == Friendship.FRIENDS

/** `true` si un autre ami est affiché sous le même nom : il faut aussi son ID. */
fun Conversation.isAmbiguous(all: List<Conversation>): Boolean =
    all.any { it.id != id && it.shownName == shownName }
