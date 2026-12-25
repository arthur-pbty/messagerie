package fr.arthurp.messagerie

import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test

/** Pas un essai : photographie chaque écran, pour les regarder. Avec `PICTURES=1 tests.sh PicturesTest`. */
class PicturesTest {
    private val phone = Phone()

    @get:Rule
    val rule = phone.rule

    @Before
    fun onlyWhenAsked() = assumeTrue(InstrumentationRegistry.getArguments().containsKey("pictures"))

    @Test
    fun everyScreen() {
        phone.picture("01-bienvenue")
        phone.tap("Créer un compte")
        phone.sees("Créer ton compte")
        phone.unveil()
        phone.picture("02-creer")
        phone.write("Ton nom", "Léa")
        phone.write("Mot de passe", "court")
        phone.tap("Créer mon compte")
        phone.sees("Il faut 10 caractères")
        phone.picture("03-erreur")
        phone.write("Mot de passe", PASSWORD)
        phone.tap("Créer mon compte")
        phone.sees("Note ton ID")
        phone.unveil()
        phone.picture("04-code")
        phone.tap("J'ai noté mon ID et mon code de secours")
        phone.picture("05-code-bas")
        phone.tap("Continuer")
        phone.sees("Il n'y a encore personne ici.")
        phone.picture("06-vide")
        phone.tap("Ajouter un ami")
        phone.sees("Envoie ce lien")
        phone.picture("07-ajouter")
        val tom = Friend("Tom")
        tom.accept(phone.value("Ton lien"))
        phone.sees("Vous êtes amis.")
        phone.picture("08-amis")
        tom.send("Salut Léa ! Tu viens dimanche ?")
        tom.send("On mange à midi, voilà la recette : https://exemple.fr/tarte")
        phone.sees("On mange à midi")
        phone.write("Ton message", "Oui, avec plaisir. J'apporte le dessert, et peut-être un jeu si les enfants sont là.")
        phone.tap("Envoyer")
        phone.sees("Oui, avec plaisir")
        phone.write("Ton message", "À dimanche")
        phone.picture("09-discussion")
        phone.night(true)
        phone.picture("10-discussion-nuit")
        phone.tap("Fiche")
        phone.sees("Son ID")
        phone.picture("11-fiche-nuit")
        phone.tap("Retour")
        phone.tap("Retour")
        tom.send("Super")
        phone.sees("Super")
        phone.picture("12-liste-nuit")
        phone.night(false)
        phone.picture("13-liste")
        phone.tap("Mon compte")
        phone.sees("Cet appareil")
        phone.picture("14-compte")
        phone.tap("Se déconnecter")
        phone.picture("15-confirmer")
    }
}
