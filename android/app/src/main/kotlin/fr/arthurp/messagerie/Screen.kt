package fr.arthurp.messagerie

import java.io.Serializable

/** Un écran, et ce qu'il montre. Android le garde quand il ferme l'app pour faire de la place. */
sealed interface Screen : Serializable {
    /** Ceux qui n'existent qu'avec cette discussion. */
    sealed interface OfFriend : Screen {
        val id: String
    }

    enum class Plain : Screen {
        Welcome, SignUp, Login, Arrival, Recover, Invited, Conversations, AddFriend, Account, Scan, RenewCode,
        DeleteAccount,
    }

    data class Conversation(override val id: String) : OfFriend

    data class Scheduled(override val id: String) : OfFriend

    data class Friend(override val id: String) : OfFriend

    /** Un appareil dont la caméra a lu le code, et qui veut entrer dans ce compte. */
    data class NewDevice(val code: String) : Screen

    /** Fermée par Android, l'app ne peut plus lire ce qu'on lui prêtait : `given` ne se garde pas. */
    class Share(@Transient val given: Shared?) : Screen

    companion object {
        val Welcome = Plain.Welcome
        val SignUp = Plain.SignUp
        val Login = Plain.Login
        val Arrival = Plain.Arrival
        val Recover = Plain.Recover
        val Invited = Plain.Invited
        val Conversations = Plain.Conversations
        val AddFriend = Plain.AddFriend
        val Account = Plain.Account
        val Scan = Plain.Scan
        val RenewCode = Plain.RenewCode
        val DeleteAccount = Plain.DeleteAccount
    }
}
