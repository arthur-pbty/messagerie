# Décisions du morceau 13 : Windows, la base

Ce qui a été choisi en codant, en plus du
[plan](../superpowers/plans/2026-12-26-windows-base.md), et ce que cela coûte si c'est
une erreur.

## Moteur

- Le même moteur que l'app Android, compilé depuis Linux. *Coût : une compilation de plus à
  chaque changement du moteur.*
- Il contient tout ce dont il a besoin : un Windows neuf n'a pas les bibliothèques de
  Visual C++, et l'app ne s'y ouvrait pas. *Coût : rien.*
- L'app apporte .NET et les composants de Windows avec elle : rien d'autre à installer.
  *Coût : 190 Mo sur le disque, à réduire avec l'installation.*

## Clé et données

- La clé est scellée par Windows pour ce compte Windows. Un autre compte du même PC ne peut
  pas l'ouvrir. *Coût : un programme malveillant lancé dans la même session le peut, comme
  pour toute app de bureau.*
- Si Windows ne sait plus ouvrir la clé, ou si la base est abîmée, l'app propose d'abord de
  réessayer, puis de tout effacer après confirmation. *Coût : un écran de plus dans un cas
  très rare.*
- La version d'essai prend son serveur et son dossier dans deux variables. L'app finale les
  ignore : ces mots n'y sont même pas. *Coût : rien.*

## Interface

- Les phrases sont dans `Core/Words.cs`, et non dans un fichier `.resw` comme prévu : une
  phrase oubliée ou mal nommée ne compile pas. *Coût : à déplacer si l'app parle un jour une
  autre langue.*
- La liste et la discussion côte à côte à partir de 800 points, au lieu de 720 : en dessous,
  la discussion était trop étroite. *Coût : rien.*
- L'enveloppe et les petits portraits sont dessinés avec les formes de Windows, sans
  bibliothèque de dessin. *Coût : rien.*
- Dans une question, le bouton qui ne fait rien vient en premier et prend le clavier.
  *Coût : une touche de plus pour confirmer.*
- Un message s'affiche tout de suite : Windows le faisait apparaître en fondu, avec un
  retard. *Coût : rien.*
- Avec un thème de contraste, l'app prend les couleurs choisies dans Windows, et un trait
  remplace les fonds qui ne se verraient plus. *Coût : rien.*
- Les pages qu'on lit, comme une fiche ou son compte, s'ouvrent en haut : le clavier part de
  la flèche de retour, pas du premier champ. *Coût : une touche de plus pour l'atteindre.*
- Les écrans qui montrent un mot de passe ou le code de secours sont absents des captures et
  des partages d'écran. *Coût : on ne peut pas photographier son code, il faut le noter.*

## Trouvé en chemin

- Avec une question à l'écran, Échap revenait en arrière derrière elle au lieu de la fermer.
- Construite pour de bon, l'app ne s'ouvrait pas : les outils de Microsoft oubliaient d'y
  mettre ses écrans. `windows/run.sh release` vérifie maintenant qu'elle s'ouvre.
- Le contrôle d'Android refusait un appel réservé aux téléphones récents, ajouté par la
  nouvelle version du générateur de code. Il est débranché.

## Relecture

Quatre défauts corrigés, chacun avec un essai qui échouait avant :

- Une panne passagère, comme un disque plein, menait au bouton « Repartir à neuf », qui
  efface tout pour rien. Il n'apparaît plus que si les données sont vraiment illisibles.
  Android avait le même défaut : corrigé, à publier avec sa prochaine version.
- Si un autre programme tenait le presse-papiers, « Copier » ne faisait rien, sans le dire.
- Fenêtre réduite, un message en attente ne partait plus et rien n'arrivait. L'app reste
  maintenant à l'écoute tant qu'elle est ouverte. *Coût : une connexion de plus pour le
  serveur.*
- Fermer la fenêtre perdait le message commencé, et pouvait couper un envoi ou la création
  d'un compte. Les messages commencés sont gardés, chiffrés, dans la base du moteur. La
  fenêtre disparaît tout de suite, et l'app finit derrière, 15 secondes au plus. *Coût :
  elle reste un instant dans le gestionnaire des tâches.*

À reprendre dans le morceau 14, sans gravité :

- Si le fuseau horaire change pendant que l'app est ouverte, les heures restent celles d'avant.
- Au clavier, déconnecter un appareil fait perdre sa place dans la page.
- Si le contraste élevé est activé pendant que l'app est ouverte, les boutons de la fenêtre
  gardent leur couleur.
- Une adresse que Windows refuserait de transformer en lien ne doit pas gêner la discussion.

## Essayer

- `make windows-test` lance tout. `windows/run.sh screens -class '*FriendsTest'` ne lance
  qu'une série, et ses images vont dans `target/windows/pictures`.
- Pas essayé : un vrai PC, Windows 10, le Narrateur à l'oreille, une vraie mise en veille, un
  écran à 150 % ou deux écrans.
