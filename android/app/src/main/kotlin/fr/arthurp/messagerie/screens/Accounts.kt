package fr.arthurp.messagerie.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.platform.LocalAutofillManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.Asked
import fr.arthurp.messagerie.Notice
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Screen
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.engine.Account
import fr.arthurp.messagerie.engine.Engine
import fr.arthurp.messagerie.messageFor
import fr.arthurp.messagerie.ui.Actions
import fr.arthurp.messagerie.ui.Check
import fr.arthurp.messagerie.ui.CopyButton
import fr.arthurp.messagerie.ui.Entry
import fr.arthurp.messagerie.ui.Field
import fr.arthurp.messagerie.ui.Look
import fr.arthurp.messagerie.ui.Marked
import fr.arthurp.messagerie.ui.Page
import fr.arthurp.messagerie.ui.Problem
import fr.arthurp.messagerie.ui.PushButton
import fr.arthurp.messagerie.ui.Secret
import fr.arthurp.messagerie.ui.Soft
import fr.arthurp.messagerie.ui.Submit
import fr.arthurp.messagerie.ui.TextLink
import fr.arthurp.messagerie.ui.Type
import fr.arthurp.messagerie.ui.Words
import fr.arthurp.messagerie.ui.rememberForm
import kotlinx.coroutines.launch

@Composable
fun Welcome(session: Session) = Page(stringResource(R.string.welcome_title)) {
    Words(stringResource(R.string.welcome_intro))
    Actions { SignUpOrLogin(session) }
}

@Composable
fun SignUpOrLogin(session: Session) {
    PushButton(stringResource(R.string.welcome_sign_up), { session.go(Screen.SignUp) }, look = Look.Primary)
    PushButton(stringResource(R.string.welcome_login), { session.go(Screen.Login) })
}

@Composable
fun SignUp(session: Session) = Page(stringResource(R.string.sign_up_title), session::back) {
    Secret()
    val form = rememberForm(session)
    val name = rememberTextFieldState()
    val password = remember { TextFieldState() }
    val submit = { form.submit({ register(name.said, password.said) }) }
    Field(
        stringResource(R.string.sign_up_name), name,
        hint = stringResource(R.string.sign_up_name_hint),
        error = form.errorOf(Entry.Name),
    )
    // Rien à proposer au gestionnaire de mots de passe : l'ID, qui compte, n'existe pas encore.
    Field(
        stringResource(R.string.password), password,
        hint = stringResource(R.string.password_hint),
        error = form.errorOf(Entry.Password),
        secret = true,
        onDone = submit,
    )
    Submit(session, form, stringResource(R.string.sign_up_submit), stringResource(R.string.sign_up_busy), onClick = submit)
}

@Composable
fun Login(session: Session) = Page(stringResource(R.string.login_title), session::back) {
    Secret()
    val form = rememberForm(session, Asked.Login)
    val autofill = LocalAutofillManager.current
    val id = rememberTextFieldState()
    val password = remember { TextFieldState() }
    val submit = { form.submit({ login(id.said, password.said) }) { autofill?.commit() } }
    Field(
        stringResource(R.string.your_id), id,
        hint = stringResource(R.string.login_id_hint),
        error = form.errorOf(Entry.Id),
        capitals = true,
        type = ContentType.Username,
    )
    Field(
        stringResource(R.string.password), password,
        error = form.errorOf(Entry.Password),
        secret = true,
        type = ContentType.Password,
        onDone = submit,
    )
    Submit(session, form, stringResource(R.string.login_submit), stringResource(R.string.login_busy), onClick = submit)
    TextLink(stringResource(R.string.login_forgotten), { session.go(Screen.Recover) }, Modifier.padding(top = 12.dp))
    TextLink(stringResource(R.string.arrival_open), { session.go(Screen.Arrival) })
}

@Composable
fun Recover(session: Session) {
    // Depuis un appareil connecté, on ne change que son propre mot de passe.
    val connected = remember { session.account?.id }
    val title = if (connected == null) R.string.recover_title_forgotten else R.string.recover_title_change
    Page(stringResource(title), session::back) {
        Secret()
        val form = rememberForm(session, Asked.Recovery)
        val autofill = LocalAutofillManager.current
        val id = rememberTextFieldState(connected.orEmpty())
        val code = remember { TextFieldState() }
        val password = remember { TextFieldState() }
        val submit = {
            form.submit({ recover(id.said, code.said, password.said) }) {
                autofill?.commit()
                if (connected != null) session.back()
                session.notice = Notice(R.string.recover_done)
            }
        }
        Words(stringResource(R.string.recover_intro))
        Field(
            stringResource(R.string.your_id), id,
            error = form.errorOf(Entry.Id),
            readOnly = connected != null,
            capitals = true,
            type = ContentType.Username,
        )
        Field(
            stringResource(R.string.your_code), code,
            hint = stringResource(R.string.recover_code_hint),
            error = form.errorOf(Entry.Code),
            capitals = true,
            private = true,
        )
        Field(
            stringResource(R.string.recover_password), password,
            hint = stringResource(R.string.password_hint),
            error = form.errorOf(Entry.Password),
            secret = true,
            type = ContentType.NewPassword,
            onDone = submit,
        )
        Submit(session, form, stringResource(R.string.recover_submit), stringResource(R.string.changing), onClick = submit)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SaveCode(session: Session, account: Account) = Page(stringResource(R.string.save_code_title)) {
    Secret()
    // Gardé tel quel : le code disparaît du compte dès qu'il est confirmé.
    val code = remember { account.unconfirmedCode.orEmpty() }
    val scope = rememberCoroutineScope()
    var written by rememberSaveable { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }
    Words(stringResource(R.string.your_id), Modifier.padding(top = 8.dp), Type.strong)
    Marked(account.id, Modifier.padding(vertical = 8.dp))
    Soft(stringResource(R.string.id_use))
    Words(stringResource(R.string.your_code), Modifier.padding(top = 24.dp), Type.strong)
    FlowRow(
        Modifier.padding(vertical = 8.dp),
        Arrangement.spacedBy(10.dp),
        Arrangement.spacedBy(6.dp),
        maxItemsInEachRow = 3,
    ) {
        code.split('-').forEach { Marked(it) }
    }
    Soft(stringResource(R.string.code_use))
    Column(Modifier.padding(top = 12.dp)) {
        CopyButton(
            stringResource(R.string.save_code_to_copy, account.id, code),
            stringResource(R.string.save_code_copy),
            secret = true,
        )
    }
    Words(stringResource(R.string.save_code_warning), Modifier.padding(vertical = 20.dp), Type.strong)
    Check(stringResource(R.string.save_code_confirm), written) { written = it }
    failure?.let { Problem(stringResource(messageFor(it))) }
    PushButton(
        stringResource(R.string.next),
        { scope.launch { failure = session.attempt { confirmCode() } } },
        Modifier.padding(top = 12.dp),
        look = Look.Primary,
        enabled = written,
    )
}

val TextFieldState.said get() = text.toString()

/** Redemande le mot de passe avant une action importante. */
@Composable
private fun PasswordForm(
    session: Session,
    text: String,
    busy: String,
    look: Look = Look.Primary,
    submit: suspend Engine.(String) -> Unit,
    then: () -> Unit,
) {
    Secret()
    val form = rememberForm(session, Asked.Password)
    val password = remember { TextFieldState() }
    val send = { form.submit({ submit(password.said) }, then) }
    Field(
        stringResource(R.string.password), password,
        error = form.errorOf(Entry.Password),
        secret = true,
        type = ContentType.Password,
        onDone = send,
    )
    Submit(session, form, text, busy, look, onClick = send)
}

@Composable
fun RenewCode(session: Session) = Page(stringResource(R.string.renew_title), session::back) {
    Words(stringResource(R.string.renew_intro))
    PasswordForm(
        session, stringResource(R.string.renew_submit), stringResource(R.string.changing),
        submit = { renewRecoveryCode(it) },
        then = session::back,
    )
}

@Composable
fun DeleteAccount(session: Session) = Page(stringResource(R.string.delete_title), session::back) {
    Words(stringResource(R.string.delete_warning))
    PasswordForm(
        session, stringResource(R.string.account_delete), stringResource(R.string.delete_busy), Look.Danger,
        submit = { password -> session.leaving { deleteAccount(password) } },
        then = { session.notice = Notice(R.string.delete_done) },
    )
}
