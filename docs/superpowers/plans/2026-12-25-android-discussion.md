# Android, la discussion complète : plan du morceau 8

> **Pour l'exécutant :** superpowers:executing-plans, tâche par tâche. Essai rouge avant le code.

**But :** dans l'app Android, tout ce que la discussion du site sait faire : photos, vidéos, fichiers, vocaux, réponses, réactions, modifier, supprimer, programmer, éphémères, et les réglages du compte.

**Architecture :** le moteur (`crates/app`) garde les fichiers chiffrés sur l'appareil (`shelf.rs`) et une file d'envoi qui survit à la fermeture de l'app (`outbox.rs`). L'app Kotlin prépare les photos, enregistre la voix et dessine. Elle ne touche jamais au réseau.

**Conception :** `docs/superpowers/specs/2026-12-22-messagerie-design.md`

## Règles

- Les phrases sont celles du site, sauf si elles parlent d'un navigateur.
- Aucun fichier reçu ou envoyé n'est en clair sur l'appareil. Exception : un vocal, le temps de l'enregistrer ; ses restes sont effacés à l'ouverture de l'app.
- Une photo part redessinée, 2 560 pixels au plus, JPEG à 85 %, sans le lieu. Un GIF reste tel quel. Une vidéo ou un fichier part tel quel.
- 100 Mio par fichier, 10 fichiers à la fois, 4 000 caractères, 100 messages programmés, 15 minutes par vocal.
- Une photo de 10 Mio ou moins arrive seule. Le reste attend qu'on touche.
- Deux transferts à la fois dans chaque sens. Écrire n'attend jamais un transfert.
- Une image reçue de plus de 24 millions de pixels n'est pas dessinée.
- 500 Mio de fichiers reçus au plus sur l'appareil ; les plus anciens partent d'abord.

## À surveiller

- L'app est tuée pendant l'envoi d'une vidéo : l'envoi reprend au même morceau ou depuis le début, jamais deux messages.
- Le réseau coupe au milieu d'un téléchargement : il reprend où il en était.
- La personne se déconnecte pendant un envoi : plus aucun fichier sur l'appareil.
- Un message est supprimé pour tous : sa photo disparaît aussi de l'appareil.
- Un appel ou un autre son arrive pendant un vocal : un seul son à la fois.

### Tâche 1 : le moteur, tout sauf les fichiers

**Fichiers :** `crates/app/src/{engine,shown}.rs`, `crates/app/tests/engine.rs`

**Produit :** `Draft { text, file: Option<File>, reply_to, at }` ; `send(id, Draft)`, `react(id, message, emoji?)`, `edit(id, message, text, reply_to?)`, `delete_for_all`, `delete_for_me`, `find(id, messages)`, `scheduled(id)`, `scheduled_here(id)`, `reschedule(id, message, Draft)`, `unschedule(id, message)`, `set_timer(id, lasts?)`, `settings()`, `change_settings(presence?, keep?)`, `storage_use()`. `File { id, key, size, name, kind }`, `FileKind::{Image { format, width, height, preview }, Video { width, height, preview }, Voice { seconds, bars }, Other}`.

- [ ] Essais : réagir, modifier, supprimer se voient chez l'ami ; un message programmé part à l'heure, se change et s'annule ; les réglages et la durée des éphémères tiennent.
- [ ] Code. Ce qui ne demande pas le réseau passe par `soon!`, le reste par `repeat!`, et `reschedule` par `once!`.

### Tâche 2 : les fichiers sur l'appareil

**Fichiers :** `crates/app/src/shelf.rs`

**Produit :** `Shelf::open(dir, key, limit)`, `writer(id) -> Writer { write, finish }`, `reader(id, size) -> Option<Reader>`, `resume(id) -> (Writer, u64)`, `forget(id)`, `clear()`, `tidy(keep)`. `Reader::read(at, length) -> Vec<u8>`. Blocs de 1 Mio, chacun scellé à sa place avec la clé de l'app.

- [ ] Essais : relu n'importe où, y compris à cheval sur deux blocs ; rien de lisible dans le dossier ; bloc déplacé, coupé ou d'un autre fichier refusé ; les plus anciens partent au-delà de la limite, jamais ceux qui attendent l'envoi ; un téléchargement coupé reprend.

### Tâche 3 : envoyer et recevoir

**Fichiers :** `crates/app/src/{outbox,transfers}.rs`

**Produit :** `store() -> Storing { write(bytes), finish() -> Stored }`, `post(id, Vec<Post { text, file: Option<Prepared { stored, name, kind }>, reply_to, at }>)`, `retry(outgoing)`, `cancel(outgoing)`, `download(file)`, `reader(file) -> Option<Reader>`, `News.outgoing: Vec<Outgoing { id, conversation, text, file, reply_to, at, failure }>`, `News.posted: Vec<Posted { outgoing, message }>`, `Listener::progress(file, done)`.

- [ ] Essais : une photo arrive, identique ; plusieurs arrivent dans l'ordre, puis le texte ; app fermée pendant l'envoi puis rouverte : un seul message ; réseau coupé puis revenu ; annuler ; refus (trop gros, plus amis) puis « Réessayer » ; déconnexion : dossier vide ; supprimé pour tous : fichier parti.

### Tâche 4 : l'app, sans les fichiers

**Fichiers :** `screens/{Conversation,Scheduled,Friends,MyAccount}.kt`, `parts/{Actions,Quote,Reactions,Schedule}.kt`, `Discussion.kt`, `Dates.kt`

- [ ] Essais JVM : `suggestions`, `momentOf`, `Discussion.react/edit/deleteForAll` tout de suite puis défaits si refusés, citation introuvable.
- [ ] Essais émulateur : répondre et suivre la citation ; réagir, changer, retirer ; modifier et rendre le brouillon ; supprimer pour moi et pour tous ; programmer, changer, envoyer, annuler ; éphémères ; réglages.

### Tâche 5 : l'app, photos et fichiers

**Fichiers :** `Pictures.kt`, `Files.kt`, `parts/{Picture,FileCard,Viewer,Video}.kt`

- [ ] Essais émulateur : une photo avec un lieu et tournée part à l'endroit et sans lieu ; GIF tel quel ; image piégée jamais dessinée ; plusieurs fichiers ; annuler ; enregistrer sur le téléphone ; vidéo lue.

### Tâche 6 : l'app, vocaux

**Fichiers :** `Recorder.kt`, `Sound.kt`, `parts/{Player,Recording}.kt`

- [ ] Essais émulateur : enregistrer, envoyer, écouter, avancer, vitesse ; micro refusé ; quitter l'écran garde le vocal ; un seul son à la fois.

### Fin

- [ ] Images de chaque écran regardées, clair, sombre, grandes lettres.
- [ ] Une relecture par un relecteur neuf, une passe de corrections.
- [ ] Tous les essais, `docs/decisions/2026-12-25-android-discussion.md`, fusion locale, mémoire.
