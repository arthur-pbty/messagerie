# Linux, prévenir, installer et mettre à jour : plan du morceau 20

> **Pour l'exécutant :** superpowers:executing-plans, tâche par tâche. Essai rouge avant le code.

**But :** l'app Linux prévient quand un message arrive, s'installe en un geste depuis le site, se met à jour, et se connecte avec un téléphone.

**Pourquoi avant le morceau 19 :** les appels et les vocaux attendent des paquets de GStreamer qu'Arthur doit installer. Rien ici n'en dépend. La sonnerie fenêtre fermée viendra avec les appels.

**Conception :** `docs/superpowers/specs/2026-12-22-messagerie-design.md`. **Modèle :** `windows/Core/{Notices,Alerts,Updates}.cs`, `windows/App/{Desktop,Tray,Place}.cs`, `windows/publish.sh`, et `docs/decisions/2026-12-26-windows-installer.md`.

## Règles

- **Un seul réglage**, « Me prévenir », proposé une fois sur l'accueil avec « Plus tard ». Accepté, l'app s'ouvre avec la session, cachée, et fermer la fenêtre la laisse ouverte. Refusé, fermer la fenêtre ferme l'app.
- **La notification dit qui, et combien, jamais quoi.** Lu, effacé, compte parti : elle s'en va. Devant l'app, rien ne s'affiche.
- Le son et « Ne pas déranger » sont ceux du bureau : l'app demande seulement le silence pour ce qui n'est pas nouveau.
- Sans service de notifications, l'app ne propose rien et le réglage n'existe pas.
- Cachée, l'app a une icône à côté de l'heure si le bureau en a la place : « Ouvrir » et « Quitter ». Sinon (GNOME), la relancer montre la fenêtre, et « Quitter » est dans « Mon compte ».
- **L'installation ne demande jamais de mot de passe** et ne touche qu'au dossier de la personne : le programme dans `~/.local/lib/messagerie`, ses icônes et son entrée dans `~/.local/share`.
- Un seul fichier à télécharger, une archive avec un seul programme dedans. Lancé d'ailleurs que de sa place, il propose de s'installer ; refusé, il marche quand même.
- **Une mise à jour est signée par la clé d'Arthur.** Ce qui est signé dit « pour Linux » : l'annonce de Windows ou d'Android ne passe pas. Abîmé, plus ancien ou signé par une autre clé : refusé. Le remplacement se fait d'un coup, ou pas du tout.
- Une app posée par un autre moyen (un paquet du système) ne se met pas à jour elle-même.
- L'app finale n'est jamais essayée contre le vrai serveur ; les essais ont leur propre clé.

## À surveiller

- L'app cachée et la session qui se ferme : rien ne la retient, tout est gardé.
- Une notification touchée alors que l'app est fermée ou pas encore prête : la bonne discussion s'ouvre ensuite.
- Le service de notifications relancé, l'icône demandée à un bureau qui n'en a pas.
- L'app remplacée pendant qu'elle tourne ; disque plein ; dossier sans droit d'écriture.
- Deux noms de dossiers changés par `XDG_DATA_HOME` et `XDG_CONFIG_HOME`.

### Tâche 1 : prévenir, la logique

`linux/src/{notices,alerts}.rs`.

- `Notices::{new(Rc<dyn Board>), heard(&News, telling), seen(), forget()}` ; `Alerts::{state, offered, stays, watch(bool), turn_on() -> Result<(), String>, turn_off(), later(), clicked(id)}` ; `trait Desktop: Board { fn allows(&self) -> bool; fn open_with_session(&self, bool) -> io::Result<()>; }`.
- Essais : ceux de `NoticesTest.cs` et `AlertsTest.cs`, sans l'appel qui sonne.

### Tâche 2 : prévenir, le bureau

`linux/src/desktop.rs`, `linux/src/ui/{tray,shell,settings,friends}.rs`.

- `gio::Notification`, une par discussion ; ouverture avec la session par `~/.config/autostart` ; l'app cachée ; l'icône (`StatusNotifierItem` et son menu) ; « Mon compte » et l'accueil.
- Essais à l'écran avec un faux service de notifications et une fausse barre sur le bus à part : un message s'affiche sans son contenu, s'en va une fois lu, ouvre sa discussion ; fermer la fenêtre cache ; « Quitter » arrête ; relancée cachée, elle ne montre rien.

### Tâche 3 : se connecter avec son téléphone

`linux/src/ui/account.rs`.

- Essais : le code s'affiche, un autre appareil le lit et l'app entre dans le compte ; expiré, il se refait ; revenir en arrière l'oublie.

### Tâche 4 : s'installer

`linux/src/place.rs`, `linux/data/` (entrée du menu, icônes), `linux/src/ui/`.

- `Place::{here(), is_installed(), install() -> io::Result<PathBuf>, remove()}`.
- Essais : installée, elle est dans le menu et se lance ; réinstallée par-dessus une app ouverte ; disque refusé, l'ancienne reste ; désinstallée avec ou sans ses messages.

### Tâche 5 : se mettre à jour

`crates/app/src/updates.rs`, `linux/src/updates.rs`, `linux/publish.sh`.

- `Engine::update(installed, key)` lit l'annonce de son propre système.
- Essais : ceux de `UpdatesTest.cs`, plus l'annonce de Windows refusée sous Linux ; l'app remplacée et relancée.

### Tâche 6 : le site

`web/src/parts/NativeApp.svelte`. Un ordinateur Linux se voit proposer l'app, avec les versions de GTK qu'il lui faut.

### Fin

Images de chaque écran regardées, tous les essais, un relecteur, une passe de corrections, `docs/decisions/`, README, fusion dans `main`, envoi sur la forge, mémoire. Mise en ligne une fois les appels faits.
