# Décisions du morceau 9 : Android, les appels

Ce qui a été choisi en codant, en plus du
[plan](../superpowers/plans/2026-12-25-android-appels.md), et ce que cela coûte si
c'est une erreur.

## Le déroulement

- Le déroulement d'un appel (sonner, répondre, raccrocher, reprendre après une coupure)
  est écrit une fois, dans le moteur commun aux apps installées. Le site garde le sien.
  *Coût : une règle changée se change à deux endroits.*
- Un appelant à qui l'autre app dit « raccroché » avant la connexion lit « L'appel n'a pas
  pu passer », et non « Appel terminé ». *Coût : rien.*

## Le son et l'image

- La bibliothèque d'appels est le WebRTC de Google, compilé par `webrtc-sdk` : Google ne
  publie plus la sienne. *Coût : on dépend d'eux pour les correctifs de sécurité ; il faut
  suivre leurs versions.*
- Le micro s'ouvre avec la liaison, pas à la sonnerie, et se ferme vraiment quand on le
  coupe. *Coût : un micro déjà pris ne se découvre qu'au début de la conversation.*
- Écouteur pour un appel, haut-parleur pour une visio, casque dès qu'il y en a un. Allumer
  la caméra passe au haut-parleur. *Coût : un toucher sur « Son fort » pour changer.*
- L'écran s'éteint contre l'oreille, et reste allumé sinon. *Coût : de la batterie.*

## Autour

- L'app demande le micro et la caméra au premier appel, et en même temps le droit de
  montrer l'appel à côté de l'heure. Refusé, l'appel marche quand même. *Coût : une
  question de plus.*
- L'app ne sonne que si elle est ouverte. App fermée : au morceau 10, avec les
  notifications. *Coût : d'ici là, on manque des appels.*
- « Retour » pendant un appel le réduit à une ligne ; pendant la sonnerie, il ne fait rien.
  *Coût : il faut toucher « Refuser ».*

## Pas essayé

Un vrai téléphone, un vrai micro, un casque Bluetooth, l'écran contre l'oreille, un appel
ordinaire qui arrive pendant le nôtre, un changement de réseau en marchant, Android 8 à 14,
TalkBack à l'oreille.
