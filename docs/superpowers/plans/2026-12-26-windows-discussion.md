# Windows, la discussion complète : plan du morceau 14

> **Pour l'exécutant :** superpowers:executing-plans, tâche par tâche. Essai rouge avant le code.

**But :** dans l'app Windows, tout ce que la discussion du site et d'Android sait faire : photos, vidéos, fichiers, vocaux, réponses, réactions, modifier, supprimer, programmer, éphémères, et les réglages du compte.

**Architecture :** le moteur (`crates/app`) fait déjà tout ce qui touche au réseau, aux fichiers chiffrés et à la file d'envoi : rien à y changer. `Core/` reçoit la logique d'Android (`Discussion.cs` la contient déjà en grande partie). `App/` prépare les images, enregistre la voix, joue les sons et dessine, avec ce que Windows apporte : `Windows.Graphics.Imaging`, `MediaCapture`/`AudioGraph`, `MediaPlayer`, sélecteurs de fichiers.

**Conception :** `docs/superpowers/specs/2026-12-22-messagerie-design.md`. **Modèle :** `android/`, morceau 8.

## Règles

- Celles du morceau 13 restent valables. Phrases d'Android, sauf « téléphone ».
- **Rien en clair sur le disque**, pas même un vocal pendant qu'on l'enregistre : Windows sait l'écrire en mémoire. Seule exception : ce que la personne enregistre elle-même avec « Enregistrer ».
- Une photo part redessinée, 2 560 pixels au plus, JPEG à 85 %, sans le lieu, à l'endroit, sur fond blanc. Un GIF, une vidéo ou un fichier part tel quel.
- 100 Mio par fichier, 10 fichiers à la fois, 4 000 caractères, 100 messages programmés, 15 minutes par vocal, 48 barres.
- Une photo de 10 Mio ou moins arrive seule ; le reste attend un clic. Une image reçue de plus de 24 millions de pixels n'est pas dessinée.
- Un seul son à la fois dans toute l'app.
- Le nom d'un fichier vient de l'ami : ni chemin, ni nom réservé par Windows, et jamais ouvert ni lancé par l'app. Enregistré, il porte la marque « vient d'Internet » (`Zone.Identifier`), pour que Windows prévienne avant de le lancer.
- À la souris : clic droit ou bouton « Plus » au survol. Au clavier : touche Menu, Maj+F10, flèches entre les messages. On peut aussi déposer des fichiers sur la discussion et coller une image.

## À surveiller

- L'app est fermée pendant l'envoi d'une vidéo : l'envoi reprend à la réouverture, et l'ami ne reçoit qu'un message.
- Un fichier choisi est renommé, sur une clé USB retirée, ou dans OneDrive sans réseau : une phrase, pas un plantage.
- Windows n'a pas de micro, le refuse à l'app, ou il est débranché pendant l'enregistrement : ce qui est dit reste.
- Ce Windows ne sait pas lire une vidéo ou un vocal (édition N, WebM) : l'app propose de l'enregistrer.
- Un fichier nommé `facture.pdf.exe`, `..\..\x`, `CON` ou avec un caractère qui retourne le texte (U+202E) : on voit ce que c'est vraiment.

### Tâche 1 : la logique

**Fichiers :** `Core/{Rows,Words,Dates,Session,Discussion,Writing,Names,Voice}.cs`, `Tests/`

**Produit :** `Balloon` avec citation, réactions, fichier, avancement ; `Suggestions(text)` d'emoji ; `Moments` (choix d'une heure) ; `Names.Safe(name)`, `Names.Shown(name)` ; `Voice.Level(peak)`, `Voice.Summarized(levels)`, `Voice.Clock(seconds)` ; `Writing { ReplyTo, Chosen, Leaving }` ; `Session { Leaving, Progress, Silence }`.

- [ ] Essais : ceux de `android/app/src/test` qui y correspondent, plus `NamesTest` (chemins, `CON`, points et espaces à la fin, U+202E, 255 caractères) et une photo envoyée, fermée, rouverte : un seul message.

### Tâche 2 : agir sur un message

**Fichiers :** `App/Parts/{Actions,Quote,Reactions}`, `App/Screens/{ConversationPage,ScheduledPage}`, `App/Parts/Schedule`

- [ ] Essais à l'écran : répondre et suivre la citation ; réagir, changer, retirer ; modifier et retrouver son brouillon ; supprimer pour moi, pour tous ; programmer, changer, envoyer, annuler ; éphémères ; tout cela au clavier.

### Tâche 3 : photos, vidéos et fichiers

**Fichiers :** `App/{Images,Files,SealedStream}.cs`, `App/Parts/{Picture,FileCard,Selection}`, `App/Screens/Viewer`

- [ ] Essais : une photo tournée avec un lieu part à l'endroit et sans lieu ; PNG transparent sur blanc ; GIF tel quel ; image piégée jamais dessinée ; plusieurs fichiers puis le texte ; retirer ; annuler ; coller ; déposer ; enregistrer, avec la marque d'Internet ; vidéo lue sans fichier en clair.

### Tâche 4 : vocaux

**Fichiers :** `App/{Recorder,Sound}.cs`, `App/Parts/{Recording,Player}`

- [ ] Essais : enregistrer, envoyer, écouter, avancer, vitesse ; pas de micro ; micro refusé ; quitter la discussion garde le vocal ; un seul son à la fois ; un vocal du site (WebM) et d'Android (M4A).

### Tâche 5 : réglages

**Fichiers :** `App/Screens/MyAccount`

- [ ] Essais : « Montrer quand je lis et j'écris », durée de garde, place prise, changés ici et vus par un autre appareil.

### Fin

- [ ] Images de chaque écran regardées, clair, sombre, grandes lettres, contraste.
- [ ] Une relecture, une passe de corrections, tous les essais, `docs/decisions/`, fusion locale, mémoire.
