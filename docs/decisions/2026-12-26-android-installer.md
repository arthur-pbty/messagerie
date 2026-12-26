# Décisions du morceau 12 : l'app Android, prête à installer

Ce qui a été choisi en codant, en plus du
[plan](../superpowers/plans/2026-12-25-android-installer.md), et ce que cela coûte si c'est
une erreur.

## Photos, vidéos et partage

- La photo est prise par l'app photo du téléphone, pas par la nôtre : elle est meilleure et
  la personne la connaît. Elle ne va pas dans la galerie. *Coût : une photo prise ici ne se
  retrouve que dans la discussion.*
- L'original reste dans l'app, à l'abri des autres, jusqu'à ce qu'il parte ou que la
  personne le retire : si Android ferme l'app, il revient. Trop lourd ou illisible, il
  attend qu'elle l'enregistre dans son téléphone ou qu'elle le retire. *Coût : jusque-là, il
  n'est protégé que par le verrouillage du téléphone, pas par notre chiffrement.*
- « Partager » vers Messagerie demande à quel ami, puis met les fichiers dans sa discussion
  sans les envoyer. *Coût : une touche de plus.*
- D'une autre app, seules les adresses `content://` qui ne sont pas les nôtres sont lues :
  sinon une app pourrait nous faire envoyer nos propres fichiers. *Coût : une très vieille
  app qui donne un chemin ne partage rien.*

## L'app finale

- Elle contient de quoi marcher sur tous les téléphones ARM, et pèse 22 Mo au lieu de 69.
  *Coût : pas d'app sur les rares Chromebooks à processeur Intel, qui ont le site.*
- Un essai de bout en bout passe une soirée avec le site, sur l'app raccourcie comme celle
  qu'on installe. Seuls changent le processeur, le nom et le serveur. *Coût : deux minutes de
  plus dans la suite.*

## Installer et mettre à jour

- L'app se télécharge depuis le site, pas depuis un magasin : ni compte, ni examen, ni nom
  d'ami donné à Google. *Coût : voir « Limites connues ».*
- Le site ne la propose qu'à un téléphone Android, et seulement si elle est là. *Coût : un
  navigateur réglé sur « version pour ordinateur » ne la voit pas.*
- `/android/version.txt` contient un nombre, et rien d'autre. Le plan disait `version.json` :
  il n'y a qu'une chose à dire. *Coût : rien.*
- Ce nombre est celui des changements enregistrés dans Git : impossible d'oublier de
  l'augmenter. *Coût : réécrire l'historique le ferait baisser, et Android refuserait la mise
  à jour. `make android-publish` refuse un dossier modifié ou un historique incomplet.*
- L'app le regarde une fois par jour, à l'ouverture, et le dit en haut de la liste des
  discussions. Elle ne télécharge et n'installe rien elle-même : il lui faudrait le droit
  d'installer des apps. *Coût : la personne doit ouvrir le fichier.*
- Le bandeau attend que le code de secours soit noté. *Coût : rien.*

## Trouvé en chemin

- Sur le site, une vidéo sur cent partait avec un aperçu tout blanc : le navigateur se dit
  prêt un peu avant d'avoir l'image. Il attend maintenant l'image elle-même.
- Plusieurs messages reçus app fermée : si elle devait relire la discussion entière, comme
  pour les tout premiers d'un ami, elle n'annonçait que le dernier. Elle les annonce tous.
  Un message arrivé pendant qu'elle comptait les non lus pouvait même ne jamais être annoncé.
- Google dit parfois morte une adresse de réveil qu'il vient de donner, puis elle marche
  quelques secondes plus tard. Le serveur l'oubliait au premier refus, et l'appareil restait
  muet jusqu'à la prochaine ouverture de l'app. Il réessaie maintenant quatre fois en
  quarante-six secondes. *Coût : quatre envois inutiles vers une adresse vraiment morte.*
- La relecture a trouvé huit défauts, tous corrigés : trois importants (une vidéo trop lourde
  était perdue, une photo prise plus tôt aussi si Android fermait l'app, et des fichiers
  fabriqués étaient entrés dans Git) et cinq mineurs.

## Limites connues

- Une app ne peut pas vérifier que la mise à jour vient bien de nous, mais Android si : il
  refuse un fichier signé par une autre clé. À la première installation, en revanche, tout
  repose sur le site.
- Google vérifie l'identité des développeurs d'apps installées hors de son magasin : dans
  quatre pays depuis septembre 2026, partout « en 2027 », sans date pour la France. Une app
  inconnue de Google demandera alors un réglage de plus et un temps d'attente. Google
  annonce un compte gratuit, sans pièce d'identité, limité à 20 appareils : c'est à Arthur
  de choisir. [La page de Google](https://developer.android.com/developer-verification).
- Sans sa clé de signature, l'app installée ne peut plus être mise à jour.

## Essayer

- `make android-test` lance tout, et `android/tests.sh site` seulement l'app et le site
  ensemble.
- Pas essayé : de vrais téléphones, un processeur ARM de 32 bits, Android 8 à 14.

## Pas expliqué

Une fois sur six, à la fin d'une suite où d'autres essais avaient échoué, le téléphone n'a
pas ouvert le lien d'ami en une minute, et l'appel n'a donc pas sonné. Pas revenu depuis,
même avec un ordinateur surchargé. L'essai dit maintenant ce que montrait le téléphone.
