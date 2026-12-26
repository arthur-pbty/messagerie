# Décisions du morceau 14 : Windows, la discussion complète

Ce qui a été choisi en codant, en plus du
[plan](../superpowers/plans/2026-12-26-windows-discussion.md), et ce que cela coûte si
c'est une erreur.

## Photos, vidéos et fichiers

- Rien n'est écrit en clair sur le disque. Une photo, une vidéo ou un vocal se lit depuis la
  mémoire ou depuis le fichier chiffré, déchiffré au fur et à mesure. *Coût : rien.*
- « Enregistrer » met le fichier dans Téléchargements, sous un nom que Windows accepte et
  sans jamais remplacer un fichier déjà là. Windows sait qu'il vient d'ailleurs, et prévient
  avant de lancer un programme. *Coût : une question de plus en l'ouvrant.*
- Une image reçue de plus de 24 millions de pixels ne se dessine pas, elle s'enregistre.
  *Coût : une très grande photo ne se voit pas dans l'app.*
- Le moteur sait maintenant arrêter la réception d'un fichier : en C#, une demande commencée
  ne s'annule pas toute seule. *Coût : rien.*
- Fermer l'app pendant qu'un fichier se prépare attend son départ. *Coût : elle reste un
  instant dans le gestionnaire des tâches.*

## Vocaux

- Le micro est lu directement, et non par `MediaCapture` comme prévu. Les outils plus simples
  de Windows ne s'ouvrent pas sur un PC sans haut-parleur, et ne disent rien quand le micro
  est débranché. *Coût : une page de code proche de Windows à entretenir.*
- Le vocal reste en mémoire pendant qu'on parle, 15 minutes au plus. *Coût : si l'app
  s'arrête d'un coup, il est perdu.*
- Il pèse un peu plus lourd que sur Android : c'est le minimum que Windows sache écrire.
  *Coût : 11 Mo pour 15 minutes.*
- Un Windows vendu sans lecteur multimédia (éditions N) ne sait pas l'écrire : l'app le dit.
  *Coût : ces rares personnes installent un complément de Microsoft.*
- Ouvrir la fiche de l'ami ou une autre discussion arrête l'enregistrement et le garde avec
  le brouillon. *Coût : rien.*

## Réglages

- Relu, un choix en cours reste. Raccourcir la durée demande d'abord, la rallonger non.
  *Coût : rien.*
- Après « Appliquer », le clavier va sur la durée choisie, et la page ne bouge pas.
  *Coût : rien.*

## Trouvé en chemin

- Le moteur ne savait garder aucun fichier sous Windows, ni marquer celui qui venait de
  servir. Ses essais sans serveur tournent maintenant sous Windows aussi
  (`make windows-engine-test`).
- La vitesse d'écoute changée sur un vocal ne se voyait pas toujours sur les autres.
- L'enregistrement continuait derrière la fiche de l'ami.

## Relecture

Un relecteur, rien de critique. Tout ce qu'il a trouvé est corrigé, sauf ce qui est plus bas.

- **Un lien mal formé fermait l'app** à chaque ouverture de la discussion :
  `https://exemple.fr/100%` suffisait. Windows refuse ces adresses, elles restent un simple texte.
- Un vocal gardé avec un fichier déposé partait sans se voir : un autre fichier s'affichait
  deux fois.
- Coller un fichier supprimé entre-temps ne disait rien. L'app le dit.
- Une image animée peut annoncer une petite image et un écran immense. Toutes ses tailles
  sont vérifiées avant de la dessiner.
- Sur un Windows sans lecteur multimédia, écouter un vocal ou ouvrir une vidéo aurait fermé
  l'app. *Pas essayé : il faudrait un tel Windows.*
- Deux appareils et les réglages : « Appliquer » relit d'abord la durée, car celle de l'écran
  pouvait être vieille, et l'app effaçait alors des messages sans demander.
  *Coût : une question au serveur de plus.* La même chose existe sur Android, à corriger.
- Le micro ne s'ouvre plus dans une discussion qu'on vient de quitter, et la fenêtre fermée
  le rend tout de suite, même si l'app finit encore un envoi.
- Le clavier n'est plus pris à la liste des discussions quand la page des messages programmés
  change, ni perdu quand un fichier choisi devient prêt.
- Une photo qui n'est pas partie reste ouverte en grand quand un message arrive.

Laissé comme c'est, par choix :

- Échap jette l'enregistrement en cours, sans demander.
- Les fichiers choisis et pas envoyés sont oubliés à la fermeture ; le texte reste.
- Une modification commencée est perdue en changeant de discussion.
- « Fichier » envoie une photo telle quelle, avec le lieu où elle a été prise.
- Si l'ami nous retire à l'instant où un message part, ce message reste en attente. C'est dans
  le moteur, donc pareil sur Android.

## Restes du morceau 13

Faits ici : le fuseau horaire changé en route, le clavier après la déconnexion d'un appareil,
le contraste changé pendant que l'app est ouverte, et l'adresse que Windows refuse.

## Pas essayé

Un vrai micro (celui de la machine d'essai n'entend que du silence), un Windows sans lecteur
multimédia, un vrai PC, Windows 10, le Narrateur à l'oreille, la vraie veille, un écran à
150 % ou deux écrans, et le retour du réseau pendant l'envoi d'une photo.
