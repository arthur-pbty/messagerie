package fr.arthurp.messagerie

import android.app.Instrumentation
import android.content.Intent
import androidx.test.platform.app.InstrumentationRegistry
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

    /** Plus de place, par exemple : tout effacer n'y changerait rien. */
    @Test
    fun aPassingFailureErasesNothing() {
        phone.signUp("Léa")
        phone.close()
        // Le moteur d'avant finit de fermer sa base.
        Thread.sleep(1_500)
        phone.blocked {
            phone.start()
            repeat(3) {
                phone.sees("L'app n'a pas pu démarrer")
                phone.until("la panne") { phone.session.stage == Session.Stage.Unavailable }
                assertFalse(phone.session.stuck)
                phone.tap("Réessayer")
            }
            phone.until("la panne") { phone.session.stage == Session.Stage.Unavailable }
            assertFalse(phone.session.stuck)
        }
        phone.tap("Réessayer")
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

    @Test
    fun a_newer_version_is_offered_and_opens_in_the_browser() {
        phone.onMain { phone.session.newest = BuildConfig.VERSION_CODE + 1 }
        phone.tap("Créer un compte")
        phone.write("Ton nom", "Léa")
        phone.write("Mot de passe", PASSWORD)
        phone.tap("Créer mon compte")
        // Rien ne détourne du code de secours.
        phone.sees("Note ton ID et ton code de secours")
        phone.seesNot("Une nouvelle version de l'app est prête.")
        phone.tap("J'ai noté mon ID et mon code de secours")
        phone.tap("Continuer")
        phone.sees("Une nouvelle version de l'app est prête.")
        phone.onMain { phone.session.newest = BuildConfig.VERSION_CODE }
        phone.seesNot("Une nouvelle version de l'app est prête.")
        phone.onMain { phone.session.newest = BuildConfig.VERSION_CODE + 1 }
        phone.sees("Une nouvelle version de l'app est prête.")
        val tools = InstrumentationRegistry.getInstrumentation()
        var asked: Intent? = null
        val browser = object : Instrumentation.ActivityMonitor() {
            override fun onStartActivity(intent: Intent) =
                Instrumentation.ActivityResult(0, null).takeIf { intent.action == Intent.ACTION_VIEW }?.also { asked = intent }
        }
        tools.addMonitor(browser)
        try {
            phone.tap("Télécharger")
            phone.until("navigateur") { asked?.dataString == "https://messagerie.arthurp.fr/android/messagerie.apk" }
        } finally {
            tools.removeMonitor(browser)
        }
        // Elle ne gêne pas ailleurs.
        phone.tap("Ajouter un ami")
        phone.seesNot("Une nouvelle version de l'app est prête.")
    }
}
