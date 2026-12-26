# Décisions du morceau 17 : Linux, la base

Ce qui a été choisi en codant, en plus du
[plan](../superpowers/plans/2026-12-26-linux-base.md), et ce que cela coûte si c'est
une erreur.

## Moteur et données

- L'app est écrite en Rust et appelle le moteur directement, sans couche entre les deux.
  *Coût : les écrans ne resservent pas ailleurs.*
- Une empreinte de la clé est gardée à côté des données. Avec une autre clé, le moteur
  croirait les données vides : l'app le voit et le dit, sans rien effacer. *Coût : rien.*
- Sans trousseau, la clé est un fichier que seul ce compte peut lire. *Coût : qui copie tout
  le dossier de la personne peut lire ses messages.*

## Interface

- Les messages sont une simple colonne, et non une liste qui recycle ses lignes : la place
  reste exacte quand une page arrive au-dessus. *Coût : à revoir si on remonte des milliers
  de messages d'un coup.*
- Le défilement suit le clavier sans glisser. L'animation de GTK perdait la place quand une
  page arrivait. *Coût : rien.*
- La liste et la discussion côte à côte à partir de 800 points, comme sous Windows.
- Échap, Alt+Gauche et le bouton « précédent » de la souris reviennent en arrière.
- Un mot trop long est coupé sans tiret : le tiret passerait pour une lettre. *Coût : rien.*
- Un message n'est lu que si la fenêtre est devant. Derrière, l'app reste à l'écoute.

## Trouvé en chemin

- Le moteur ne sait qu'il est hors ligne qu'au premier échange raté : « Pas de connexion »
  peut tarder d'une vingtaine de secondes si on n'écrit rien. C'est pareil sous Android et Windows.
- « Écrit… » peut rester 6 secondes de trop sous Windows. À corriger avec sa prochaine
  version.

## Essayer

- `make linux-test` lance tout. Les images vont dans `target/tmp/desk`.
- Pas essayé : Orca à l'oreille, une vraie mise en veille, GNOME, KDE, et les versions de
  GTK de Debian 13.
