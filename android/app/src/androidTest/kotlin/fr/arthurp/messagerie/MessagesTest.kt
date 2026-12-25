package fr.arthurp.messagerie

import fr.arthurp.messagerie.engine.Settings
import fr.arthurp.messagerie.engine.What
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** Ce qu'on fait d'un message, une fois envoyé ou avant. */
class MessagesTest {
    private val phone = Phone()

    @get:Rule
    val rule = phone.rule

    @Test
    fun answersAndFollowsAQuote() {
        val tom = phone.with("Tom")
        val first = tom.send("On mange où ?")
        phone.open("Tom", "On mange où ?")
        phone.tap("Répondre")
        phone.sees("Réponse à Tom")
        phone.write("Ton message", "Chez moi")
        phone.tap("Envoyer")
        tom.receives("Chez moi")
        assertEquals(first.id, tom.message("Chez moi").replyTo)
        phone.seesNot("Réponse à Tom")
        phone.seesNamed("En réponse à Tom\u00A0: On mange où ?")

        // La citation mène loin en arrière, au-delà d'une page.
        for (number in 1..70) tom.send("message $number")
        tom.send("Tu te souviens ?", replyTo = first.id)
        phone.sees("message 70")
        phone.start()
        phone.tapText("Tom")
        phone.sees("Tu te souviens ?")
        phone.tap("En réponse à Tom\u00A0: On mange où ?")
        phone.open("Tom", "On mange où ?")
        phone.sees("Répondre")
    }

    @Test
    fun reactsEditsAndDeletes() {
        val tom = phone.with("Tom")
        phone.says("Bonjuor")
        phone.open("Toi", "Bonjuor")
        phone.tap("Modifier")
        phone.sees("Modifier ton message")
        phone.write("Ton message", "Bonjour")
        phone.tap("Enregistrer")
        tom.sees(What.Edited("Bonjour"))
        phone.sees("modifié")
        phone.seesNot("Modifier ton message")

        val sent = tom.send("Salut")
        phone.open("Tom", "Salut")
        phone.tap("❤️")
        tom.sees(What.Reaction("❤️"))
        tom.does { react(it, sent.id, "❤️") }
        phone.tap("❤️\u00A0: Tom et toi")
        tom.sees(What.Reaction(null))
        phone.seesNamed("❤️\u00A0: Tom")
        phone.open("Tom", "Salut")
        phone.tap("Autre emoji")
        phone.write("Un emoji de ton clavier", "🦊")
        // L'écran n'avance que si on le regarde.
        phone.seesNamed("🦊\u00A0: toi")
        tom.sees(What.Reaction("🦊"))

        phone.open("Toi", "Bonjour")
        phone.tap("Supprimer")
        phone.sees("Supprimer ce message")
        phone.tap("Pour tous")
        tom.sees(What.Deleted)
        phone.sees("Message supprimé")
        phone.open("Tom", "Salut")
        phone.tap("Supprimer")
        phone.tap("Pour moi")
        phone.seesNot("Salut")
        assertTrue(tom.messages().any { it.text == "Salut" })
    }

    @Test
    fun aBegunMessageWaitsWhileAnotherChanges() {
        phone.with("Tom")
        phone.says("Un")
        phone.write("Ton message", "Commencé")
        phone.open("Toi", "Un")
        phone.tap("Modifier")
        assertEquals("Un", phone.value("Ton message"))
        phone.tap("Ne plus modifier")
        assertEquals("Commencé", phone.value("Ton message"))
        // Sans réseau, le changement attend sans se défaire.
        phone.offline {
            phone.sees("Pas de connexion")
            phone.open("Toi", "Un")
            phone.tap("👍")
            phone.seesNamed("👍\u00A0: toi")
        }
    }

    @Test
    fun aMessageIsScheduled() {
        val tom = phone.with("Tom")
        phone.tap("Joindre")
        phone.tap("Programmer")
        phone.sees("Écris d'abord ton message.")
        phone.write("Ton message", "Bon anniversaire")
        phone.tap("Joindre")
        phone.tap("Programmer")
        phone.tap(phone.string(suggestions(java.time.ZonedDateTime.now()).last().first))
        phone.tapStarting("Programmer pour")
        phone.tap("1 message programmé")
        phone.sees("Bon anniversaire")
        phone.tap("Modifier")
        phone.write("Message", "Joyeux anniversaire")
        phone.tapStarting("Programmer pour")
        phone.sees("Joyeux anniversaire")
        phone.sees("Partira")
        phone.tap("Envoyer maintenant")
        tom.receives("Joyeux anniversaire")
        phone.sees("Envoyé.")
        phone.sees("Aucun message programmé.")
        phone.tap("Retour")
        phone.sees("Joyeux anniversaire")
        phone.seesNot("message programmé")
    }

    @Test
    fun aScheduledMessageIsRemoved() {
        val tom = phone.with("Tom")
        phone.write("Ton message", "Finalement non")
        phone.tap("Joindre")
        phone.tap("Programmer")
        phone.tapStarting("Programmer pour")
        phone.tap("1 message programmé")
        phone.tap("Supprimer")
        phone.sees("Il ne partira pas.")
        phone.tapInDialog("Supprimer")
        phone.sees("Aucun message programmé.")
        assertTrue(tom.messages().isEmpty())
    }

    @Test
    fun messagesVanishAndSettingsStay() {
        val tom = phone.with("Tom")
        phone.tap("Fiche")
        phone.tap("1\u00A0heure")
        phone.tap("Appliquer")
        phone.tap("Retour")
        phone.sees("Messages effacés 1\u00A0heure après lecture")
        phone.says("Courte vie")
        assertEquals(3_600u, tom.message("Courte vie").lasts)
        phone.sees(", éphémère")

        phone.tap("Retour")
        phone.tap("Mon compte")
        phone.tap("Montrer quand je lis et quand j'écris")
        phone.tap("7\u00A0jours")
        phone.tap("Appliquer")
        phone.sees("Garder tes messages 7\u00A0jours seulement")
        phone.tap("Effacer les anciens")
        phone.sees("C'est fait.")
        phone.sees("Tes photos et fichiers prennent 0\u00A0octet sur")
        phone.until("réglages") { phone.does { settings() } == Settings(false, 7u * 86_400u) }
    }
}
