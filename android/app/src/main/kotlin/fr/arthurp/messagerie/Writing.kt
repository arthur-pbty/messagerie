package fr.arthurp.messagerie

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.insert
import androidx.compose.foundation.text.input.placeCursorAtEnd
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.setValue

/** Un message commencé. */
class Writing(val text: TextFieldState = TextFieldState()) {
    var replyTo by mutableStateOf<String?>(null)

    /** Les fichiers à envoyer. Fermée, l'app les oublie, sauf ce qu'elle a pris elle-même. */
    var chosen by mutableStateOf<List<Chosen>>(emptyList())

    /** Ce qui avait été pris avant que l'app se ferme est revenu. */
    var recovered = false

    /** Ses fichiers se préparent, puis partent : pas deux fois, même en changeant d'écran. */
    var leaving by mutableStateOf(false)

    /** Rien d'écrit ni de choisi. */
    val isEmpty: Boolean get() = text.text.isBlank() && chosen.isEmpty()

    /** Un message qui ne partira pas rend son texte, devant la suite. */
    fun giveBack(written: String) {
        if (written.isEmpty()) return
        text.edit { insert(0, if (length == 0) written else "$written\n") }
    }

    /** À la suite de ce qui était écrit. */
    fun follow(more: String) {
        if (more.isBlank()) return
        text.edit {
            append(if (length == 0) more else "\n$more")
            placeCursorAtEnd()
        }
    }

    companion object {
        /**
         * Pour survivre à Android, qui ferme l'app quand il manque de place. `here` : celui
         * que l'app a encore, s'il y en a un.
         */
        fun saver(here: Writing?) = listSaver(
            save = { listOf(with(TextFieldState.Saver) { save(it.text) }, it.replyTo) },
            restore = { (text, replyTo) ->
                here ?: Writing(TextFieldState.Saver.restore(text!!)!!).apply { this.replyTo = replyTo as String? }
            },
        )
    }
}
