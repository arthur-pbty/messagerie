package fr.arthurp.messagerie

import fr.arthurp.messagerie.engine.State
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

class FriendsTest {
    private val phone = Phone()

    @get:Rule
    val rule = phone.rule

    private fun addedBy(name: String) = phone.addedBy(name)

    @Test
    fun addsAFriendAndTalks() {
        phone.signUp("Léa")
        val tom = addedBy("Tom")
        phone.write("Ton message", "Coucou !")
        phone.tap("Envoyer")
        phone.sees("Coucou !")
        tom.receives("Coucou !")
        tom.send("Salut, regarde https://exemple.fr/a")
        phone.sees("Salut, regarde https://exemple.fr/a")

        phone.tap("Retour")
        phone.sees("Discussions")
        tom.send("Tu es là ?")
        phone.sees("Tu es là ?")
        phone.seesNamed("1 message non lu")
        phone.tapText("Tom")
        phone.sees("Coucou !")
        phone.until("lu") { phone.session.conversations.single().unread == 0u }

        phone.tap("Fiche")
        phone.sees(tom.id)
        phone.write("Surnom", "Tomtom")
        phone.tap("Enregistrer")
        phone.sees("Son nom")
        phone.tap("Retirer Tomtom")
        phone.sees("Retirer Tomtom\u00A0?")
        phone.tapInDialog("Retirer")
        phone.sees("Il n'y a encore personne ici.")
    }

    @Test
    fun aLinkOpenedBeforeHavingAnAccount() {
        val tom = Friend("Tom")
        phone.start(tom.link())
        phone.sees("Tom t'invite à discuter.")
        phone.sees("Crée ton compte et vous serez amis.")
        // Fermée avant d'avoir créé le compte : l'invitation est toujours là.
        phone.start()
        phone.sees("Tom t'invite à discuter.")
        phone.signUp("Léa")
        phone.sees("Vous êtes amis. Écris le premier message.")
    }

    @Test
    fun aLinkIsAcceptedOrRefused() {
        phone.signUp("Léa")
        val tom = Friend("Tom")
        val link = tom.link()
        phone.follow(link)
        phone.sees("Tom t'invite à discuter.")
        phone.tap("Refuser")
        phone.sees("Il n'y a encore personne ici.")
        phone.follow(link)
        phone.tap("Accepter")
        phone.sees("Vous êtes amis. Écris le premier message.")
        phone.follow(link)
        phone.sees("Le lien n'a pas pu s'ouvrir")
        phone.tap("Continuer")
        phone.sees("Vous êtes amis. Écris le premier message.")
    }

    @Test
    fun olderMessagesArriveAndTheBottomStays() {
        phone.signUp("Léa")
        val tom = addedBy("Tom")
        // Moins que ce que le serveur accepte d'un coup, plus que deux pages.
        for (number in 1..90) tom.send("message $number")
        phone.sees("message 90")
        phone.scrollUpTo("Messages", "message 1")
        tom.send("Encore un")
        phone.tap("Nouveau message")
        phone.sees("Encore un")

        // Rouverte, elle est toujours au bas de la discussion.
        phone.start()
        phone.tapText("Tom")
        phone.sees("Encore un")
        assertEquals(1, phone.session.conversations.size)
    }

    @Test
    fun aMessageIsReadOnlyWhenSeen() {
        phone.signUp("Léa")
        val tom = addedBy("Tom")
        tom.send("Un")
        phone.sees("Un")
        phone.write("Ton message", "Deux")
        phone.tap("Envoyer")
        tom.receives("Deux")
        phone.write("Ton message", "Commencé")
        phone.night(true)
        phone.tap("Fiche")
        phone.sees("Son ID")
        phone.tap("Retour")
        phone.tap("Retour")
        // Pendant que la discussion quitte encore l'écran.
        tom.send("Trop tard ?")
        phone.sees("Trop tard ?")
        Thread.sleep(1_500)
        phone.seesNamed("1 message non lu")
        phone.night(false)

        phone.tapText("Tom")
        phone.until("lu") { phone.session.conversations.single().unread == 0u }
        phone.leave()
        for (number in 1..30) tom.send("absent $number")
        tom.until { it.conversations.single().last?.state == State.SENT }
        phone.comeBack()
        phone.sees("absent 30")
        phone.until("lu") { phone.session.conversations.single().unread == 0u }
    }

    @Test
    fun aMessageWrittenOfflineLeavesWithTheNetwork() {
        phone.signUp("Léa")
        val tom = addedBy("Tom")
        phone.offline {
            phone.sees("Pas de connexion")
            phone.write("Ton message", "Dans le métro")
            phone.tap("Envoyer")
            phone.sees("Dans le métro")
            // Fermée avant d'avoir retrouvé le réseau.
            phone.start()
            phone.tapText("Tom")
            phone.sees("Dans le métro")
        }
        tom.receives("Dans le métro")
        phone.seesNot("Pas de connexion")
    }

    @Test
    fun aKilledAppComesBackToTheSamePlace() {
        phone.signUp("Léa")
        addedBy("Tom")
        phone.write("Ton message", "Commencé")
        phone.offline {
            phone.killed()
            phone.sees("Commencé")
            phone.sees("Tom")
        }
        phone.tap("Envoyer")
        phone.until("parti") { phone.session.conversations.single().last?.seq != null }

        // L'écran d'un lien ne prend pas un ancien ami pour un nouveau.
        phone.tap("Retour")
        phone.tap("Ajouter un ami")
        phone.sees("Envoie ce lien à une seule personne.")
        phone.killed()
        phone.sees("Envoie ce lien à une seule personne.")
        Thread.sleep(1_000)
        phone.sees("Envoie ce lien à une seule personne.")
        val ana = Friend("Ana")
        ana.accept(phone.value("Ton lien"))
        phone.sees("Vous êtes amis. Écris le premier message.")
        phone.sees("Ana")
    }

    @Test
    fun aTooLongMessageComesBack() {
        phone.signUp("Léa")
        addedBy("Tom")
        phone.write("Ton message", "a".repeat(20_000))
        phone.tap("Envoyer")
        phone.until("revenu") { phone.value("Ton message").length == 20_000 }
    }

    @Test
    fun largeLettersHideNothing() {
        phone.signUp("Léa")
        addedBy("Tom")
        phone.withLargeLetters {
            phone.write("Ton message", "Une phrase un peu longue, pour voir si tout tient.")
            phone.tapWithinScreen("Envoyer")
            phone.sees("Une phrase un peu longue")
            phone.tapWithinScreen("Fiche")
            phone.sees("Son ID")
        }
    }

    @Test
    fun aVeryLongNameHidesNothing() {
        phone.signUp("Léa")
        // Le plus long qu'on puisse avoir.
        addedBy("Maximilien-Alexandre de La Rochefoucauld")
        phone.withLargeLetters {
            phone.picture("nom-long-grand")
            phone.write("Ton message", "Une phrase un peu longue, pour voir si tout tient.")
            phone.tapWithinScreen("Envoyer")
            phone.picture("nom-long-clavier")
            phone.isWithinScreen("Une phrase un peu longue, pour voir si tout tient.")
            phone.tapWithinScreen("Fiche")
            phone.sees("Son ID")
        }
    }
}
