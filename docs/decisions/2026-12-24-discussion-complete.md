# Choix faits en codant la discussion complète

Tout ce que Claude a décidé seul pendant ce morceau, sans que ce soit dans le
plan. Chaque ligne donne la raison, puis ce que ça coûte si le choix est mauvais.

## Messages

- Un message supprimé pour tous avant d'être lu ne compte plus comme non lu : il
  n'y a plus rien à lire. *Coût : le compteur ne dit pas qu'un message a disparu.*
- On peut effacer pour soi la ligne « Message supprimé ». *Coût : rien.*
- Une réaction, une modification ou une suppression refusée est défaite, au lieu de
  rester affichée. *Coût : elle disparaît, avec « Vous n'êtes plus amis ».*
- On ne peut agir que sur un message déjà parti. *Coût : attendre l'envoi pour
  corriger.*
- Au clavier, la discussion est un seul arrêt de Tab, puis les flèches vont d'un
  message à l'autre. *Coût : à découvrir.*
- Relire une discussion garde à l'écran tout ce qui y était. *Coût : quelques
  demandes de plus.*

## Photos et fichiers

- Deux envois et deux réceptions à la fois, pour qu'un gros fichier n'empêche pas
  une photo de s'afficher. *Coût : rien.*
- Plusieurs fichiers partent dans l'ordre, mais un message écrit ensuite passe
  devant. *Coût : l'ordre peut surprendre sur un réseau lent.*
- Une photo ne se charge que lorsqu'elle est à l'écran, pour économiser le forfait.
  *Coût : un instant de flou en remontant.*
- Une image animée en WebP ou PNG devient fixe ; un GIF reste animé. *Coût :
  l'envoyer comme fichier la garde intacte.*
- Un envoi refusé garde son texte et son fichier, avec « Réessayer » et « Effacer ».
  *Coût : rien.*
- Changer d'écran n'arrête pas un envoi. *Coût : rien.*
- Une panne du serveur pendant un envoi est réessayée pendant 18 secondes. *Coût :
  une vraie panne se dit plus tard.*
- Un envoi en cours est effacé dès qu'on n'est plus amis. *Coût : à renvoyer si on
  le redevient.*
- Un fichier introuvable donne toujours la même réponse : le serveur ne dit pas s'il
  a existé. *Coût : rien.*
- Le premier chargement peut aller jusqu'à 800 Ko au lieu de 700. *Coût : environ
  0,1 seconde, la toute première fois, sur une connexion lente.*

## Vocaux

- Moins d'une demi-seconde, ou un vocal vide, ne part pas. *Coût : rien.*
- La vitesse choisie vaut pour tous les vocaux, jusqu'à la fermeture de la page.
  *Coût : rien.*
- Un seul son à la fois, vidéos comprises. *Coût : rien.*
- Un vocal annoncé à plus d'une heure est montré comme un fichier. *Coût : rien,
  l'app s'arrête à 15 minutes.*
- Le format d'un son ou d'une vidéo est lu dans son contenu, pas dans ce que l'autre
  annonce. *Coût : un format inconnu est à enregistrer pour l'ouvrir.*

## Messages programmés

- Toute heure à venir est acceptée, sans le minimum d'une minute du plan. *Coût :
  rien.*
- Entre minuit et 5 heures, l'app propose « Ce matin » au lieu de « Demain », qui
  serait ambigu. Le lundi, elle propose « Lundi prochain ». *Coût : un texte.*
- La liste montre aussi, sans réseau, ceux qui attendent sur l'appareil. *Coût :
  rien.*
- Un vocal ne se programme pas. *Coût : à ajouter si quelqu'un le demande.*
- Le 101e est refusé avant l'envoi, avec une phrase claire. *Coût : si deux appareils
  écrivent en même temps, le refus se voit dans la liste, sans la raison.*
- Changer un message qui vient de partir dit « Il vient de partir. », ou « Il a été
  supprimé depuis un autre appareil. » selon le cas. *Coût : rien.*
- Le serveur retient 183 jours le numéro d'un message annulé, sinon un appareil qui
  n'a pas reçu la réponse pourrait le faire partir quand même. *Coût : quelques
  octets.*

## Vérifié sur le site construit

- 500 messages, dont 100 photos d'environ 1,6 Mo : la discussion s'ouvre en 0,1
  seconde sur l'ordinateur d'Arthur, même sur un appareil qui vient de se connecter.
- Les textes, noms, emojis, noms de fichiers et mots de passe n'apparaissent en clair
  ni dans la base, ni dans ce qui passe sur le réseau, ni sur le disque du
  navigateur. Le journal du serveur ne contient ni compte, ni jeton.

## Pas encore essayé

- Safari et Firefox : ils ne sont pas installés ici. Tout a été essayé dans Chrome.
- Un vrai micro : les essais utilisent celui, simulé, de Chrome.

## Petits défauts connus

- Le serveur accepte 100 écritures d'affilée par compte, puis une par seconde. Une
  photo en compte deux : après 50 photos de suite, l'envoi ralentit, et l'app parle
  de connexion.
- La base ne rétrécit pas quand on efface des photos : la place libérée resservira.
- Un message programmé refusé parce qu'il y en a déjà 100, puis renvoyé sans avoir
  fait de place, donne une phrase générale.
- Une fois, un essai du navigateur (« account survives a reload ») a dépassé 60
  secondes. Il a ensuite réussi 60 fois sur 60. La cause n'est pas connue.
