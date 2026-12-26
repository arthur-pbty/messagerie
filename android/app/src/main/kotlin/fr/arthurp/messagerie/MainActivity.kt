package fr.arthurp.messagerie

import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.coerceIn
import androidx.compose.ui.unit.dp
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.ui.NavDisplay
import fr.arthurp.messagerie.engine.Stage
import fr.arthurp.messagerie.screens.AddFriend
import fr.arthurp.messagerie.screens.Arrival
import fr.arthurp.messagerie.screens.CallBar
import fr.arthurp.messagerie.screens.CallScreen
import fr.arthurp.messagerie.screens.Conversation
import fr.arthurp.messagerie.screens.Conversations
import fr.arthurp.messagerie.screens.DeleteAccount
import fr.arthurp.messagerie.screens.Friend
import fr.arthurp.messagerie.screens.Invited
import fr.arthurp.messagerie.screens.Login
import fr.arthurp.messagerie.screens.MyAccount
import fr.arthurp.messagerie.screens.NewDevice
import fr.arthurp.messagerie.screens.Recover
import fr.arthurp.messagerie.screens.RenewCode
import fr.arthurp.messagerie.screens.Ringing
import fr.arthurp.messagerie.screens.SaveCode
import fr.arthurp.messagerie.screens.Scan
import fr.arthurp.messagerie.screens.Scheduled
import fr.arthurp.messagerie.screens.Share
import fr.arthurp.messagerie.screens.SignUp
import fr.arthurp.messagerie.screens.Welcome
import fr.arthurp.messagerie.ui.Actions
import fr.arthurp.messagerie.ui.Banner
import fr.arthurp.messagerie.ui.Confirm
import fr.arthurp.messagerie.ui.Envelope
import fr.arthurp.messagerie.ui.Late
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Page
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.TextLink
import fr.arthurp.messagerie.ui.Theme
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.colors

class MainActivity : ComponentActivity() {
    private val session get() = (application as App).session

    override fun onCreate(savedInstanceState: Bundle?) {
        // L'heure s'écrit toujours sur la doublure, qui est foncée.
        enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT))
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) follow(intent) else restore(savedInstanceState)
        setContent { Theme { Whole(session) } }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        follow(intent)
    }

    /** Un lien d'ami, ou ce qu'une autre app partage. Rouvrir l'app depuis les apps récentes ne le rejoue pas. */
    private fun follow(intent: Intent) {
        if (intent.action == CALL) session.calls.folded = false
        if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        if (intent.action == OPEN) {
            val id = intent.data?.schemeSpecificPart
            if (id != null && session.account != null) session.openConversation(id)
            else if (id != null) session.wanted = id
            return
        }
        Shared.by(intent, packageName)?.let(session::share)
        if (intent.action != Intent.ACTION_VIEW) return
        invitationSecret(intent.dataString)?.let(session::openLink)
    }

    override fun onStart() {
        super.onStart()
        session.setActive(true)
    }

    override fun onStop() {
        super.onStop()
        session.setActive(false)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putSerializable(SCREENS, ArrayList(session.screens))
    }

    /** Android a fermé l'app pour faire de la place : elle revient au même écran. */
    private fun restore(state: Bundle) {
        if (session.stage != Session.Stage.Opening) return
        @Suppress("DEPRECATION", "UNCHECKED_CAST")
        val kept = state.getSerializable(SCREENS) as? ArrayList<Screen> ?: return
        if (kept.isEmpty()) return
        session.screens.clear()
        session.screens += kept.filter { it != Screen.Invited && it !is Screen.Share }
    }

    companion object {
        private const val SCREENS = "screens"

        /** Montrer l'appel en cours. */
        const val CALL = "fr.arthurp.messagerie.CALL"

        /** Ouvrir une discussion, depuis sa notification. */
        const val OPEN = "fr.arthurp.messagerie.OPEN"
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Whole(session: Session) {
    val screen = session.screens.last()
    val beside = WindowInsets.navigationBars.union(WindowInsets.displayCutout)
    Column(Modifier.fillMaxSize().background(colors.paper)) {
        Envelope(owner(session, screen) ?: Lining.EXAMPLE_ID, height(session, screen), mixing(session))
        Column(
            Modifier.weight(1f).imePadding()
                .windowInsetsPadding(beside.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)),
        ) {
            Calling(session)
            val account = session.account
            // En grandes lettres, ils ne doivent pas prendre tout l'écran.
            val tallest = LocalWindowInfo.current.containerDpSize.height * 0.4f
            Column(Modifier.heightIn(max = tallest).verticalScroll(rememberScrollState())) {
                session.notice?.let { Banner(stringResource(it.text, it.argument ?: "")) }
                if (account?.unsaved == true) Banner(stringResource(R.string.unsaved))
                val calm = account?.unconfirmedCode == null && (screen == Screen.Conversations || screen == Screen.Account)
                if (calm && session.newest > BuildConfig.VERSION_CODE) {
                    val browser = LocalUriHandler.current
                    Banner(stringResource(R.string.newer)) {
                        TextLink(stringResource(R.string.newer_download), {
                            // Sans navigateur, il n'y a rien à ouvrir.
                            val _ = runCatching { browser.openUri("${BuildConfig.SERVER}/android/messagerie.apk") }
                        })
                    }
                }
                if (calm && account?.recoveryInDoubt == true) {
                    Banner(stringResource(R.string.recovery_in_doubt)) {
                        TextLink(stringResource(R.string.account_renew_code), { session.go(Screen.RenewCode) })
                    }
                }
            }
            when {
                session.stage == Session.Stage.Opening -> Box(Modifier.fillMaxSize(), Alignment.Center) {
                    Late { Words(stringResource(R.string.opening)) }
                }
                session.stage == Session.Stage.Unavailable -> Page(stringResource(R.string.unavailable_title)) {
                    Words(stringResource(R.string.unavailable_advice))
                    Actions {
                        PushButton(stringResource(R.string.retry), session::open, look = Look.Primary)
                        if (session.stuck) {
                            Confirm(
                                session.scope,
                                button = stringResource(R.string.start_over),
                                title = stringResource(R.string.start_over_title),
                                text = stringResource(R.string.start_over_text),
                                cancel = stringResource(R.string.cancel),
                                action = stringResource(R.string.start_over_action),
                                look = Look.Danger,
                            ) {
                                session.startOver()
                                null
                            }
                        }
                    }
                }
                account?.unconfirmedCode != null -> SaveCode(session, account)
                else -> Screens(session)
            }
        }
    }
}

/** L'appel en cours, s'il y en a un : sa ligne ici, ou son écran par-dessus tout. */
@Composable
fun Calling(session: Session, onFold: (() -> Unit)? = null) {
    val calls = session.calls
    val ask = rememberLauncherForActivityResult(RequestMultiplePermissions()) { calls.answered() }
    val asking = calls.asking
    LaunchedEffect(asking) { if (asking != null) ask.launch(asking.toTypedArray()) }
    val call = calls.now ?: return
    val conversation = session.conversations.find { it.id == call.conversation } ?: return
    when {
        call.stage == Stage.RINGING -> Ringing(calls, call, conversation, alone = onFold != null)
        calls.folded && onFold == null -> CallBar(calls, call, conversation)
        else -> CallScreen(session, call, conversation, onFold)
    }
}

@Composable
private fun Screens(session: Session) = NavDisplay(
    backStack = session.screens,
    modifier = Modifier.fillMaxSize(),
    onBack = session::back,
    entryProvider = { screen ->
        NavEntry(screen) {
            when (screen) {
                Screen.Welcome -> Welcome(session)
                Screen.SignUp -> SignUp(session)
                Screen.Login -> Login(session)
                Screen.Arrival -> Arrival(session)
                Screen.Recover -> Recover(session)
                Screen.Invited -> Invited(session)
                Screen.Conversations -> Conversations(session)
                Screen.AddFriend -> AddFriend(session)
                Screen.Account -> session.account?.let { MyAccount(session, it) }
                Screen.Scan -> Scan(session)
                is Screen.NewDevice -> NewDevice(session, screen.code)
                Screen.RenewCode -> RenewCode(session)
                Screen.DeleteAccount -> DeleteAccount(session)
                is Screen.Share -> screen.given?.let { Share(session, it) }
                is Screen.OfFriend -> session.conversations.find { it.id == screen.id }?.let {
                    when (screen) {
                        is Screen.Conversation -> Conversation(session, it)
                        is Screen.Scheduled -> Scheduled(session, it)
                        is Screen.Friend -> Friend(session, it)
                    }
                }
                else -> {}
            }
        }
    },
)

/** L'enveloppe est celle de la personne dont parle l'écran. */
private fun owner(session: Session, screen: Screen): String? {
    val invitation = session.invitation
    return when {
        screen is Screen.OfFriend -> session.conversations.find { it.id == screen.id }?.friend
        screen == Screen.Invited && invitation is Invitation.Open -> invitation.from.id
        else -> session.account?.id
    }
}

private fun mixing(session: Session) =
    session.busy || session.accepting || session.invitation is Invitation.Opening

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun height(session: Session, screen: Screen): Dp {
    val window = LocalWindowInfo.current.containerDpSize.height
    return when {
        // Le clavier, ou un téléphone couché : la place est pour ce qu'on lit.
        WindowInsets.isImeVisible || window < 480.dp -> 40.dp
        session.stage != Session.Stage.Ready -> (window * 0.3f).coerceIn(140.dp, 272.dp)
        session.account?.unconfirmedCode != null -> 96.dp
        screen is Screen.Conversation -> 40.dp
        screen == Screen.Welcome || screen == Screen.Invited -> (window * 0.3f).coerceIn(140.dp, 272.dp)
        else -> 96.dp
    }
}
