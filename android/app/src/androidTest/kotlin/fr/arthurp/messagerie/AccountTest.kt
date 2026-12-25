package fr.arthurp.messagerie

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

class AccountTest {
    private val phone = Phone()

    @get:Rule
    val rule = phone.rule

    @Test
    fun opensOnTheWelcome() {
        phone.sees("Parle à tes proches, et à eux seuls")
        phone.sees("Créer un compte")
    }

    @Test
    fun theCodeStaysUntilItIsWrittenDown() {
        phone.tap("Créer un compte")
        phone.write("Ton nom", "Léa")
        phone.write("Mot de passe", "court")
        phone.tap("Créer mon compte")
        phone.sees("Il faut 10 caractères au moins. Quelques mots à la suite suffisent.")
        phone.write("Mot de passe", PASSWORD)
        phone.tap("Créer mon compte")
        phone.sees("Note ton ID et ton code de secours")
        val account = phone.session.account!!

        // Fermée par Android avant qu'il soit noté.
        phone.start()
        phone.sees("Note ton ID et ton code de secours")
        phone.sees(account.id)
        account.unconfirmedCode!!.split('-').forEach(phone::sees)
        assertFalse(phone.isEnabled("Continuer"))
        phone.tap("J'ai noté mon ID et mon code de secours")
        phone.tap("Continuer")
        phone.sees("Il n'y a encore personne ici.")

        phone.start()
        phone.sees("Il n'y a encore personne ici.")
        assertEquals(account.id, phone.session.account!!.id)
    }

    @Test
    fun leavesAndComesBack() {
        val id = phone.signUp("Léa")
        phone.openAccount()
        phone.tap("Se déconnecter")
        phone.sees("Pour revenir, il te faudra ton ID, $id, et ton mot de passe.")
        phone.tap("Rester connecté")
        phone.tap("Se déconnecter")
        phone.tapInDialog("Se déconnecter")

        phone.tap("J'ai déjà un compte")
        phone.write("Ton ID", id.lowercase())
        phone.write("Mot de passe", "pas le bon du tout")
        phone.tap("Se connecter")
        phone.sees("ID ou mot de passe incorrect.")
        phone.write("Mot de passe", PASSWORD)
        phone.tap("Se connecter")
        phone.sees("Il n'y a encore personne ici.")
    }

    @Test
    fun aForgottenPasswordAndTheEnd() {
        phone.tap("Créer un compte")
        phone.write("Ton nom", "Léa")
        phone.write("Mot de passe", PASSWORD)
        phone.tap("Créer mon compte")
        phone.sees("Note ton ID et ton code de secours")
        val code = phone.session.account!!.unconfirmedCode!!
        phone.tap("J'ai noté mon ID et mon code de secours")
        phone.tap("Continuer")

        phone.openAccount()
        phone.tap("Changer de mot de passe")
        phone.write("Ton code de secours", code.lowercase())
        phone.write("Nouveau mot de passe", "quatre grands choux rouges")
        phone.tap("Changer mon mot de passe")
        phone.sees("Ton mot de passe est changé")

        phone.seesAccount()
        phone.tap("Refaire mon code de secours")
        phone.write("Mot de passe", "quatre grands choux rouges")
        phone.tap("Faire un nouveau code")
        phone.sees("Note ton ID et ton code de secours")
        assertTrue(phone.session.account!!.unconfirmedCode != code)
        phone.tap("J'ai noté mon ID et mon code de secours")
        phone.tap("Continuer")

        phone.seesAccount()
        phone.tap("Supprimer mon compte")
        phone.write("Mot de passe", PASSWORD)
        phone.tap("Supprimer mon compte")
        phone.sees("Mot de passe incorrect.")
        phone.write("Mot de passe", "quatre grands choux rouges")
        phone.tap("Supprimer mon compte")
        phone.sees("Ton compte est supprimé.")
        phone.sees("Parle à tes proches, et à eux seuls")
    }

    @Test
    fun aBrokenPhoneStartsOver() {
        val id = phone.signUp("Léa")
        phone.close()
        phone.spoil()
        phone.start()
        phone.sees("L'app n'a pas pu démarrer")
        phone.tap("Réessayer")
        phone.tap("Repartir à neuf")
        phone.tapInDialog("Tout effacer")
        phone.tap("J'ai déjà un compte")
        phone.write("Ton ID", id)
        phone.write("Mot de passe", PASSWORD)
        phone.tap("Se connecter")
        phone.sees("Il n'y a encore personne ici.")
    }

    @Test
    fun secretsAreHiddenFromScreenshots() {
        phone.sees("Parle à tes proches")
        assertFalse(phone.isSecret())
        phone.tap("Créer un compte")
        phone.sees("Créer ton compte")
        assertTrue(phone.isSecret())
        phone.write("Ton nom", "Léa")
        phone.write("Mot de passe", PASSWORD)
        phone.tap("Créer mon compte")
        phone.sees("Note ton ID et ton code de secours")
        phone.until("capture interdite") { phone.isSecret() }
        phone.tap("J'ai noté mon ID et mon code de secours")
        phone.tap("Continuer")
        phone.sees("Il n'y a encore personne ici.")
        phone.until("capture permise") { !phone.isSecret() }
    }
}
