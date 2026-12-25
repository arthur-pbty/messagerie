package fr.arthurp.messagerie

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.insert
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.setValue

/** Un message commencé. */
class Writing(val text: TextFieldState = TextFieldState()) {
    var replyTo by mutableStateOf<String?>(null)

    /** Un message qui ne partira pas rend son texte, devant la suite. */
    fun giveBack(written: String) {
        if (written.isEmpty()) return
        text.edit { insert(0, if (length == 0) written else "$written\n") }
    }

    companion object {
        /** Pour survivre à Android, qui ferme l'app quand il manque de place. */
        val Saver = listSaver(
            save = { listOf(with(TextFieldState.Saver) { save(it.text) }, it.replyTo) },
            restore = { (text, replyTo) ->
                Writing(TextFieldState.Saver.restore(text!!)!!).apply { this.replyTo = replyTo as String? }
            },
        )
    }
}
