# Décisions du morceau 8 : Android, la discussion complète

Ce qui a été choisi en codant, en plus du
[plan](../superpowers/plans/2026-12-25-android-discussion.md), et ce que cela coûte si
c'est une erreur.

## Photos, vidéos et fichiers

- La taille d'une image reçue est lue par le décodeur d'Android lui-même, avant de
  dessiner. Le site, lui, relit les octets à la main. *Coût : rien, c'est plus sûr.*
- Une image reçue de plus de 40 Mio ne se dessine pas, elle s'enregistre. *Coût : un très
  gros GIF ne s'anime pas.*
- Une vidéo s'ouvre en grand, sur tout l'écran, au lieu de se lire dans la bulle. *Coût :
  un toucher de plus pour revenir.*
- « Enregistrer » met les photos et vidéos dans la galerie, le reste dans les
  téléchargements. Avant Android 10, la personne choisit où. *Coût : le fichier enregistré
  n'est plus chiffré ; c'est ce qu'elle demande.*
- Les fichiers choisis mais pas envoyés sont oubliés si Android ferme l'app. Le texte
  commencé, lui, revient. *Coût : les choisir de nouveau.*
- Toucher une bulle ouvre ses actions. On ne sélectionne plus un morceau de texte, on
  copie le message entier. *Coût : couper ce qu'on ne veut pas après avoir collé.*

## Vocaux

- Le vocal est en clair dans le dossier privé de l'app pendant l'enregistrement : Android
  n'écrit ce format que dans un vrai fichier. Il est effacé dès qu'il est chiffré, et à
  l'ouverture suivante si l'app s'est fermée. *Coût : un téléphone saisi déverrouillé à cet
  instant le livre.*
- Quitter l'écran ou l'app arrête l'enregistrement et le garde avec le brouillon. *Coût :
  on ne parle pas écran éteint.*
- Un son continue quand on fait défiler la discussion, et s'arrête quand on la quitte.
  *Coût : rien.*

## Pas essayé

Un vrai téléphone, un vrai micro, Android 8 à 14, TalkBack à l'oreille, une photo HEIC,
les écrans d'Android qui servent à choisir une photo ou un fichier.

## Trouvé par la relecture et corrigé

- Deux envois de fichiers à la suite fermaient l'app.
- Toucher « Envoyer » deux fois pouvait envoyer deux fois. Ce qui était écrit pendant la
  préparation des fichiers se perdait.
- L'écran s'éteignait pendant un vocal, et l'arrêtait.
- Une vidéo ouverte après un vocal restait noire.
- Une erreur d'Android en enregistrant un fichier, ou en le lisant, fermait l'app.
- Un fichier restait, chiffré, quand son message était effacé depuis un autre appareil, ou
  avant d'être reçu en entier. Pareil pour ce qui partait vers un ami retiré.
- Annuler un envoi déjà parti rendait quand même son texte.
- Dix grandes photos se préparaient ensemble et pouvaient remplir la mémoire : deux à la
  fois. Un GIF de plus de 2 millions de pixels ne bouge plus. *Coût : un grand GIF est
  immobile.*

## Petits défauts connus

- Se déconnecter pendant qu'un fichier se prépare peut laisser ce fichier, chiffré,
  jusqu'à la prochaine ouverture de l'app.
- Annuler à l'instant exact où le message part peut arriver trop tard.
