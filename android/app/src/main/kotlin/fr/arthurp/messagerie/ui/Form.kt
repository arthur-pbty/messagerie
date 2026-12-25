package fr.arthurp.messagerie.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicSecureTextField
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.KeyboardActionHandler
import androidx.compose.foundation.text.input.TextFieldDecorator
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import fr.arthurp.messagerie.Asked
import fr.arthurp.messagerie.R
import fr.arthurp.messagerie.Session
import fr.arthurp.messagerie.engine.Engine
import fr.arthurp.messagerie.messageFor
import kotlinx.coroutines.launch

enum class Entry { Name, Id, Code, Password }

/** Un formulaire : ce qu'il demande, et ce qui n'allait pas la dernière fois. */
class FormState(private val session: Session, private val asked: Asked) {
    private var code by mutableStateOf<String?>(null)

    private val entry: Entry?
        get() = code?.let {
            when {
                it == "invalid_credentials" && asked == Asked.Password -> Entry.Password
                it == "invalid_name" -> Entry.Name
                it == "invalid_account_id" -> Entry.Id
                it == "invalid_recovery_code" -> Entry.Code
                it.startsWith("password_") -> Entry.Password
                else -> null
            }
        }

    fun errorOf(entry: Entry): Int? = code?.takeIf { entry == this.entry }?.let { messageFor(it, asked) }

    /** Une erreur qui ne vient d'aucun champ en particulier. */
    val failure: Int? get() = code?.takeIf { entry == null }?.let { messageFor(it, asked) }

    /** Continue même si l'écran disparaît : un compte créé doit s'ouvrir. */
    fun submit(work: suspend Engine.() -> Unit, then: () -> Unit = {}) {
        if (session.busy) return
        code = null
        session.notice = null
        session.scope.launch {
            code = session.submit(work)
            if (code == null) then()
        }
    }
}

@Composable
fun rememberForm(session: Session, asked: Asked = Asked.Other) = remember { FormState(session, asked) }

@Composable
fun Submit(
    session: Session,
    form: FormState,
    text: String,
    busy: String,
    look: Look = Look.Primary,
    small: Boolean = false,
    onClick: () -> Unit,
) {
    form.failure?.let { Problem(stringResource(it), Modifier.padding(bottom = 16.dp)) }
    PushButton(if (session.busy) busy else text, onClick, look = look, small = small)
}

@Composable
fun Field(
    label: String,
    state: TextFieldState,
    hint: String? = null,
    error: Int? = null,
    /** Mot de passe : caché, avec un bouton pour le relire. */
    secret: Boolean = false,
    /** Visible, mais le clavier ne doit pas le retenir. */
    private: Boolean = false,
    readOnly: Boolean = false,
    capitals: Boolean = false,
    type: ContentType? = null,
    /** Le clavier s'ouvre dessus. */
    focused: Boolean = false,
    /** Au-delà, il défile. Une seule : la touche du clavier ne va pas à la ligne. */
    lines: Int = 1,
    /** Le dernier champ : la touche du clavier envoie. */
    onDone: (() -> Unit)? = null,
) {
    val colors = colors
    var visible by remember { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    val interactions = remember { MutableInteractionSource() }
    val here by interactions.collectIsFocusedAsState()
    LaunchedEffect(error) { if (error != null || focused) focus.requestFocus() }
    val problem = error?.let { stringResource(it) }

    Column(Modifier.padding(vertical = 12.dp)) {
        // Le champ porte déjà son nom.
        Words(label, Modifier.clearAndSetSemantics {}, Type.strong)
        if (hint != null) Soft(hint)
        Row(
            Modifier.padding(top = 6.dp).fillMaxWidth()
                .background(if (readOnly) colors.gum else Color.Transparent, RoundedCornerShape(Corner))
                .border(
                    if (here) 3.dp else 2.dp,
                    when {
                        problem != null -> colors.red
                        here -> colors.action
                        readOnly -> Color.Transparent
                        else -> colors.line
                    },
                    RoundedCornerShape(Corner),
                ),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val shape = Modifier.weight(1f).focusRequester(focus).semantics {
                contentDescription = label
                if (type != null) contentType = type
                if (problem != null) error(problem)
            }
            val style = Type.body.copy(color = colors.ink)
            val options = KeyboardOptions(
                capitalization = when {
                    capitals -> KeyboardCapitalization.Characters
                    lines > 1 -> KeyboardCapitalization.Sentences
                    else -> KeyboardCapitalization.Words
                },
                autoCorrectEnabled = lines > 1,
                // Le clavier ne doit apprendre ni un mot de passe, ni un code de secours.
                keyboardType = if (secret || private) KeyboardType.Password else KeyboardType.Text,
                imeAction = when {
                    lines > 1 -> ImeAction.Default
                    onDone == null -> ImeAction.Next
                    else -> ImeAction.Done
                },
            )
            val action = KeyboardActionHandler { usual ->
                usual()
                onDone?.invoke()
            }
            val decorator = TextFieldDecorator { Box(Modifier.padding(13.dp, 12.dp)) { it() } }
            if (secret) {
                BasicSecureTextField(
                    state, shape,
                    textStyle = style,
                    keyboardOptions = options.copy(capitalization = KeyboardCapitalization.None),
                    onKeyboardAction = action,
                    interactionSource = interactions,
                    cursorBrush = SolidColor(colors.action),
                    decorator = decorator,
                    textObfuscationMode =
                        if (visible) TextObfuscationMode.Visible else TextObfuscationMode.RevealLastTyped,
                )
            } else {
                BasicTextField(
                    state, shape,
                    readOnly = readOnly,
                    textStyle = style,
                    keyboardOptions = options,
                    onKeyboardAction = action,
                    lineLimits =
                        if (lines > 1) TextFieldLineLimits.MultiLine(maxHeightInLines = lines)
                        else TextFieldLineLimits.SingleLine,
                    interactionSource = interactions,
                    cursorBrush = SolidColor(colors.action),
                    decorator = decorator,
                )
            }
            if (secret) {
                val name = stringResource(if (visible) R.string.password_hide_name else R.string.password_show_name)
                Box(
                    Modifier.heightIn(min = 48.dp).clickable(role = Role.Button) { visible = !visible }
                        .padding(horizontal = 14.dp).semantics(mergeDescendants = true) {},
                    contentAlignment = Alignment.Center,
                ) {
                    Words(
                        stringResource(if (visible) R.string.password_hide else R.string.password_show),
                        Modifier.clearAndSetSemantics { contentDescription = name },
                        color = colors.action,
                    )
                }
            }
        }
        if (problem != null) Problem(problem, Modifier.padding(top = 6.dp))
    }
}
