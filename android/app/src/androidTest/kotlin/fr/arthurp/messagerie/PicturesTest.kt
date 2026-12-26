package fr.arthurp.messagerie

import androidx.test.platform.app.InstrumentationRegistry
import fr.arthurp.messagerie.engine.FileKind
import fr.arthurp.messagerie.engine.ImageFormat
import fr.arthurp.messagerie.engine.Stage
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
        phone.openAccount()
        phone.picture("14-compte")
        phone.tap("Se déconnecter")
        phone.picture("15-confirmer")
    }

    @Test
    fun everyScreenOfADiscussion() {
        val tom = phone.with("Tom")
        val first = tom.send("Salut Léa ! Tu viens dimanche ?")
        phone.says("Oui, avec plaisir")
        tom.does { react(it, tom.message("Oui, avec plaisir").id, "❤️") }
        val sea = phone.asset("mer.jpg")
        val drawn = android.graphics.BitmapFactory.decodeByteArray(sea, 0, sea.size)
        tom.sendFile("photo.jpg", FileKind.Image(ImageFormat.JPEG, 1_200u, 900u, drawn.preview()), sea, "La vue de chez nous")
        phone.until("la photo") { phone.session.pictures.size() > 0 }
        tom.sendFile("Recette de la tarte aux pommes de mamie.pdf", FileKind.Other, ByteArray(230_000))
        tom.sendFile("vocal.m4a", FileKind.Voice(42u, List(BARS) { 40 + (it * 67) % 200 }), phone.asset("film.mp4"))
        phone.sees("0:42")
        phone.picture("20-fichiers")
        phone.night(true)
        phone.picture("21-fichiers-nuit")
        phone.night(false)
        phone.tap("Tom\u00A0: Photo")
        phone.sees("Fermer")
        phone.picture("22-photo")
        phone.tap("Fermer")
        tom.sendFile("film.mp4", FileKind.Video(160u, 120u, drawn.preview()), phone.asset("film.mp4"))
        phone.tap("Tom\u00A0: Vidéo")
        phone.until("la vidéo") { (phone.session.sound?.position ?: 0f) > 0.5f }
        phone.tap("Pause")
        phone.picture("23-video")
        phone.tap("Fermer")
        tom.send("C'est au bout du chemin", replyTo = first.id)
        phone.sees("C'est au bout du chemin")
        phone.open("Tom", "C'est au bout du chemin")
        phone.picture("24-actions")
        phone.tap("Répondre")
        phone.choose(phone.fileOf("mer.jpg", sea))
        phone.choose(phone.fileOf("liste des courses.txt", ByteArray(1_300)), asIs = true)
        phone.write("Ton message", "On arrive à midi")
        phone.picture("25-ecrire")
        phone.withLargeLetters { phone.picture("26-ecrire-grand") }
        phone.tap("Joindre")
        phone.picture("27-joindre")
        phone.tap("Programmer")
        phone.sees("Programmer pour")
        phone.picture("28-programmer")
        phone.tapStarting("Programmer pour")
        phone.tapStarting("3 messages programmés")
        phone.sees("On arrive à midi")
        phone.picture("29-programmes")
        phone.tap("Retour")
        phone.says("À dimanche")
        phone.open("Toi", "À dimanche")
        phone.tap("Supprimer")
        phone.picture("30-supprimer")
        phone.tapInDialog("Annuler")
        InstrumentationRegistry.getInstrumentation().uiAutomation
            .grantRuntimePermission(app.packageName, android.Manifest.permission.RECORD_AUDIO)
        phone.tap("Message vocal")
        phone.until("deux secondes") { phone.shown("Enregistrement") == "0:02" }
        phone.picture("31-enregistrer")
        phone.tap("Annuler")
        phone.tap("Fiche")
        phone.sees("Messages éphémères")
        phone.picture("32-fiche")
        phone.tap("Retour")
        phone.tap("Retour")
        phone.openAccount()
        phone.tap("1\u00A0jour")
        phone.picture("33-reglages")
    }

    @Test
    fun everyCall() {
        val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
        listOf(android.Manifest.permission.RECORD_AUDIO, android.Manifest.permission.CAMERA, android.Manifest.permission.POST_NOTIFICATIONS)
            .forEach { automation.grantRuntimePermission(app.packageName, it) }
        val tom = phone.with("Tom")
        tom.does { call(it, true) }
        phone.sees("Tom t'appelle en visio")
        phone.picture("40-sonne")
        phone.withLargeLetters { phone.picture("41-sonne-grand") }
        phone.tap("Refuser")
        phone.sees("Visio refusée")
        tom.does { dismissCall() }
        phone.picture("42-lignes")
        phone.tap("Appeler")
        phone.sees("Appel…")
        phone.picture("43-appel")
        tom.untilCall("la sonnerie") { it?.stage == Stage.RINGING }
        tom.does { answerCall(false) }
        phone.sees("0:0")
        phone.tap("Couper le micro")
        phone.picture("44-parole")
        phone.night(true)
        phone.picture("45-parole-nuit")
        phone.night(false)
        phone.withLargeLetters { phone.picture("46-parole-grand") }
        phone.tap("Revenir à la discussion")
        phone.sees("Revenir")
        phone.picture("47-barre")
        phone.tap("Revenir")
        phone.tap("Allumer la caméra")
        tom.does { toggleCamera() }
        phone.seesNamed("Image de Tom")
        phone.seesNamed("Ton image")
        Thread.sleep(2_000)
        phone.picture("48-visio")
        phone.activity { it.requestedOrientation = android.content.pm.ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE }
        Thread.sleep(2_000)
        phone.picture("49-visio-couche")
        phone.activity { it.requestedOrientation = android.content.pm.ActivityInfo.SCREEN_ORIENTATION_PORTRAIT }
        Thread.sleep(1_000)
        tom.does { hangUp() }
        phone.sees("Appel terminé")
        phone.picture("50-fin")
    }

    @Test
    fun attachingAndSharing() {
        phone.with("Tom")
        phone.tap("Joindre")
        phone.sees("Prendre une photo")
        phone.picture("60-joindre")
        phone.tap("Fichier")
        phone.shell("input keyevent KEYCODE_BACK")
        val link = android.content.Intent(android.content.Intent.ACTION_SEND).setType("text/plain")
            .putExtra(android.content.Intent.EXTRA_TEXT, "https://exemple.fr/tarte")
        phone.share(link)
        phone.sees("À qui l'envoyer")
        phone.picture("61-partager")
        phone.night(true)
        phone.picture("62-partager-nuit")
        phone.night(false)
        phone.tapText("Tom")
        phone.seesNamed("Ton message")
        phone.picture("63-partage-pret")
    }
}
