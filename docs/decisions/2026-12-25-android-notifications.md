# Décisions du morceau 10 : Android, prévenir et sonner app fermée

Ce qui a été choisi en codant, en plus du
[plan](../superpowers/plans/2026-12-25-android-notifications.md), et ce que cela coûte si
c'est une erreur.

## Être réveillé

- L'app s'abonne chez Google comme le ferait un navigateur, avec la clé de notre serveur :
  ni compte Firebase, ni bibliothèque de Google. *Coût : cette façon de faire n'est pas
  documentée pour les apps ; si Google la ferme, il faudra Firebase.*
- Google apprend l'heure de chaque réveil, et s'il presse. Un message ou un appel presse ;
  un message lu ailleurs, modifié ou effacé ne presse pas. *Coût : Google distingue ces
  deux cas, sans savoir lequel ni de qui.*
- Les réveils ne se remplacent plus l'un l'autre chez Google : il n'en laissait alors
  passer que vingt d'affilée, puis un toutes les trois minutes, et des appels ne sonnaient
  pas. *Coût : un téléphone resté éteint reçoit plusieurs réveils d'un coup.*
- Chaque accord crée un abonnement neuf. *Coût : rien.*
- Sans les services de Google, l'app le dit et ne prévient pas. *Coût : ces téléphones-là
  n'ont les messages qu'en ouvrant l'app.*

## Prévenir

- La notification dit qui écrit et quoi. Écran verrouillé, elle suit le réglage d'Android :
  qui cache ses notifications sensibles lit « Nouveau message ». *Coût : par défaut, le
  texte se lit sans déverrouiller.*
- Réveillée sans réseau, l'app dit « Nouveau message », sans plus. *Coût : parfois une
  annonce pour un message déjà lu ailleurs.*
- Un message lu, modifié ou effacé ailleurs corrige la notification, avec un peu de retard
  si le téléphone dort. *Coût : un réveil de plus, donc un peu de batterie.*
- Un message éphémère reste annoncé jusqu'à ce qu'il soit lu : son temps ne commence qu'à
  la lecture. *Coût : son texte reste visible dans la notification d'ici là.*

## Sonner

- Téléphone verrouillé, on voit qui appelle, on répond et on parle ; voir la discussion
  demande le code. *Coût : le nom de l'appelant se lit sans déverrouiller.*
- L'app demande le micro en même temps que les notifications : sinon, il faudrait taper son
  code pour répondre au premier appel. *Coût : une question de plus, plus tôt.*
- Une app rangée pendant la sonnerie continue de sonner, avec de quoi répondre à côté de
  l'heure. Les touches de volume la font taire. *Coût : rien.*
- Si Android refuse de laisser l'app sonner normalement, une simple notification la
  remplace, retirée au bout de 46 secondes. *Coût : un appel moins visible.*

## Limites connues

- Un téléphone déconnecté à distance garde ses notifications déjà affichées jusqu'à ce
  qu'on ouvre l'app : son abonnement est parti avec lui.
- Une session retirée pendant que l'app est fermée ne prévient plus, sans le dire.

## Pas essayé

Un vrai téléphone, Android 8 à 14, un fabricant qui ferme les apps pour la batterie,
« Ne pas déranger », un appel ordinaire en même temps, le plein écran refusé.

## Trouvé par la relecture et corrigé

- Un message non lu n'était pas annoncé si le dernier de la discussion était de soi, ou
  effacé.
- Une notification restait telle quelle quand son message était lu, modifié ou effacé.
- Un message éphémère sonnait de nouveau à chaque réveil, et disparaissait avant d'être lu.
- L'accord de la personne passait au compte suivant.
- Une sonnerie pouvait ne jamais s'arrêter si Android refusait le service.
- « Nouveau message » s'ajoutait à la vraie notification sur un réseau lent.
- « Activé » s'affichait même quand l'abonnement avait échoué.
- Un appel pouvait ne pas sonner sur un réseau lent.
- L'app comptait mal le temps qu'Android lui laisse à son démarrage.
