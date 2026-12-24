# Choix faits en codant les amis et les messages

Tout ce que Claude a décidé seul pendant ce morceau, sans que ce soit dans le
plan. Chaque ligne donne la raison, puis ce que ça coûte si le choix est mauvais.

## Ce que les gens voient

- Un message s'affiche dès qu'on l'envoie. S'il ne peut pas partir tel quel, le
  texte revient dans le champ. Tant qu'il n'est pas enregistré sur l'appareil,
  l'app écrit « Enregistrement… » et ne promet rien. *Coût : quelques lignes à
  retirer.*
- Ce qu'on a commencé à écrire est gardé par discussion, en mémoire seulement, et
  oublié quand on quitte le compte. *Coût : perdu si on recharge la page.*
- Sur ordinateur, on peut écrire dès l'ouverture d'une discussion. Sur téléphone,
  il faut toucher le champ, sinon le clavier cacherait les messages. *Coût : une
  ligne à changer.*
- « Pas de connexion » et « Partira dès que la connexion revient » n'apparaissent
  qu'après une seconde, pour ne pas clignoter. *Coût : une durée à changer.*
- « Pas de connexion » s'affiche aussi quand c'est le serveur qui est en panne :
  pour la personne, l'effet est le même. *Coût : un texte à préciser.*
- Une discussion ouverte sans réseau se remplit seule quand il revient. *Coût :
  rien.*
- L'heure n'est écrite que sous le dernier message d'une suite, du même auteur et
  à moins de 5 minutes d'écart. *Coût : une durée à changer.*
- Sur un grand écran, la fiche d'un ami s'ouvre à la place de la discussion, et la
  liste reste à gauche. *Coût : de la mise en page.*
- Un lien expiré, chez celui qui l'a créé, propose d'en créer un autre. *Coût :
  rien.*
- Au lancement, une invitation encore valable s'affiche à nouveau. *Coût : un écran
  de plus, pendant 10 minutes au plus.*
- Une invitation n'est acceptée toute seule que par quelqu'un qui vient d'ouvrir
  son compte pour ça. *Coût : un clic de plus dans les autres cas.*
- Le code de vérification a la même forme sur tous les écrans, pour se comparer
  côte à côte. *Coût : rien.*
- Quelqu'un qui retrouve un ancien ami garde la fiche et le surnom d'avant. *Coût :
  si on pouvait un jour changer de nom, l'ancien resterait affiché.*
- Dans une discussion reprise après avoir été retiré, on ne voit pas ce qui a été
  dit sans soi. *Coût : rien.*

## Ne rien perdre

- Une panne de lecture du disque est une erreur, pas une app neuve : sinon
  l'enregistrement suivant effacerait le compte. *Coût : un cas de plus à gérer
  dans chaque app.*
- Un téléphone plein laisse lire son compte. *Coût : rien.*
- Un vieil onglet laisse la place à une version plus récente de l'app. *Coût :
  rien, il le dit.*
- Un message que l'appareil ne sait pas déchiffrer le fait repartir avec des clés
  neuves : après le retour d'une sauvegarde du serveur, c'est le seul moyen sûr.
  *Coût : un échange de plus.*
- Si la réponse à « Supprimer mon compte » se perd, l'app le garde affiché jusqu'à
  la preuve qu'il n'existe plus. *Coût : quelques secondes d'incertitude.*
- Disque plein : le code de secours n'est pas changé, car le doute doit être noté
  avant. *Coût : il faut faire de la place d'abord.*
- Une récupération commencée avec l'ancien code ne peut plus finir une fois le
  nouveau choisi. *Coût : une récupération à recommencer.*
- Un lien ouvert reste gardé quand l'appareil est déconnecté depuis un autre, mais
  pas avec « Se déconnecter ». *Coût : le nom de l'inviteur reste sur l'appareil
  jusqu'à la prochaine ouverture.*
- Ce qui se fait sans réseau, comme écrire un message ou ouvrir l'app, n'attend
  pas plus de 0,3 seconde derrière une demande qui traîne : elle est coupée, puis
  refaite. Sinon, un message affiché pouvait attendre 30 secondes avant d'être
  enregistré, et se perdre avec la page. *Coût : sur un réseau lent, des demandes
  faites deux fois.*
- Ce qui change un compte, un lien ou un ami n'est jamais coupé : le refaire plus
  tard ne donnerait pas le même résultat. *Coût : un message écrit à ce moment-là
  attend, et l'écran dit « Enregistrement… ».*
- Une app restée ouverte pendant qu'on remet une sauvegarde sur le serveur relit
  toute sa liste. *Coût : la même relecture à chaque redémarrage du serveur.*
- Un message n'est compté comme lu qu'une fois arrivé sur l'appareil. *Coût :
  rien.*

## Un ami ou un serveur malveillant

- Une discussion en panne n'arrête pas les autres : elle a un nouvel essai avec la
  nouveauté suivante. *Coût : après une panne passagère, ses messages peuvent
  attendre 25 secondes de plus.*
- Un ami qui remplit une discussion jusqu'à ce que plus personne n'y tienne ne
  bloque rien : des clés neuves remplacent les siennes. Le nombre d'appareils par
  personne n'est pas limité pour autant. *Coût : rien.*
- Une fiche d'ami aux clés inutilisables est refusée, au lieu de faire planter
  l'app. *Coût : rien.*
- Une fiche illisible n'efface jamais une discussion existante. *Coût : rien.*
- Après un départ, l'ancien groupe ne peut pas être continué. *Coût : rien.*

## Serveur

- Toute écriture dans la base réveille les apps qui attendent : aucune fonction ne
  peut l'oublier. *Coût : de petites lectures pour rien.*
- L'attente dure 25 secondes au plus. *Coût : une petite demande toutes les 25
  secondes par app ouverte.*
- La base est fermée aux autres comptes de la machine à chaque démarrage, même si
  on l'a remise en place à la main. *Coût : rien.*

## Mots de passe

- La liste des mots de passe courants vient de Richelieu. Un mot de la liste
  entouré de chiffres ou de ponctuation est refusé, avec ou sans accents ; au
  milieu d'une phrase, il est accepté. *Coût : 28 Ko dans l'app.*

## Bibliothèques et outils

- Trois petites bibliothèques de plus côté serveur, pour lire les adresses.
  *Coût : rien.*
- Le chiffrement utilise les pièces fournies par OpenMLS, au lieu d'un assemblage
  maison. *Coût : rien.*

## Organisation du code

Sans effet pour les utilisateurs, et sans coût si c'est à changer.

- `journal.rs`, `message.rs` et `thread.rs` sont des fichiers à part.
- Les tests du navigateur attendent plus longtemps : l'ordinateur est partagé.

## Petits défauts connus

Trouvés pour la plupart par la relecture, tous rares.

- Après 100 messages d'affilée, le serveur fait attendre une seconde par message,
  et l'app parle alors de connexion.
- Sur un appareil plein, un message peut aussi annoncer qu'il partira « dès que la
  connexion revient », alors que c'est la place qui manque.
- Si l'enregistrement d'un message échoue juste après qu'on a quitté la
  discussion, son texte est perdu.
- Après avoir retiré puis retrouvé un ami, un ancien message refusé reste en bas de
  la discussion et dans la liste, jusqu'à « Effacer ».
- Effacer un message refusé en relisant plus haut peut annoncer un « Nouveau
  message » qui n'existe pas. Et une discussion relue en entier referme les
  messages plus anciens déjà affichés.
- En s'inscrivant avec un lien, si le réseau coupe au moment précis où l'ami est
  ajouté, il faut toucher « Accepter » après avoir noté son code.
- Quand la réponse à « Supprimer mon compte » s'est perdue, l'app peut proposer de
  se reconnecter à un compte qui n'existe plus.
- Une fiche d'ami abîmée sur le serveur efface aussi les messages qui attendaient
  de lui être envoyés.
