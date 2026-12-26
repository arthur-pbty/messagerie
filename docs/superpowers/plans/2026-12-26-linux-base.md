# Linux, la base : plan du morceau 17

> **Pour l'exécutant :** superpowers:executing-plans, tâche par tâche. Essai rouge avant le code.

**But :** une vraie app Linux où l'on crée son compte, se connecte, ajoute un ami par lien, et s'écrit.

**Architecture :** un seul programme en Rust, dans `linux/`. Il appelle le moteur (`crates/app`) directement : ni générateur, ni bibliothèque à part. La logique des écrans (`session`, `discussion`, `rows`, `words`…) est celle de `windows/Core`, réécrite en Rust et sans rien savoir de GTK : elle s'essaie sans écran. `linux/src/ui/` ne fait que dessiner.

**Outils :** gtk4 0.11, libadwaita 0.9, libsecret. Essais à l'écran : un `sway` sans écran, un bus et un trousseau à part, l'app pilotée par AT-SPI, ce que lit un lecteur d'écran.

**Conception :** `docs/superpowers/specs/2026-12-22-messagerie-design.md`

## Les morceaux de Linux

17. la base (ce plan) ;
18. discussion complète : photos, vidéos, fichiers, vocaux, réactions, réponses, modifier, supprimer, programmer, éphémères, réglages ;
19. appels audio et visio ;
20. notifications, démarrage avec la session, connexion par QR code, installation et mises à jour.

## Règles

- Les phrases sont celles de Windows, sauf celles qui parlent de Windows. Elles sont dans un seul fichier, `linux/src/words.rs`.
- Mêmes couleurs, claires et sombres, et même police (Atkinson Hyperlegible Next). Le clair ou sombre suit le réglage du système.
- Une fenêtre large montre la liste à gauche et la discussion à droite ; étroite (moins de 800 points, comptés en taille de texte), un seul des deux.
- Tout se fait au clavier : Tab, Entrée pour envoyer, Maj+Entrée pour aller à la ligne, Échap ou Alt+Gauche pour revenir.
- Orca lit chaque bouton, chaque champ et chaque message.
- Les données sont dans `$XDG_DATA_HOME/messagerie`, chiffrées avec une clé gardée par le trousseau du système (Secret Service). Sans trousseau, la clé est un fichier que seul ce compte peut lire.
- Une clé introuvable alors que les données existent n'est jamais remplacée : l'app le dit, et c'est la personne qui choisit de repartir à neuf.
- Une seule app ouverte à la fois : la relancer ramène sa fenêtre.
- Le code de secours copié est marqué secret : les historiques de presse-papiers qui respectent cette marque ne le gardent pas. Mots de passe et codes ne vont jamais dans le journal.
- L'adresse du serveur est fixée à la compilation : `https://messagerie.arthurp.fr`. La version d'essai prend `MESSAGERIE_SERVER`, l'app finale l'ignore.
- Au plus ancien : GTK 4.18 et libadwaita 1.7, ceux de Debian 13.
- Les boutons de la fenêtre sont ceux que le système demande, ou aucun, comme sous Omarchy.

## À surveiller

- Le PC sort de veille ou change de réseau : l'app repart tout de suite.
- L'app est tuée pendant la création du compte, ou avant d'avoir noté le code : elle rouvre sur le code.
- Le trousseau est fermé ou absent : aucune donnée n'est perdue.
- Le texte est agrandi à 200 %, ou la fenêtre est toute petite : aucun bouton ne disparaît.
- Un très long nom, un très long mot, des émojis : rien ne sort de sa bulle.

### Tâche 1 : les phrases, les dates et les lignes

`linux/Cargo.toml`, `linux/src/{lib,words,dates,links,lining,rows}.rs`. Le paquet n'est pas construit par défaut : il lui faut GTK.

- `words::error(code, Asked) -> String`, `words::summary(&Message) -> String`, `dates::{time, day, short, moment, length, duration, last_seen, remaining}(at, now)`, `links::found(&str) -> Vec<Range<usize>>`, `links::invitation(&str, server) -> Option<String>`, `lining::{tiles, draw}`, `rows::{Line, Balloon, DeviceLine}`.
- Essais : ceux de `WordsTest.cs` et `RowsTest.cs`.

### Tâche 2 : la discussion et la session

`linux/src/{live,discussion,session,form,vault}.rs`.

- `Live<T>` : ceux qui suivent un changement ; un écran disparu est oublié tout seul.
- `Discussion` : pages, nouveautés, citations. Essais : ceux de `DiscussionTest.cs`.
- `Session` : le compte, les écrans ouverts, les invitations, les messages commencés. Essais contre un vrai serveur : ceux de `SessionTest.cs`.
- `Vault` : `key()`, `forget()`. Essais, avec un vrai trousseau à part : la même clé après réouverture ; sans trousseau, un fichier en 0600 ; données présentes et clé absente, refusé ; `forget` en fait une neuve.

### Tâche 3 : l'app démarre

`linux/src/main.rs`, `linux/src/ui/{mod,window,envelope,parts,field}.rs`, `linux/src/ui/theme.css`, `linux/run.sh` (le `sway` sans écran), `linux/tests/desk/` (AT-SPI).

- Essais à l'écran : l'app s'ouvre sur « Parle à tes proches, et à eux seuls » ; la relancer n'ouvre pas de deuxième fenêtre ; des données illisibles se disent, et s'effacent si on le demande.

### Tâche 4 : le compte

Écrans Bienvenue, Créer, Noter le code, Se connecter, Mot de passe oublié, Mon compte (appareils, code de secours, déconnexion, suppression).

- Essais à l'écran, contre un vrai serveur : ceux de `AccountTest.cs`, réglages exceptés.

### Tâche 5 : les amis et les messages

Écrans Discussions, Ajouter un ami, Invitation, Fiche, Discussion (texte).

- Essais à l'écran, avec un ami joué par un second moteur : ceux de `FriendsTest.cs`, `MessagesTest.cs` et `ComfortTest.cs` ; sombre, texte agrandi, fenêtre étroite, clavier seul.

### Fin

Tous les essais, un relecteur, une passe de corrections, `docs/decisions/`, README, fusion dans `main`, envoi sur la forge, mémoire.
