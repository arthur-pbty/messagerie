# Décisions du morceau 18 : Linux, la discussion complète

Ce qui a été choisi en codant, en plus du
[plan](../superpowers/plans/2026-12-26-linux-discussion.md), et ce que cela coûte si c'est
une erreur.

## Repoussé

- Les vocaux et les vidéos passent au morceau 19, avec les appels : ils ont besoin des mêmes
  paquets de GStreamer, absents de ce PC. *Coût : d'ici là, l'app Linux les enregistre dans les
  téléchargements, mais ne les lit pas, et une vidéo envoyée part comme un simple fichier.*

## Photos et fichiers

- Les photos sont lues par des bibliothèques en Rust, et non par celles du système : une image
  piégée ne peut que faire échouer sa propre lecture. *Coût : une app un peu plus lourde.*
- Le système ne lit que les photos que la personne choisit elle-même, quand l'app ne connaît pas
  leur format (celles des iPhone). Jamais une photo reçue. *Coût : rien.*
- Une photo que rien ne sait lire part telle quelle, avec le lieu où elle a été prise ; l'app le
  dit avant l'envoi. C'est pareil sous Windows.
- Les photos loin de ce qu'on voit rendent leur mémoire ; les 24 dernières restent prêtes.
  *Coût : une photo peut être floue un court instant en remontant loin.*
- Une image collée avec du texte est laissée de côté : c'est le dessin d'un tableau ou d'une page.
- Un fichier va dans « Téléchargements », sans jamais remplacer l'ancien ni pouvoir être lancé, et
  l'app ne l'ouvre pas.

## Interface

- La fenêtre accepte tout de suite une taille plus petite que ce que montre son écran, qui se
  range ensuite. *Coût : rien.*
- La souris des essais est branchée au bureau par le protocole de wlroots : celle de `swaymsg`
  n'est pas annoncée aux fenêtres.

## Relecture

Une relecture, sans défaut critique. Corrigés :

- **Un fichier d'un téléphone ou d'un partage réseau figeait la fenêtre** pendant sa copie : il s'ouvre à part.
- **Une photo sans la bonne fin à son nom gardait son lieu sans avertir.** Ce qu'en dit le système compte aussi. Un `.dng` part tel quel, avec l'avertissement : ce qui s'y lit n'est souvent qu'une vignette.
- **Une photo d'imprimerie devenait presque noire** : ses encres étaient appliquées à une image déjà en rouge, vert et bleu.
- « Programmer » retenait la discussion en mémoire ; une page fermée pouvait retirer les fichiers de la même discussion rouverte ; deux clics sur « Appliquer » posaient deux fois la question.

Laissés, et à reprendre avec Windows, qui fait pareil : une modification commencée est abandonnée sans question quand on joint un fichier ou qu'on répond ; elle est perdue si elle échoue après la fermeture de la discussion ; une réaction réussie efface la phrase d'un envoi raté. Laissé aussi : une citation introuvable hors réseau ne dit rien.
