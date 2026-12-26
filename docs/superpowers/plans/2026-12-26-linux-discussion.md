# Linux, la discussion complète : plan du morceau 18

> **Pour l'exécutant :** superpowers:executing-plans, tâche par tâche. Essai rouge avant le code.

**But :** dans l'app Linux, tout ce que la discussion du site, d'Android et de Windows sait faire : photos, vidéos, fichiers, vocaux, réponses, réactions, modifier, supprimer, programmer, éphémères, et les réglages du compte.

**Architecture :** le moteur (`crates/app`) fait déjà tout ce qui touche au réseau, aux fichiers chiffrés et à la file d'envoi : rien à y changer. `linux/src/` reçoit la logique de `windows/Core`, sans GTK. `linux/src/ui/` prépare les images, enregistre la voix, joue les sons et dessine.

**Outils :** `image` pour lire, redresser et réécrire les photos ; GStreamer pour les sons et les vidéos ; sélecteur de fichiers, glisser-déposer et presse-papiers de GTK.

**Conception :** `docs/superpowers/specs/2026-12-22-messagerie-design.md`. **Modèle :** `windows/`, morceau 14, et ses décisions.

## Règles

- Celles du morceau 17 restent valables. Phrases de Windows, sauf celles qui en parlent.
- **Rien en clair sur le disque**, pas même un vocal pendant qu'on l'enregistre. Seule exception : ce que la personne enregistre elle-même avec « Enregistrer ».
- Une photo part redessinée, 2 560 pixels au plus, JPEG à 85 %, sans le lieu, à l'endroit, sur fond blanc. Un GIF, une vidéo ou un fichier part tel quel.
- 100 Mio par fichier, 10 fichiers à la fois, 4 000 caractères, 100 messages programmés, 15 minutes par vocal, 48 barres.
- Une photo de 10 Mio ou moins arrive seule ; le reste attend un clic. Une image reçue de plus de 24 millions de pixels n'est pas dessinée.
- Un seul son à la fois dans toute l'app.
- Le nom d'un fichier vient de l'ami : ni chemin, ni fichier caché, ni caractère qui retourne le texte. Enregistré dans Téléchargements, il n'est jamais exécutable, ne remplace rien, et l'app ne l'ouvre pas.
- Un vocal part en M4A, que toutes les apps savent lire.
- À la souris : clic droit ou bouton « Plus » au survol. Au clavier : touche Menu, Maj+F10, flèches entre les messages. On peut aussi déposer des fichiers sur la discussion et coller une image.
- Sans les greffons de GStreamer, l'app s'ouvre et marche : elle dit qu'elle ne sait pas lire, et propose d'enregistrer.

## À surveiller

- L'app est fermée pendant l'envoi d'une vidéo : l'envoi reprend à la réouverture, et l'ami ne reçoit qu'un message.
- Un fichier choisi est effacé, sur une clé USB retirée, un dossier, un tube nommé ou `/dev/zero` : une phrase, pas un blocage.
- Pas de micro, ou débranché pendant l'enregistrement : ce qui est dit reste.
- Une image piégée ou immense, une animation dont une seule vue est énorme : jamais dessinée.
- Un fichier nommé `../../x`, `.bashrc`, `facture.pdf.desktop` ou avec U+202E : on voit ce que c'est vraiment.

### Tâche 1 : la logique

`linux/src/{rows,words,dates,session,discussion,writing,names,voice,moments,scheduled,files,composer,privacy}.rs`

- `Balloon` avec citation, réactions, fichier, avancement ; `Writing { reply_to, chosen, leaving }` ; `names::{safe, shown}` ; `voice::{level, summarized, clock}` ; `moments` ; `Session { leaving, progress }`.
- Essais : ceux de `ComposerTest`, `FilesTest`, `MomentsTest`, `NamesTest`, `PrivacyTest`, `VoiceTest` et des nouveaux cas de `RowsTest`, `WordsTest` et `SessionTest` ; une photo envoyée, fermée, rouverte : un seul message.

### Tâche 2 : agir sur un message

`linux/src/ui/{actions,schedule,scheduled}.rs`, `balloon.rs`, `conversation.rs`

- Essais à l'écran : ceux de `ActionsTest.cs`. Répondre et suivre la citation ; réagir, changer, retirer ; modifier et retrouver son brouillon ; supprimer pour moi, pour tous ; programmer, changer, envoyer, annuler ; éphémères ; tout cela au clavier.

### Tâche 3 : photos et fichiers

`linux/src/{images,sealed}.rs`, `linux/src/ui/{picture,file,chosen,viewer}.rs`

- Essais : une photo tournée avec un lieu part à l'endroit et sans lieu ; PNG transparent sur blanc ; GIF tel quel ; image piégée jamais dessinée ; plusieurs fichiers puis le texte ; retirer ; annuler ; coller ; déposer ; enregistrer sans rien remplacer.

### Tâche 4 : réglages

`linux/src/ui/account.rs`

- Essais : « Montrer quand je lis et j'écris », durée de garde, place prise, changés ici et vus par un autre appareil ; la durée est relue avant de raccourcir.

### Tâche 5 : vocaux et vidéos (passée au morceau 19, avec les appels)

Les paquets de GStreamer ne sont pas encore installés sur ce PC : sans eux, rien ne pourrait être essayé. D'ici là, un vocal ou une vidéo reçus peuvent être enregistrés, et l'app dit qu'elle ne sait pas les lire.

`linux/src/{recorder,player}.rs`, `linux/src/ui/{recording,voice}.rs`, `viewer.rs`. Il faut les paquets `gst-plugins-good`, `gst-libav` et `gst-plugin-gtk4`, qu'Arthur installe.

- Essais, avec un micro et un haut-parleur de GStreamer faits pour cela : enregistrer, envoyer, écouter, avancer, vitesse ; pas de micro ; quitter la discussion garde le vocal ; un seul son à la fois ; un vocal du site (WebM) et d'Android (M4A) ; une vidéo lue sans fichier en clair ; sans greffon, « Enregistrer » reste proposé.

### Fin

Images de chaque écran regardées, tous les essais, un relecteur, une passe de corrections, `docs/decisions/`, README, fusion dans `main`, envoi sur la forge, mémoire.
