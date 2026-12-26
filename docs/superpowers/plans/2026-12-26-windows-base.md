# Windows, la base : plan du morceau 13

> **Pour l'exécutant :** superpowers:executing-plans, tâche par tâche. Essai rouge avant le code.

**But :** une vraie app Windows où l'on crée son compte, se connecte, ajoute un ami par lien, et s'écrit.

**Architecture :** le moteur est celui d'Android (`crates/app`), compilé en `messagerie_app.dll` depuis Linux (`cargo xwin`). `uniffi-bindgen-cs` écrit le C# qui lui parle. L'app n'écrit que des écrans, en WinUI 3. Elle se compile et s'essaie sur la machine virtuelle Windows de pve0 (VM 210), pilotée par SSH.

**Outils :** uniffi 0.32.2 (la dernière que le générateur C# comprend, 0.33.0 avant), uniffi-bindgen-cs 0.12.1, cargo-xwin 0.25, .NET 10, Windows App SDK 2.7.2, xUnit et FlaUI pour les essais.

**Conception :** `docs/superpowers/specs/2026-12-22-messagerie-design.md`

## Les morceaux de Windows

13. la base (ce plan) ;
14. discussion complète : photos, vidéos, fichiers, vocaux, réactions, réponses, modifier, supprimer, programmer, éphémères, réglages ;
15. appels audio et visio ;
16. notifications, démarrage avec Windows, connexion par QR code, installation et mises à jour.

## Règles

- Les phrases sont celles du site et d'Android, sauf si elles parlent d'un navigateur ou d'un téléphone. Elles sont dans un seul fichier, `Strings/fr-FR/Resources.resw`.
- Mêmes couleurs, claires et sombres, et même police (Atkinson Hyperlegible Next).
- Une fenêtre large montre la liste à gauche et la discussion à droite ; étroite (moins de 720 points), un seul des deux.
- Tout se fait au clavier : Tab, Entrée pour envoyer, Maj+Entrée pour aller à la ligne, Échap pour revenir.
- Le Narrateur de Windows lit chaque bouton et chaque champ.
- Les données sont dans `%LOCALAPPDATA%\Messagerie`, chiffrées avec une clé que Windows garde pour ce compte Windows (DPAPI).
- Une seule app ouverte à la fois : la relancer ramène sa fenêtre.
- Le code de secours et les mots de passe ne passent pas dans les captures d'écran (`WDA_EXCLUDEFROMCAPTURE`), ni dans le journal.
- L'app n'est pas empaquetée (MSIX) : sans certificat payant, il faudrait que chacun en installe un à la main.
- L'adresse du serveur est fixée à la compilation : `https://messagerie.arthurp.fr`. La version d'essai prend `MESSAGERIE_SERVER`, l'app finale l'ignore.
- Windows 10 version 1809 au minimum, en 64 bits.

## À surveiller

- Le PC sort de veille ou change de réseau : l'app repart tout de suite.
- L'app est tuée pendant la création du compte, ou avant d'avoir noté le code : elle rouvre sur le code.
- Le texte est agrandi à 225 % dans Windows, ou la fenêtre est toute petite : aucun bouton ne disparaît.
- Windows ne sait plus lire la clé (mot de passe du compte Windows remis à zéro) : l'app propose de repartir à neuf, sans planter.
- Un très long nom, un très long mot, des émojis : rien ne sort de sa bulle.

### Tâche 1 : le moteur sous Windows

- `Makefile` : `windows-engine` (la DLL et le C#). `Cargo.toml` : uniffi 0.32.2.
- `windows/run.sh` : copie les sources sur la machine Windows, y lance une commande, rapporte les fichiers.
- Essais : ceux du moteur passent toujours sous Linux ; les essais Android aussi ; `windows/Tests/EngineTest.cs` : ouvrir le moteur, créer un compte contre un vrai serveur, fermer, rouvrir, le retrouver.

### Tâche 2 : l'app démarre

`windows/Messagerie.sln`, `windows/App/` (`App.xaml`, `MainWindow.xaml`, `Vault.cs`, `Session.cs`, `Theme.xaml`, police, icône).

- `Vault` : la clé de 32 octets, scellée par DPAPI. Essais : la même clé après réouverture ; un fichier abîmé est refusé ; `Forget` en fait une neuve.
- Essai à l'écran (FlaUI) : l'app s'ouvre sur « Parle à tes proches, et à eux seuls » ; la relancer n'ouvre pas de deuxième fenêtre.

### Tâche 3 : le compte

Écrans Bienvenue, Créer, Noter le code, Se connecter, Mot de passe oublié, Mon compte (appareils, code de secours, déconnexion, suppression).

- Essais à l'écran, contre un vrai serveur : créer un compte, noter le code, fermer et rouvrir ; tuée avant d'avoir noté le code ; se connecter ; mauvais mot de passe ; se déconnecter ; supprimer.

### Tâche 4 : les amis et les messages

Écrans Discussions, Ajouter un ami (créer un lien, coller un lien), Invitation, Fiche, Discussion (texte).

- Essais à l'écran, avec un ami joué par un second moteur : ajouter par lien des deux côtés, s'écrire, non lus, plus anciens, surnom, retirer, clavier seul, fenêtre étroite, texte agrandi, thème sombre.

### Fin

Tous les essais, un relecteur, une passe de corrections, fusion dans `main` en local, `docs/decisions/`, mémoire.
