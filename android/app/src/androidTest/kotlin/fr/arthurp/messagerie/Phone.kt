package fr.arthurp.messagerie

import android.app.Activity
import android.app.Application
import android.app.KeyguardManager
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.util.Log
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ComposeTimeoutException
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.printToString
import androidx.compose.ui.test.swipeDown
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import fr.arthurp.messagerie.engine.CallAct
import fr.arthurp.messagerie.engine.CallNow
import fr.arthurp.messagerie.engine.Content
import fr.arthurp.messagerie.engine.Draft
import fr.arthurp.messagerie.engine.Engine
import fr.arthurp.messagerie.engine.File as FileOf
import fr.arthurp.messagerie.engine.FileKind
import fr.arthurp.messagerie.engine.Listener
import fr.arthurp.messagerie.engine.Message
import fr.arthurp.messagerie.engine.News
import fr.arthurp.messagerie.engine.Opened
import fr.arthurp.messagerie.engine.Outgoing
import fr.arthurp.messagerie.engine.Post
import fr.arthurp.messagerie.engine.Posted
import fr.arthurp.messagerie.engine.What
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.rules.ExternalResource
import org.junit.rules.RuleChain
import org.junit.rules.TestRule

const val PASSWORD = "trois petits pois verts"
private const val LONGEST = 20_000L
private val folders = AtomicInteger()

private val arguments get() = InstrumentationRegistry.getArguments()
val app get() = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as App

/** L'adresse du serveur d'essai, sur l'ordinateur. */
private val server get() = arguments.getString("server") ?: "http://10.0.2.2:8499"

private fun folder(): File =
    File(app.cacheDir, "essai-${android.os.Process.myPid()}-${folders.getAndIncrement()}").apply { mkdirs() }

/** L'app, sur un téléphone neuf, et les doigts de la personne. */
class Phone : ExternalResource() {
    private val compose = createEmptyComposeRule()
    val rule: TestRule = RuleChain.outerRule(compose).around(this)
    private val dir = folder()
    private var activity: ActivityScenario<MainActivity>? = null
    val session get() = app.session

    override fun before() = start()

    override fun after() = close()

    fun close() {
        // Hors de l'écran, Android met trois quarts de minute à la fermer.
        if (activity?.state == Lifecycle.State.CREATED) comeBack()
        activity?.close()
        activity = null
        onMain { app.session.close() }
    }

    fun start(link: String? = null) = start(
        if (link == null) Intent() else Intent(Intent.ACTION_VIEW, Uri.parse(link)),
    )

    fun start(intent: Intent) {
        activity?.close()
        onMain {
            app.session.close()
            app.session = Session(app, dir, server, Vault(dir, "essai")).apply { open() }
        }
        activity = ActivityScenario.launch(intent.setClass(app, MainActivity::class.java))
    }

    /** Android a fermé l'app pour faire de la place, écran enregistré. La personne y revient. */
    fun killed() {
        val between = object : Application.ActivityLifecycleCallbacks {
            override fun onActivityCreated(activity: Activity, savedInstanceState: Bundle?) = Unit
            override fun onActivityStarted(activity: Activity) = Unit
            override fun onActivityResumed(activity: Activity) = Unit
            override fun onActivityPaused(activity: Activity) = Unit
            override fun onActivityStopped(activity: Activity) = Unit
            override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) = Unit
            override fun onActivityDestroyed(activity: Activity) {
                app.session.close()
                app.session = Session(app, dir, server, Vault(dir, "essai")).apply { open() }
            }
        }
        app.registerActivityLifecycleCallbacks(between)
        activity!!.recreate()
        app.unregisterActivityLifecycleCallbacks(between)
    }

    /** Android a fermé l'app en arrière-plan. Elle se rouvre sans écran, comme après un réveil. */
    fun reborn(between: () -> Unit) {
        onMain { app.session.close() }
        // L'ancienne finit d'écrire ce qu'elle a reçu.
        Thread.sleep(1_500)
        between()
        onMain { app.session = Session(app, dir, server, Vault(dir, "essai")).apply { open() } }
    }

    /** Ce que l'app garde ne se lit plus. */
    fun spoil() {
        // Son journal la réparerait tout seul. Des fichiers neufs : le moteur d'avant
        // finit peut-être encore avec les siens.
        dir.listFiles { file -> file.name.startsWith("messagerie.db") }!!.forEach { it.delete() }
        File(dir, "messagerie.db").writeBytes(ByteArray(4_096) { 7 })
    }

    /** L'app ne peut plus ouvrir sa base, le temps de `meanwhile`. Rien n'est abîmé. */
    fun blocked(meanwhile: () -> Unit) {
        val (base, aside) = File(dir, "messagerie.db") to File(dir, "ailleurs")
        check(base.renameTo(aside) && base.mkdir())
        meanwhile()
        check(base.delete() && aside.renameTo(base))
    }

    /** La personne range son téléphone, puis le ressort. */
    fun leave() {
        val _ = activity!!.moveToState(Lifecycle.State.CREATED)
    }

    fun comeBack() {
        val _ = activity!!.moveToState(Lifecycle.State.RESUMED)
    }

    fun onMain(work: () -> Unit) = InstrumentationRegistry.getInstrumentation().runOnMainSync(work)

    fun activity(work: (MainActivity) -> Unit) = activity!!.onActivity(work)

    fun until(what: String, seen: () -> Boolean) = try {
        compose.waitUntil(what, LONGEST) { seen() }
    } catch (_: ComposeTimeoutException) {
        val roots = compose.onAllNodes(isRoot())
        val shown = roots.fetchSemanticsNodes().indices.map { roots[it].printToString(Int.MAX_VALUE) }
        throw AssertionError("jamais vu : $what. À l'écran :\n${shown.joinToString("\n")}")
    }

    /** Comme `until`, quand l'app n'est pas à l'écran. */
    fun away(what: String, instead: () -> Any? = { null }, seen: () -> Boolean) {
        val end = System.currentTimeMillis() + LONGEST
        while (!seen()) {
            check(System.currentTimeMillis() < end) { "jamais vu : $what, mais ${instead()}" }
            Thread.sleep(50)
        }
    }

    private fun find(matcher: SemanticsMatcher): SemanticsNodeInteraction {
        until(matcher.description) { compose.onAllNodes(matcher).fetchSemanticsNodes().isNotEmpty() }
        // Pendant le passage d'un écran à l'autre, l'ancien est encore là.
        until("un seul ${matcher.description}") { compose.onAllNodes(matcher).fetchSemanticsNodes().size == 1 }
        return compose.onNode(matcher)
    }

    fun sees(text: String) {
        find(hasText(text, substring = true))
    }

    fun seesNot(text: String) = until("plus de « $text »") {
        compose.onAllNodes(hasText(text, substring = true)).fetchSemanticsNodes().isEmpty()
    }

    /** Touche ce qui porte ce texte ou ce nom. */
    fun tap(name: String) {
        val clicks = SemanticsMatcher("« $name », à toucher") {
            it.config.contains(SemanticsActions.OnClick) && !it.config.contains(SemanticsProperties.Disabled) &&
                (it.config.getOrNull(SemanticsProperties.Text)?.any { text -> text.text == name } == true ||
                    it.config.getOrNull(SemanticsProperties.ContentDescription)?.contains(name) == true)
        }
        val button = find(clicks)
        val _ = runCatching { button.performScrollTo() }
        settled(clicks)
        button.performClick()
    }

    fun openAccount() {
        tap("Mon compte")
        seesAccount()
    }

    /** Toute la page : ce que le serveur répond l'allonge, et pousse les boutons hors de l'écran. */
    fun seesAccount() {
        val _ = find(hasText("Cet appareil"))
        sees("Tes photos et fichiers prennent")
    }

    /** Attend qu'il ne bouge plus : le clavier s'ouvre peut-être, et le doigt tomberait à côté. */
    private fun settled(matcher: SemanticsMatcher) {
        var before: Any? = null
        until("${matcher.description} immobile") {
            val now = compose.onAllNodes(matcher).fetchSemanticsNodes().singleOrNull()?.boundsInWindow
            val still = now != null && now == before
            before = now
            if (!still) Thread.sleep(150)
            still
        }
    }

    /** Ce que l'app a sur le disque. */
    fun files(): List<File> = dir.walk().filter { it.isFile }.toList()

    /** Le texte de ce qui porte ce nom. */
    fun shown(name: String): String? = compose.onAllNodes(hasContentDescription(name)).fetchSemanticsNodes()
        .singleOrNull()?.config?.getOrNull(SemanticsProperties.Text)?.joinToString { it.text }

    fun reach(name: String, value: Float) = find(hasContentDescription(name)).performSemanticsAction(SemanticsActions.SetProgress) {
        val _ = it(value)
    }

    /** Touche le dernier, une fois qu'il y en a `count`. */
    fun tapLast(name: String, count: Int) {
        val all = compose.onAllNodes(hasContentDescription(name))
        until("$count « $name »") { all.fetchSemanticsNodes().size == count }
        // La liste se lit de bas en haut : l'ordre ne dit pas lequel est le dernier.
        val lowest = all.fetchSemanticsNodes().withIndex().maxBy { it.value.boundsInWindow.top }.index
        all[lowest].performClick()
    }

    /** Un fichier que la personne pourrait choisir. */
    fun fileOf(name: String, contents: ByteArray): File = File(dir, name).apply { writeBytes(contents) }

    fun asset(name: String): ByteArray =
        InstrumentationRegistry.getInstrumentation().context.assets.open(name).use { it.readBytes() }

    /** Une autre app donne quelque chose à envoyer, l'app étant déjà ouverte. */
    fun share(intent: Intent) = activity { it.startActivity(intent.setClass(it, MainActivity::class.java)) }

    /** Ce que rend le choix de photos d'Android, ou celui de fichiers. */
    fun choose(vararg files: File, asIs: Boolean = false): Boolean {
        var all = false
        onMain {
            val writing = session.drafts.values.single()
            all = writing.choose(session, app.contentResolver, files.map(Uri::fromFile), asIs)
        }
        return all
    }

    /** La fin du nom dépend de l'heure. */
    fun tapStarting(name: String) {
        val starts = SemanticsMatcher("« $name… », à toucher") {
            it.config.contains(SemanticsActions.OnClick) &&
                it.config.getOrNull(SemanticsProperties.Text)?.any { text -> text.text.startsWith(name) } == true
        }
        val found = find(starts)
        val _ = runCatching { found.performScrollTo() }
        settled(starts)
        found.performClick()
    }

    fun string(id: Int): String = app.getString(id)

    /** Demande quelque chose au moteur de l'app. */
    fun <T> does(work: suspend Engine.() -> T): T = runBlocking { session.ask(work) }

    /** Dans une fenêtre de confirmation, dont le bouton porte le même nom que celui d'avant. */
    fun tapInDialog(name: String) {
        find(hasText(name) and SemanticsMatcher.keyIsDefined(SemanticsActions.OnClick) and hasAnyAncestor(isDialog()))
            .performClick()
    }

    /** Touche une ligne qui contient ce texte, parmi d'autres. */
    fun tapText(text: String) {
        find(hasAnyDescendant(hasText(text)) and SemanticsMatcher.keyIsDefined(SemanticsActions.OnClick) or
            (hasText(text) and SemanticsMatcher.keyIsDefined(SemanticsActions.OnClick))).performClick()
    }

    /** Ne défile pas : ce doit être touchable tout de suite. */
    fun tapWithinScreen(name: String) {
        find(hasText(name) and SemanticsMatcher.keyIsDefined(SemanticsActions.OnClick))
            .assertIsDisplayed().performClick()
    }

    /** Tout entier à l'écran. */
    fun isWithinScreen(text: String) {
        val said = find(hasText(text)).fetchSemanticsNode()
        assertEquals("caché : $text", said.size.height.toFloat(), said.boundsInWindow.height, 1f)
    }

    fun seesNamed(name: String) {
        find(hasContentDescription(name, substring = true))
    }

    fun value(field: String): String = find(hasContentDescription(field) and SemanticsMatcher.keyIsDefined(SemanticsProperties.EditableText))
        .fetchSemanticsNode().config[SemanticsProperties.EditableText].text

    fun scrollUpTo(list: String, text: String) {
        val found = find(hasContentDescription(list))
        until("« $text » plus haut") {
            found.performTouchInput { swipeDown(durationMillis = 60) }
            compose.onAllNodes(hasText(text)).fetchSemanticsNodes().isNotEmpty()
        }
    }

    fun follow(link: String) = activity {
        it.startActivity(Intent(it, MainActivity::class.java).setAction(Intent.ACTION_VIEW).setData(Uri.parse(link)))
    }

    /** Une image de l'écran, pour la regarder. Les écrans secrets sont noirs. */
    fun picture(name: String) {
        compose.waitForIdle()
        Thread.sleep(700)
        val picture = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
        File(app.getExternalFilesDir(null), "$name.png").outputStream().use {
            check(picture.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it))
        }
    }

    fun night(on: Boolean) = shell("cmd uimode night ${if (on) "yes" else "no"}")

    /** Montre aussi les écrans secrets sur les images. */
    fun unveil() = activity { it.window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE) }

    /** L'écran ne s'éteint pas tout seul. */
    fun staysOn(): Boolean {
        fun asks(view: View): Boolean =
            view.keepScreenOn || view is ViewGroup && (0..<view.childCount).any { asks(view.getChildAt(it)) }
        var on = false
        activity { on = asks(it.window.decorView) }
        return on
    }

    fun isSecret(): Boolean {
        var secret = false
        activity { secret = it.window.attributes.flags and WindowManager.LayoutParams.FLAG_SECURE != 0 }
        return secret
    }

    /** Coupe le téléphone du réseau ; l'ami joué par l'essai l'est donc aussi. */
    fun offline(work: () -> Unit) {
        shell("cmd connectivity airplane-mode enable")
        try {
            work()
        } finally {
            shell("cmd connectivity airplane-mode disable")
        }
    }

    /** Google peut le réveiller. Après une coupure, ce lien revient en deux fois. */
    fun reachable() = away("un lien stable avec Google") {
        val link = told("dumpsys activity service com.google.android.gms/.gcm.GcmService")
        val since = Regex("connectTime=(\\d+):(\\d+)").find(link)?.destructured
        since != null && "connected=" in link && since.let { (minutes, seconds) -> 60 * minutes.toInt() + seconds.toInt() >= 8 }
    }

    /** Écran éteint, et un code pour le rouvrir. */
    fun locked(work: () -> Unit) {
        shell("locksettings set-pin 1234")
        try {
            shell("input keyevent KEYCODE_SLEEP")
            away("téléphone verrouillé") { app.getSystemService(KeyguardManager::class.java).isDeviceLocked }
            work()
        } finally {
            shell("input keyevent KEYCODE_WAKEUP")
            shell("wm dismiss-keyguard")
            Thread.sleep(1_000)
            shell("input text 1234")
            shell("input keyevent KEYCODE_ENTER")
            away("téléphone déverrouillé") { !app.getSystemService(KeyguardManager::class.java).isKeyguardLocked }
            shell("locksettings clear --old 1234")
        }
    }

    fun withLargeLetters(work: () -> Unit) {
        shell("settings put system font_scale 2.0")
        try {
            until("lettres agrandies") {
                var scale = 1f
                activity { scale = it.resources.configuration.fontScale }
                scale > 1.9f
            }
            work()
        } finally {
            shell("settings put system font_scale 1.0")
        }
    }

    /** Ce que répond le téléphone. */
    fun told(command: String): String {
        val answer = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command)
        return ParcelFileDescriptor.AutoCloseInputStream(answer).bufferedReader().use { it.readText() }
    }

    fun shell(command: String) {
        InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command).use {
            val _ = android.os.ParcelFileDescriptor.AutoCloseInputStream(it).readBytes()
        }
    }

    fun write(field: String, text: String) {
        val found = find(hasContentDescription(field) and hasSetTextAction())
        val _ = runCatching { found.performScrollTo() }
        found.performTextReplacement(text)
        // Le clavier commence à s'ouvrir un peu après.
        Thread.sleep(150)
    }

    fun isEnabled(button: String): Boolean =
        !find(hasText(button) and SemanticsMatcher.keyIsDefined(SemanticsActions.OnClick))
            .fetchSemanticsNode().config.contains(SemanticsProperties.Disabled)

    /** Ouvre le menu de ce message. `author` est « Toi » pour les nôtres. */
    fun open(author: String, message: String) {
        val bubble = hasContentDescription("$author\u00A0: $message") and SemanticsMatcher.keyIsDefined(SemanticsActions.OnClick)
        find(bubble)
        settled(bubble)
        // En bas : une citation, au-dessus, mène ailleurs.
        find(bubble).performTouchInput { click(bottomCenter - Offset(0f, 12f)) }
    }

    /** Un compte, et un ami dont la discussion est ouverte. */
    fun with(name: String): Friend {
        signUp("Léa")
        return addedBy(name)
    }

    fun addedBy(name: String): Friend {
        tap("Ajouter un ami")
        sees("Envoie ce lien à une seule personne.")
        val friend = Friend(name)
        friend.accept(value("Ton lien"))
        sees("Vous êtes amis. Écris le premier message.")
        return friend
    }

    fun says(text: String) {
        write("Ton message", text)
        tap("Envoyer")
        until("« $text » parti") { session.conversations.single().last.let { it?.text == text && it.seq != null } }
    }

    /** Crée un compte et rend son ID. */
    fun signUp(name: String): String {
        tap("Créer un compte")
        write("Ton nom", name)
        write("Mot de passe", PASSWORD)
        tap("Créer mon compte")
        sees("Note ton ID et ton code de secours")
        tap("J'ai noté mon ID et mon code de secours")
        tap("Continuer")
        return session.account!!.id
    }
}

/** Un ami, avec son propre appareil. */
class Friend(name: String, password: String = PASSWORD) : Listener {
    @Volatile
    private var last: News? = null
    val engine: Engine = runBlocking { Engine.open(folder().path, ByteArray(32), server, "Ami", this@Friend) }
    val id: String = runBlocking {
        engine.setActive(true)
        engine.register(name, password).id.also { engine.confirmCode() }
    }

    override fun news(news: News) {
        last = news
        news.changes.forEach { changes += it.what }
        Log.d("essai", "$news")
    }

    override fun leaving(leaving: List<Outgoing>, posted: Posted?) {
        this.leaving = leaving.size
    }

    override fun progress(file: String, done: Float) = Unit

    /** Où en est son appel. */
    @Volatile
    var call: CallNow? = null
        private set
    val line = FriendLine { engine }

    override fun call(call: CallNow?) {
        this.call = call
    }

    override fun act(act: CallAct) = line.act(act)

    fun untilCall(what: String, seen: (CallNow?) -> Boolean) {
        val end = System.currentTimeMillis() + LONGEST
        while (!seen(call)) {
            check(System.currentTimeMillis() < end) { "l'ami ne voit pas $what : $call" }
            Thread.sleep(50)
        }
    }

    /** Ce qui a changé depuis le début. */
    val changes = CopyOnWriteArrayList<What>()

    @Volatile
    private var leaving = 0

    val conversation get() = last!!.conversations.first().id

    /** Fait quelque chose avec son app. */
    fun <T> does(work: suspend Engine.(conversation: String) -> T): T = runBlocking { engine.work(conversation) }

    fun messages(): List<Message> = does { messages(it, null).messages }

    fun message(text: String): Message = messages().single { it.text == text }

    fun link(): String = runBlocking { "https://messagerie.arthurp.fr/#ami/${engine.invite().secret}" }

    /** Accepte ce lien et rend l'ID de la discussion. */
    fun accept(link: String): String = runBlocking {
        check(engine.openInvitation(link.substringAfter("#ami/")) is Opened.Invited)
        engine.acceptInvitation()
    }

    fun send(text: String, replyTo: String? = null) = does { send(it, Draft(text, null, replyTo, null)) }

    /** Attend un message, et reçoit son fichier. */
    fun file(number: Int): Pair<FileOf, ByteArray> {
        until { it.conversations.firstOrNull()?.last != null }
        val end = System.currentTimeMillis() + LONGEST
        while (files().size <= number) {
            check(System.currentTimeMillis() < end) { "l'ami n'a pas ce fichier : ${messages()}" }
            Thread.sleep(100)
        }
        val message = files()[number]
        val file = (message.content as Content.File).file
        val bytes = does {
            download(it, message)
            contents(file)!!.use { found -> ByteArrayOutputStream().apply { found.copyTo(this) }.toByteArray() }
        }
        return file to bytes
    }

    private fun files() = messages().filter { it.content is Content.File }

    /** Envoie un fichier, sans vérifier ce qu'il en dit. */
    fun sendFile(name: String, kind: FileKind, bytes: ByteArray, text: String = "") = does {
        post(it, listOf(Post(text, keep(name, kind) { bytes.inputStream() }, null, null)))
    }

    fun sees(what: What) {
        val end = System.currentTimeMillis() + LONGEST
        while (what !in changes) {
            check(System.currentTimeMillis() < end) { "l'ami ne voit pas $what : $changes" }
            Thread.sleep(50)
        }
    }

    fun until(seen: (News) -> Boolean) {
        val end = System.currentTimeMillis() + LONGEST
        while (last?.let(seen) != true) {
            check(System.currentTimeMillis() < end) { "l'ami ne voit rien de tel : $last" }
            Thread.sleep(50)
        }
    }

    fun receives(text: String) = until { it.conversations.first().last?.text == text }
}

/** Un appareil sans compte. */
class Visitor : Listener {
    val engine: Engine = runBlocking { Engine.open(folder().path, ByteArray(32), server, "Nouveau", this@Visitor) }

    override fun news(news: News) = Unit
    override fun leaving(leaving: List<Outgoing>, posted: Posted?) = Unit
    override fun progress(file: String, done: Float) = Unit
    override fun call(call: CallNow?) = Unit
    override fun act(act: CallAct) = Unit
}
