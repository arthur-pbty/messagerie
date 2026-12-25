# Android, la base : plan du morceau 7

> **Pour l'exécutant :** superpowers:executing-plans, tâche par tâche. Essai rouge avant le code.

**But :** une vraie app Android où l'on crée son compte, se connecte, ajoute un ami par lien ou QR code, et s'écrit.

**Architecture :** `crates/app` est le moteur commun aux apps installées : il réunit le noyau, le réseau, le disque et la boucle qui reçoit et envoie. C'est `worker.ts`, en Rust. UniFFI l'expose à Kotlin, et plus tard à Swift. L'app Android n'écrit que des écrans, en Jetpack Compose.

**Outils :** uniffi, reqwest (rustls), rusqlite ; Android Gradle Plugin 9.5.3, Compose BOM 2026.12.00, Navigation 3, minSdk 26, compileSdk 37, NDK r30, Java 21.

**Conception :** `docs/superpowers/specs/2026-12-22-messagerie-design.md`

## Les morceaux d'Android

7. la base (ce plan) ;
8. discussion complète : photos, vidéos, fichiers, vocaux, réactions, réponses, modifier, supprimer, programmer ;
9. appels audio et visio ;
10. notifications, confort, connexion par QR code, installation chez les amis.

## Règles

- Les phrases sont celles du site, sauf si elles parlent d'un navigateur ou d'une page. Elles vont dans `strings.xml`.
- Mêmes couleurs que le site, claires et sombres, et même police (Atkinson Hyperlegible Next).
- Les données de l'app sont chiffrées avec une clé gardée par le Keystore d'Android, et exclues des sauvegardes de Google (`allowBackup=false`).
- Un message écrit est enregistré avant de partir. Fermer l'app ne le perd pas.
- Écrire n'attend jamais le réseau plus de 300 ms.
- En arrière-plan, l'app ne garde aucune connexion ouverte.
- Le code de secours et les mots de passe ne passent ni dans les captures d'écran, ni dans les apps récentes (`FLAG_SECURE`), ni dans le journal.
- L'adresse du serveur est fixée à la compilation : `https://messagerie.arthurp.fr`.

## À surveiller

- Le téléphone passe du Wi-Fi à la 4G : les vieilles connexions sont mortes, l'app doit repartir tout de suite.
- L'app est tuée pendant la création du compte, ou avant d'avoir noté le code : elle rouvre sur le code.
- Le texte est très agrandi dans les réglages du téléphone : aucun bouton ne disparaît.
- Le Keystore a perdu sa clé (certains téléphones, après un changement de verrouillage) : l'app repart à neuf, sans planter.
- Un lien d'ami ouvert avant d'avoir un compte : il sert après l'inscription.

### Tâche 1 : le moteur

`crates/app` (`lib.rs`, `disk.rs`, `http.rs`, `engine.rs`, `shown.rs`). Essais : `crates/app/tests/`, contre un vrai serveur sur `127.0.0.1`.

- `Disk::open(path, key: [u8; 32])` : `Storage` sur SQLite, une ligne par donnée, scellée en XChaCha20-Poly1305 avec le nom de la ligne en donnée associée.
  Essais : rien de lisible dans le fichier ; mauvaise clé, ligne abîmée ou déplacée = `None` ; `write` fait tout ou rien ; `replace` efface le reste.
- `Http` : `Transport` ; 30 s au plus par demande ; une demande peut être coupée ; ne suit pas les redirections.
  Essais : serveur absent = `NetworkError` ; coupée, elle rend la main aussitôt.
- `Engine::open(dir, key, server, listener) -> Result<Arc<Engine>, Failure>`, puis les méthodes de `Client` (`web/src/core/types.ts`) utiles à ce morceau : `account`, `register`, `confirm_code`, `login`, `recover`, `devices`, `disconnect`, `logout`, `delete_account`, `renew_recovery_code`, `invite`, `qr`, `open_invitation`, `pending_invitation`, `forget_invitation`, `accept_invitation`, `set_nickname`, `remove_friend`, `send`, `messages`, `mark_read`, `discard`.
- `set_active(bool)` : en arrière-plan, plus aucune demande. `network_changed()` : jette les connexions et repart.
- `Listener::news(News)`, comme `News` du site.
- `Failure::Refused { code }` : le code de `Error::code`.
  Essais : deux moteurs deviennent amis et s'écrivent ; un message écrit serveur éteint part à son retour ; écrire pendant une longue demande répond en moins d'une seconde ; fermé puis rouvert, tout est là ; déconnecté d'ailleurs, `account` devient nul ; inactif, aucune demande n'arrive au serveur.

### Tâche 2 : l'app démarre

`android/` (Gradle), `Makefile` (`android`, `android-test`), icône, thème, police.

- `cargo ndk` compile `arm64-v8a`, `armeabi-v7a` et `x86_64` ; `uniffi-bindgen` écrit le Kotlin.
- `Vault.kt` : la clé de 32 octets, enveloppée par le Keystore.
- Essai sur l'émulateur : l'app s'ouvre sur « Parle à tes proches, et à eux seuls ».

### Tâche 3 : le compte

Écrans Bienvenue, Créer, Noter le code, Se connecter, Mot de passe oublié, Mon compte (appareils, secrets, déconnexion, suppression).

- Essais sur l'émulateur, contre un vrai serveur : créer un compte, noter le code, fermer et rouvrir ; se connecter ; mauvais mot de passe ; se déconnecter ; supprimer.

### Tâche 4 : les amis et les messages

Écrans Discussions, Ajouter un ami, Invitation, Fiche, Discussion (texte).

- Un lien `https://messagerie.arthurp.fr/#ami/…` ouvre l'app.
- Essais sur l'émulateur, avec un ami joué par un second moteur : ajouter par lien des deux côtés, s'écrire, non lus, plus anciens, surnom, retirer, texte très agrandi, thème sombre.

### Fin

Tous les essais, un relecteur, une passe de corrections, fusion dans `main` en local, `docs/decisions/`, mémoire.
