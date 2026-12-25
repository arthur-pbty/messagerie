# Décisions du morceau 7 : Android, la base

Ce qui a été choisi en codant, en plus du
[plan](../superpowers/plans/2026-12-25-android-base.md), et ce que cela coûte si c'est
une erreur.

## Sans réseau

- L'appareil garde la liste des amis et les 60 derniers messages de chaque discussion,
  chiffrés. Avant, l'app rouverte dans le métro disait « personne ici ». *Coût : qui
  ouvre un téléphone déverrouillé les lit sans réseau ; il les lisait déjà avec.*
- Un message éphémère n'est jamais gardé : personne ne l'effacerait à temps si l'app
  reste fermée. *Coût : il manque à l'écran jusqu'au retour du réseau.*
- Un message supprimé ailleurs disparaît de l'appareil à la prochaine connexion.
  *Coût : un téléphone resté éteint le garde jusque-là.*
- Le site garde la même chose, puisque le noyau est commun, mais ne s'en sert pas encore.
  *Coût : rien.*

## Moteur

- `hyper` à la place de `reqwest`, prévu au plan : c'est ce que `reqwest` contient, sans
  le reste. *Coût : quelques lignes de plus.*
- Les données sont scellées une par une dans SQLite. *Coût : le nom des lignes, donc les
  numéros de discussion, reste lisible dans le fichier.*
- Un travail commencé va au bout même si l'écran qui l'a demandé se ferme. *Coût : rien.*

## Clé du téléphone

- L'app ne repart à neuf toute seule que si la clé est vraiment perdue. Une panne de la
  puce affiche « Réessayer ». Si ça dure, la personne peut tout effacer elle-même, après
  confirmation. *Coût : un écran de plus dans un cas très rare.*

## Interface

- Les composants de base de Compose, sans Material : l'app ressemble au site. *Coût :
  boutons et champs sont à nous, à entretenir.*
- Le clavier traite le code de secours comme un mot de passe visible : il ne l'apprend
  pas. *Coût : pas de correction automatique.*
- TalkBack lit le message qui arrive dans la discussion ouverte. *Coût : rien.*

## Essais

- Un serveur neuf par part d'essais, car il refuse plus de vingt inscriptions de la même
  adresse. *Coût : rien.*
- Essayé sur un téléphone virtuel, Android 15. Pas encore : un vrai téléphone, Android 8
  à 14, TalkBack à l'oreille, une panne réelle de la puce.
