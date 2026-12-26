# Décisions du morceau 15 : Windows, les appels

Ce qui a été choisi en codant, en plus du
[plan](../superpowers/plans/2026-12-26-windows-appels.md), et ce que cela coûte si
c'est une erreur.

## Le son et l'image

- La page des appels dessine elle-même la doublure de l'ami autour des images. WebView2 ne
  sait pas être transparent dans une app WinUI : il met du blanc. L'app donne les couleurs,
  la page ne connaît toujours ni le compte, ni l'ami. *Coût : le dessin existe deux fois.*
- Cette page est écrite en dernier dans la fenêtre, et dessinée dessous. Un lecteur d'écran
  ne voyait plus rien de ce qui la suivait. *Coût : rien.*
- Elle reste en place, couverte, quand l'appel est replié : cachée, elle s'endormirait.
  *Coût : elle travaille un peu pour rien.*
- Un appel qui n'a pas pu s'ouvrir en 20 secondes échoue. *Coût : sur un PC très lent, il
  faut rappeler.*
- La carte graphique qui redémarre ne coupe pas l'appel, le moteur d'Edge s'en remet seul.
  *Coût : l'image se fige un instant.*

## Les écrans

- Un appel entrant ne prend pas le clavier : une touche déjà en route répondrait. Tab y mène
  en premier, et Échap fait taire la sonnerie sans refuser. *Coût : un geste de plus au
  clavier.*
- Il ferme une question ouverte, comme « Annuler ». Si elle travaille, elle se ferme dès
  qu'elle a fini. *Coût : la question est à reposer.*
- Pendant un appel, on n'enregistre pas de vocal, et l'écran ne s'éteint pas. *Coût : rien.*
- En plus grandes lettres que 130 %, les boutons de l'appel perdent leur mot et gardent leur
  dessin ; le nom complet reste dans l'info-bulle et pour le Narrateur. *Coût : à apprendre
  une fois.*

## Trouvé en chemin

- **Allumer la caméra en cours d'appel aurait échoué chez tout le monde.** Tant qu'une caméra
  n'a pas servi, Windows la liste sans dire laquelle, et la page demandait « celle sans nom ».
  Les essais dans Chrome donnaient toujours un nom ; ils font maintenant comme Windows.
- En très grandes lettres, Windows agrandit aussi la page des appels : l'image de soi aurait
  couvert le nom de l'ami.
- La sonnerie ne se taisait pas avec Échap pendant qu'une question finissait de se fermer.
- Échap pressé à l'instant où une question s'ouvrait se perdait. Il la ferme maintenant. Pendant
  qu'elle est ouverte, Alt + Gauche aussi.
- Un fichier modifié pendant une construction restait à son ancienne version sous Windows, et
  l'essai passait sur du vieux code. `run.sh` l'évite.

## Essais

- Deux apps ouvertes côte à côte s'appellent pour de vrai, avec un son et une image de
  synthèse : audio, visio, micro coupé, autre caméra, appel replié, message pendant l'appel.
  Une « oreille » vérifie que la sonnerie et la voix sortent des haut-parleurs.
- L'app et le site s'appellent d'un ordinateur à l'autre (`windows/run.sh site`).
- Le moteur d'Edge absent, puis arrêté en plein appel : l'app le dit, et l'appel suivant marche.

## Relecture

Un relecteur, rien de critique. Tout ce qu'il a trouvé est corrigé.

- **Un vocal commencé pendant que ça sonne continuait d'enregistrer sous l'appel**, sans que
  rien ne le montre. Répondre l'arrête maintenant, et il reste à envoyer.
- **Un appel pouvait partir sans micro.** Si le moteur d'Edge s'arrêtait en s'ouvrant, puis
  revenait, l'ami entendait sonner et n'aurait rien entendu ensuite. L'appel échoue tout de
  suite, et le suivant marche.
- **L'app aurait pu se fermer** en parlant à ce moteur à l'instant où il s'arrête. L'essai ne
  l'a jamais reproduit, car cela tient à quelques millisecondes : la correction est de prudence.
- Une adresse de relais mal écrite laissait sonner sans fin.
- Pendant un appel replié, on ne lance plus un vocal ni une vidéo : l'ami l'aurait entendu.
- Un vocal commencé juste après un appel était coupé quatre secondes plus tard.
- Un message reçu sous l'écran d'appel se marquait « Lu ». Il l'est en revenant à la
  discussion. *La même chose semble exister sur Android, à vérifier.*
- Un appel ne sonne plus quand la fenêtre est fermée et que l'app finit un envoi.
- Ce qu'une panne laisse sur le disque s'efface à l'ouverture de l'app, et non plus au
  premier appel.
- Un moteur fermé pendant qu'il s'ouvrait restait en mémoire. *Pas essayé : lu dans le code de
  Microsoft.*

## Pas essayé

Une vraie caméra, un vrai micro et un vrai casque, le Narrateur à l'oreille, un vrai PC,
Windows 10, un écran à 150 % ou deux écrans, la vraie veille, deux réseaux différents, et le
son d'un appel dont la fenêtre est réduite.
