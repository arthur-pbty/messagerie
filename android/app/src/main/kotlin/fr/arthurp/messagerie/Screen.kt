package fr.arthurp.messagerie

import java.io.Serializable

/** Un écran, et ce qu'il montre. Android le garde quand il ferme l'app pour faire de la place. */
sealed interface Screen : Serializable {
    /** Ceux qui n'existent qu'avec cette discussion. */
    sealed interface OfFriend : Screen {
        val id: String
    }

    enum class Plain : Screen {
        Welcome, SignUp, Login, Recover, Invited, Conversations, AddFriend, Account, RenewCode, DeleteAccount,
    }

    data class Conversation(override val id: String) : OfFriend

    data class Scheduled(override val id: String) : OfFriend

    data class Friend(override val id: String) : OfFriend

    companion object {
        val Welcome = Plain.Welcome
        val SignUp = Plain.SignUp
        val Login = Plain.Login
        val Recover = Plain.Recover
        val Invited = Plain.Invited
        val Conversations = Plain.Conversations
        val AddFriend = Plain.AddFriend
        val Account = Plain.Account
        val RenewCode = Plain.RenewCode
        val DeleteAccount = Plain.DeleteAccount
    }
}
