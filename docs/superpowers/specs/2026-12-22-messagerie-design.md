# Messagerie privée : conception

Validé par Arthur le 22 décembre 2026, avec l'accord pour le compte développeur Apple (99 $/an).

Les parties marquées **[mon choix]** ont été décidées par Claude pour combler ce qui n'avait pas été dit. Elles se changent sur simple demande.

## Pourquoi

Avoir un endroit à soi, pour Arthur, ses amis et sa famille, que ni une entreprise ni un pirate ne peut lire.

## Ce qu'on construit

**Comptes**
- Un nom et un mot de passe suffisent. Ni email, ni téléphone.
- Plusieurs personnes peuvent porter le même nom. Chacun a un ID unique, par exemple `K7Q4-9MTX`.
- À l'inscription, l'app affiche l'ID et un code de secours à noter.
- Sur un autre appareil, on se connecte avec l'ID et le mot de passe, ou avec un QR code validé depuis un appareil déjà connecté.
- Le QR code arrive avec l'app Android, pas avant. **[mon choix]** Il lui faut un scanner dans l'app : si un simple lien suffisait, un pirate pourrait l'envoyer à quelqu'un et connecter son propre appareil. C'est déjà arrivé à des utilisateurs de Signal en 2025.
- Mot de passe oublié : l'ID et le code de secours permettent d'en choisir un nouveau. Sans mot de passe ni code, le compte est perdu, et l'app le dit clairement à l'inscription. Changer de mot de passe passe par le même chemin. **[mon choix]**
- Refaire un code de secours : avec son mot de passe, on en obtient un nouveau, et l'ancien ne marche plus. Utile si le papier est perdu ou si quelqu'un l'a vu. **[mon choix]** Si le réseau coupe au mauvais moment, l'app prévient qu'aucun des deux codes n'est sûr et propose d'en refaire un.
- On voit la liste de ses appareils et on peut en déconnecter un. Un appareil pas utilisé depuis 6 mois est déconnecté tout seul. **[mon choix]**
- On peut supprimer son compte depuis l'app. **[mon choix]** Apple l'exige pour toute app qui permet d'en créer un. Le serveur efface tout ce qu'il garde pour ce compte ; seul son ID reste, dans les discussions des amis. Les amis gardent les messages reçus, voient que le compte n'existe plus, et ne peuvent plus y écrire.

**Amis**
- Un bouton crée un lien, ou un QR code, valable 10 minutes et une seule fois.
- L'autre l'ouvre, voit le nom et l'ID, accepte, et vous êtes amis des deux côtés.
- Sans être amis, impossible de s'écrire.
- Quand on retire un ami, la discussion est effacée de tous ses appareils, et sa copie du serveur aussi. L'autre garde la sienne, voit que vous n'êtes plus amis, et ne peut plus y écrire. Un nouveau lien permet de redevenir amis. **[mon choix]**
- On peut donner un surnom privé à un ami, utile quand plusieurs ont le même nom. **[mon choix]**

**Discussion à deux**
- Texte, photos, vidéos, fichiers, messages vocaux, réponses, réactions, modification, « en train d'écrire ».
- Suppression pour soi ou pour tous. « Pour tous » efface aussi les copies du serveur, et laisse « Message supprimé » à sa place. **[mon choix]**
- Messages programmés, demandés par Arthur le 24 décembre 2026 : on écrit maintenant, le message part à l'heure choisie, même si l'app est fermée et le téléphone éteint. On peut le changer ou l'annuler jusque-là, depuis tous ses appareils. L'autre ne sait pas qu'il était programmé. **[mon choix]**
- Les photos partent allégées, et sans le lieu où elles ont été prises. Pour garder l'original, on l'envoie comme fichier. **[mon choix]**
- 100 Mo au plus par fichier, et 5 Go par personne. Une vidéo ou un fichier part tel quel. Accepté par Arthur le 24 décembre 2026.
- Messages éphémères en option : 1 heure, 1 jour, 7 jours ou 30 jours, pour les deux à la fois. Le temps part de l'envoi pour l'auteur, de la lecture pour l'autre. Un message pas encore lu ne disparaît pas. **[mon choix]**
- Indicateurs « lu » et « écrit… », désactivables ensemble : qui les coupe ne voit plus ceux des autres. **[mon choix]**

**Appels à deux** : audio et visio.

**Six apps** : web, Android, Windows, Linux, iPhone et Mac, chacune écrite pour son système. Linux et Mac ont été demandés par Arthur le 26 décembre 2026.

## Ce qu'on ne fait pas au début

- Pas de discussions ni d'appels de groupe. La base choisie permet de les ajouter.
- Pas d'annuaire : on ne peut pas chercher quelqu'un, il faut un lien.
- Pas de récupération de compte par un administrateur, même par Arthur.

## Ce qui serait un échec, même si tout fonctionne

- Le serveur, ou celui qui le vole, peut lire un message.
- Un message disparaît sans que personne ne l'ait supprimé.
- Quelqu'un de la famille perd son compte sans avoir été prévenu que c'était possible.

## Contraintes

- Le PC de développement est sous Linux. L'app Windows exige un Windows, même loué.
- Les apps iPhone et Mac demandent un ordinateur Apple : la licence de Xcode réserve ses outils aux machines d'Apple, vérifié le 26 décembre 2026. [xtool](https://github.com/xtool-org/xtool), trouvé par Arthur, est donc écarté. Les Mac de GitHub Actions, gratuits pour un dépôt public, peuvent les compiler. Il faut aussi le compte développeur Apple (99 $/an), qu'Arthur prendra plus tard.
- L'hébergement est chez Arthur. Serveur éteint, messagerie éteinte.
- Personne n'a fait auditer ce code. Les briques de chiffrement sont publiques et éprouvées, mais leur assemblage est le nôtre.

## Les approches envisagées

| Approche | Pour | Contre |
|---|---|---|
| **Une vraie app par système, avec un noyau de sécurité commun** (retenue) | Chaque app est rapide et à sa place sur son système. La partie délicate n'est écrite et testée qu'une fois. | Une interface à écrire par système. |
| Une seule app copiée partout (type Flutter) | Moins de travail. | Contredit la demande : chaque app doit être optimisée pour son système. |
| Partir d'un système existant (Matrix, Signal) | Déjà fait, déjà relu. | Impose ses règles de compte et d'ajout d'amis, qui ne sont pas celles demandées. |

## Comment la sécurité fonctionne

**Ce que le serveur voit :** qui est ami avec qui, qui écrit à qui et quand, la taille approximative, quand un message est lu, quand quelqu'un écrit, et la durée des messages éphémères. Il voit aussi qu'un message réagit à un autre, le modifie ou l'efface, et l'heure d'un message programmé. Pour les appels : qui appelle qui, quand, et à peu près combien de temps ; il ne les écrit nulle part. **Ce qu'il ne voit jamais :** le mot de passe, les noms et les surnoms, le contenu des messages, les fichiers, le son et l'image des appels. Pour lui, un compte n'est qu'un ID.

**Mot de passe.** Il ne quitte jamais l'appareil. La connexion utilise OPAQUE (RFC 9807), qui prouve qu'on le connaît sans l'envoyer. Il est renforcé par Argon2id.

**Coffre du compte.** Chaque compte a un coffre chiffré, stocké sur le serveur, qui s'ouvre avec le mot de passe ou avec le code de secours. Il contient :
- la *clé d'identité*, qui signe les appareils du compte. Elle n'est pas gardée sur les appareils : un téléphone volé ne peut donc pas en ajouter d'autres ;
- la *clé de compte*, gardée par chaque appareil, qui ouvre l'historique et les réglages.

**Messages.** Le protocole est MLS (RFC 9420), avec la bibliothèque OpenMLS. Chaque appareil a ses propres clés, et elles changent en continu.

**Historique sur un nouvel appareil. [mon choix]** Chaque message est aussi déposé sur le serveur en copie scellée pour le compte de chaque participant. C'est ce qui permet de retrouver ses discussions après avoir changé de téléphone. Le prix à payer : quelqu'un qui obtient le mot de passe obtient aussi l'historique. Chacun choisit combien de temps ses copies sont gardées : toujours, 30 jours, 7 jours ou 1 jour. Les désactiver tout à fait attend les apps qui gardent les messages sur l'appareil : l'app web ne lit ses discussions que là.

**Messages programmés. [mon choix]** Le serveur garde le message déjà scellé et le remet à l'heure dite. Les clés de la discussion auront pu changer entre-temps : il n'est donc protégé que par les copies de l'historique, comme tout message déjà envoyé. Le serveur ne peut pas le lire.

**Photos et fichiers. [mon choix]** L'app chiffre chaque fichier avec une clé à usage unique, qui voyage dans le message. Le serveur ne reçoit que des blocs illisibles, et les efface quand plus personne n'a le message.

**Ajout d'ami vérifié. [mon choix]** Le lien contient un secret, placé dans la partie de l'adresse que le navigateur n'envoie jamais au serveur. Les deux appareils s'en servent pour vérifier leurs identités. Même un serveur piraté ne peut donc pas se glisser entre deux amis au moment de l'ajout. Un code de vérification reste consultable dans la fiche de l'ami.

**Appels.** WebRTC, directement entre les deux appareils quand c'est possible, sinon via un relais hébergé chez Arthur qui ne transporte que du chiffré. La mise en relation passe par des signaux scellés comme les messages, que le serveur garde une minute en mémoire. En liaison directe, chacun peut voir l'adresse internet de l'autre, donc sa ville à peu près. Qui est appelé n'envoie la sienne qu'en répondant.

**Notifications.** Pour réveiller une app fermée ou un téléphone verrouillé, Apple, Google et les navigateurs imposent de passer par leurs serveurs. On ne leur confie qu'un signal « il y a du nouveau », sans nom ni contenu. C'est le seul service extérieur utilisé.

**Version web.** Elle reste le maillon le plus faible, car le navigateur recharge le code depuis le serveur à chaque visite.

## Choix techniques **[mon choix]**

| Partie | Choix | Raison |
|---|---|---|
| Noyau commun | Rust, contient toute la logique client : comptes, chiffrement, synchronisation | Tourne sur tous les systèmes et se teste sans interface |
| Serveur | Rust (axum) et SQLite | Un seul programme et un seul fichier à sauvegarder |
| Web | Svelte et TypeScript, noyau compilé en WebAssembly | Léger et rapide |
| Android | Kotlin et Jetpack Compose | Outils natifs du système |
| Windows | C# et WinUI 3 | Outils natifs du système |
| Linux | Rust, GTK 4 et libadwaita | Outils natifs du système ; le noyau est appelé directement, sans traduction |
| iPhone et Mac | Swift et SwiftUI, CallKit pour les appels | Seul moyen de sonner comme un vrai appel |
| Relais d'appels | coturn | Référence du domaine |

**Règles de construction**
- Le serveur est la seule autorité sur l'ordre des messages d'une conversation. Il refuse un message chiffré avec des clés périmées, et l'app le rechiffre et le renvoie.
- Une app enregistre son état avant d'envoyer, jamais après.
- Dans un même navigateur, un seul onglet est actif à la fois.
- Un type de message inconnu s'affiche comme « mets l'app à jour » et ne fait jamais planter l'app.
- Le journal du serveur ne contient ni adresse IP, ni nom, ni jeton de connexion.

## Les étapes

1. **Serveur et web**, en six morceaux utilisables l'un après l'autre :
   1. comptes : inscription, connexion, code de secours, appareils ;
   2. amis et messages texte chiffrés, suppression de compte ;
   3. discussion complète : photos, vidéos, fichiers, vocaux, réactions, réponses, modification, suppression, messages programmés ;
   4. appels audio et visio ;
   5. confort : « lu », « en train d'écrire », messages éphémères, choisir combien de temps garder ses messages ;
   6. mise en service chez Arthur : adresse, relais, sauvegardes, notifications, relecture de sécurité.
2. **Android**, avec la connexion par QR code
3. **Windows**
4. **Linux**, avant l'iPhone à la demande d'Arthur
5. **iPhone et Mac**, quand Arthur aura le compte développeur Apple

Chaque morceau a son propre plan, écrit juste avant de le construire.

## Laissé à celui qui construit

- L'apparence, tant qu'elle reste simple pour quelqu'un qui n'est pas à l'aise avec la technique.
- Le nom de l'app : « Messagerie » en attendant, défini à un seul endroit.
- L'adresse web, choisie avec Arthur au moment de la mise en service.
- Les limites d'usage (taille des fichiers, nombre d'essais), à condition de les écrire dans le plan concerné.
