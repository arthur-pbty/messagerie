# Décisions du morceau 11 : connecter un appareil par QR code

Ce qui a été choisi en codant, en plus du
[plan](../superpowers/plans/2026-12-25-android-qr.md), et ce que cela coûte si c'est une
erreur.

## Entrer

- Le nouvel appareil, site ou Android, montre un QR code. Un téléphone Android déjà
  connecté le lit et le fait entrer : ni ID ni mot de passe à taper sur le nouveau.
- Le code porte une clé neuve : seul l'appareil qui l'affiche ouvre ce que le téléphone lui
  envoie, et le serveur n'y lit rien. Il dure 5 minutes et sert une fois. *Coût : un
  redémarrage du serveur annule les codes affichés.*
- Le téléphone demande le mot de passe. Prêté déverrouillé, il ne suffit donc pas pour
  ajouter un appareil. *Coût : un mot de passe à taper, une fois.*
- Seul Android lit ces codes, pas le site : le lecteur l'alourdirait pour tout le monde.
  *Coût : sans téléphone Android, il reste l'ID et le mot de passe.*

## Lire

- Le lecteur, `rqrr`, est dans le moteur commun aux apps : rien ne passe par Google, et
  l'iPhone aura le même. *Coût : peut-être moins bon que celui de Google sur un code abîmé.*
- Après une lecture, la caméra s'en va pour de bon : revenir en arrière ramène au compte.
  Sinon elle relirait le même code aussitôt. *Coût : une touche de plus pour recommencer.*
- Le lien d'un ami, lu ici, ouvre son invitation. *Coût : rien.*
- Un appel passe avant : la caméra se ferme dès qu'il sonne. *Coût : rien.*

## Limites connues

- Quelqu'un peut envoyer l'image de son propre code et demander de le scanner : il entrerait
  dans le compte. Le nom affiché ne prouve rien, il le choisit. D'où l'avertissement en gras
  juste avant le mot de passe.
- Quelqu'un qui voit le code affiché peut faire entrer l'appareil dans son compte à lui. Le
  nom du compte ouvert se lit dans « Mon compte ».
- Un appareil accueilli qui ne vient jamais au bout reste dans la liste. On peut l'enlever.
- Si la réponse du serveur se perd juste après l'accueil, le téléphone annonce une panne de
  réseau alors que l'appareil est entré. Il est dans la liste.

## Essayer

L'émulateur met une image devant la caméra de derrière (`-camera-back imagefile:…`) et la
relit à chaque ouverture : l'essai complet y met le vrai code du site. Il n'en montre que la
partie gauche, au milieu de la hauteur.

## Pas essayé

De vrais téléphones, un code penché, loin, ou sur un écran sale, une tablette sans caméra de
derrière.

## Trouvé par la relecture et corrigé

- Demander deux fois de suite si l'on était accueilli déconnectait l'appareil qui venait
  d'entrer.
- Accueilli dans les dernières secondes, un appareil en veille ne pouvait plus entrer, alors
  que le téléphone annonçait un succès.
- Fermer la caméra pendant qu'elle s'ouvrait pouvait figer l'écran ; en panne, elle pouvait
  se rallumer derrière le message.
- L'écran s'éteignait pendant que le code était affiché.
- L'avertissement disait « cet appareil », qui pouvait se lire comme le téléphone lui-même.
  Il nomme maintenant le nouveau.

Le lecteur a reçu près de 13 000 images tordues ou abîmées sans planter.

## Un défaut plus ancien, trouvé par un essai qui échouait parfois

Pendant qu'une longue demande était en cours, un message reçu faisait sortir l'app de son
attente, et elle se mettait en file derrière la demande avant d'écouter à nouveau : un appel
arrivé là pouvait ne sonner que 30 secondes plus tard, sur le site comme dans l'app. L'écoute
coupe maintenant une demande de plus de 2 secondes, qui est refaite ensuite, et l'app relit
les discussions en écoutant déjà la suite. *Coût : sur un réseau très lent, une page de
messages peut être demandée deux fois quand un message arrive.*

## Pas expliqué

Sur une trentaine de séries d'essais du noyau côté site, `pictures.test.ts` a échoué deux
fois parce que l'onglet ne s'était pas ouvert en 30 secondes, toujours juste après une
reconstruction. Impossible à reproduire ensuite. *Coût si c'est l'app et non l'essai : une
page à recharger.*

L'aperçu blanc d'une vidéo, noté ici d'abord, était un vrai défaut du site : une vidéo sur
cent. Corrigé dans le morceau 12.
