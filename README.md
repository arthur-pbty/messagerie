# Messagerie

Une messagerie privée pour les amis et la famille. Un compte se crée avec un nom
et un mot de passe. Les messages, les noms et les noms d'appareils sont chiffrés
sur l'appareil : le serveur garde des identifiants et des blocs illisibles.

Fait, dans le navigateur et dans l'app Android :

- comptes : inscription, connexion sur plusieurs appareils, liste des appareils,
  code de secours, suppression du compte ;
- amis : lien ou QR code valable 10 minutes et une seule fois, surnom, code de
  vérification, retrait ;
- messages texte : en direct, écrits hors ligne, historique sur un nouvel
  appareil, nombre de non-lus ;
- discussion : photos, vidéos, fichiers et vocaux, réactions, réponses,
  modification, suppression pour soi ou pour tous ;
- messages programmés : ils partent à l'heure, même app fermée ;
- appels audio et visio à deux ;
- « lu » et « écrit… », à activer si on veut ; messages éphémères ; durée pendant
  laquelle le serveur garde les messages ;
- notifications, même app fermée : elles disent s'il y a un message ou un appel, jamais
  de qui ;
- connexion d'un nouvel appareil par QR code, lu avec l'app Android.

L'app Windows fait tout cela aussi, sauf lire un QR code : elle montre le sien au téléphone.

L'app Linux est en cours. Il lui manque les vocaux, la lecture des vidéos et les appels.

La suite est dans
[la conception](docs/superpowers/specs/2026-12-22-messagerie-design.md), et ce qui
a été décidé en codant dans [`docs/decisions`](docs/decisions).

## Commandes

Il faut [Rust](https://rustup.rs), [mise](https://mise.jdx.dev) et Google Chrome
pour les tests.

| Commande | Effet |
|---|---|
| `make setup` | installe les outils du projet, sans droits administrateur |
| `make dev` | lance l'app sur http://localhost:5173, avec ses données dans `data/` |
| `make test` | vérifie la mise en forme, le code et tous les tests |
| `make relay` | télécharge le relais d'appels dans `target/relay`, pour que les tests l'essaient aussi |
| `make android` | construit l'app Android, pas encore signée |
| `make android-test` | essaie l'app Android sur un téléphone virtuel |
| `make android-publish` | signe l'app et la prépare pour le site, dans `target/android.tar.gz` |
| `make windows-engine` | construit le moteur de l'app Windows, depuis Linux |
| `make windows-test` | essaie l'app Windows, ici puis sur une machine Windows |
| `make windows-publish` | construit l'app et son installateur, les signe et les prépare pour le site, dans `target/windows.tar.gz` |
| `make linux` | construit l'app Linux, dans `target/app/messagerie` |
| `make linux-publish` | construit l'app Linux, la signe et la prépare pour le site, dans `target/linux.tar.gz` |
| `make linux-test` | essaie l'app Linux, dans un bureau à part |
| `make build` | construit le serveur (`target/release/messagerie-server`) et le site (`web/dist`) |

## Lancer le serveur

| Variable | Rôle |
|---|---|
| `MESSAGERIE_DATA` | dossier des données, obligatoire |
| `MESSAGERIE_WEB_DIR` | dossier du site ; sans elle, le serveur ne livre que l'API |
| `MESSAGERIE_LISTEN` | adresse d'écoute, `127.0.0.1:8080` par défaut |
| `MESSAGERIE_ACCOUNT_BYTES` | place permise aux fichiers de chaque compte, en octets, 5 Gio par défaut |
| `MESSAGERIE_RELAY` | adresses du relais d'appels, séparées par des virgules, comme `turn:relais.exemple.fr:3478` |
| `MESSAGERIE_RELAY_SECRET` | le secret partagé avec le relais (`static-auth-secret` de coturn) |
| `MESSAGERIE_RESERVE_BYTES` | place que les fichiers laissent toujours libre sur le disque, en octets, 2 Gio par défaut |
| `MESSAGERIE_SITE` | l'adresse du site, comme `https://messagerie.exemple.fr` ; sans elle, pas de notification |
| `MESSAGERIE_TRUST_PROXY` | l'adresse IP du proxy, qui donne alors celle des visiteurs ; `oui` les croit tous |

```bash
MESSAGERIE_DATA=data MESSAGERIE_WEB_DIR=web/dist target/release/messagerie-server
```

Toutes les données tiennent dans `messagerie.db`, dans le dossier des données.
Ce fichier contient aussi les clés du serveur : sans lui, plus personne ne peut
se connecter. Pour le copier pendant que le serveur tourne :

```bash
sqlite3 data/messagerie.db ".backup copie.db"
```

Les photos et les fichiers y sont aussi, chiffrés. Le fichier ne rétrécit pas quand
on en efface : la place libérée resservira.

Un message programmé part à l'heure de l'ordinateur du serveur, qui doit donc être
juste. Si le serveur était éteint à ce moment-là, il part au redémarrage.

Le relais d'appels est [coturn](https://github.com/coturn/coturn), réglé avec
`use-auth-secret`. Sans lui, les appels se font en direct, et certains réseaux,
mobiles surtout, ne se joignent pas. Il ne transporte que du chiffré.

Hors de `localhost`, le site ne marche qu'en HTTPS, avec un proxy devant.

**Avec un proxy, il faut son adresse dans `MESSAGERIE_TRUST_PROXY`.** Le serveur limite les
essais de mot de passe par adresse. Sans ce réglage, tous les visiteurs ont
l'adresse du proxy : quelques essais ratés de l'un bloqueraient tous les autres.
Si le réglage semble oublié, le serveur l'écrit une fois dans son journal.

Sans proxy, il ne faut pas ce réglage. Et `oui` ne va que si personne d'autre que le
proxy ne peut joindre le serveur : n'importe qui pourrait sinon s'inventer une adresse à
chaque essai. Le proxy doit écrire l'adresse du visiteur à la fin de
`X-Forwarded-For`, comme le fait Caddy, et laisser 25 secondes au serveur pour
répondre : les apps attendent ainsi les nouveaux messages.

Les fichiers d'une vraie installation sont dans [`deploy`](deploy) : le service, ses
réglages et ceux du relais d'appels.

## Publier l'app Android

Il faut le SDK d'Android dans `~/Android/Sdk`, ou à l'adresse que donne `ANDROID_HOME`.

```bash
MESSAGERIE_KEY=chemin/de/la/cle make android-publish
tar xzf target/android.tar.gz -C dossier/du/site
```

Le site propose alors l'app aux téléphones Android, et l'app déjà installée annonce la
nouvelle version dans la journée. Le numéro de version est le nombre de changements
enregistrés dans Git : publier toujours depuis `main`.

**La clé ne se remplace pas.** Android refuse une mise à jour signée par une autre : sans
elle, tout le monde devrait désinstaller l'app, puis se reconnecter.

## Publier l'app Windows

Il faut la machine Windows de la section suivante, allumée, et la commande `zstd`.

```bash
MESSAGERIE_KEY=chemin/de/la/cle make windows-publish
tar xzf target/windows.tar.gz -C dossier/du/site
```

Le site propose alors l'app aux ordinateurs Windows, et l'app déjà installée annonce la
nouvelle version dans l'heure. Le numéro de version se compte comme pour Android, et **la clé
est la même** : l'app en porte l'autre moitié, dans `windows/App/Place.cs`, et refuse ce
qu'une autre a signé.

## Publier l'app Linux

```sh
MESSAGERIE_KEY=chemin/de/la/cle make linux-publish
tar xzf target/linux.tar.gz -C dossier/du/site
```

Le site la propose aux ordinateurs Linux, et l'app installée annonce la nouvelle version dans
l'heure. Version et clé sont celles des autres apps ; l'autre moitié de la clé est dans
`linux/src/ui/mod.rs`. L'app demande GTK 4.18 et libadwaita 1.7 : Debian 13, Ubuntu 26.04 ou
Fedora 42 au moins.

## Essayer l'app Windows

Son moteur se compile ici ; ses écrans, sur une machine Windows 11 jointe par SSH, avec le
SDK de .NET 10 et une session ouverte. Son adresse va dans `WINDOWS_MACHINE`, la clé SSH
dans `WINDOWS_KEY`. `windows/run.sh` sans rien dit ce qu'il sait faire.

L'app finale ne connaît que le vrai serveur. Pour qu'un essai ne le touche jamais, le
fichier `hosts` de cette machine mène `messagerie.arthurp.fr` à `127.0.0.1` :
`windows/run.sh release` refuse de continuer sinon. Il installe l'app, la met à jour et la
désinstalle, **et efface ce qu'elle gardait** : à ne lancer que sur une machine d'essai.

## Essayer l'app Linux

Il faut GTK 4.18, libadwaita 1.7 et libsecret, ou plus récents. Les essais demandent aussi
`sway`, `wtype`, `wl-clipboard`, `grim`, `gnome-keyring`, `at-spi2-core` et `python-gobject`.

Ils se servent de l'app comme un lecteur d'écran, chacun dans un bureau invisible avec son
propre trousseau. Leurs images vont dans `target/tmp/desk`. Avec `MESSAGERIE_SERVER`, la
version d'essai parle à un autre serveur ; l'app finale l'ignore.

## Où est quoi

| Dossier | Contenu |
|---|---|
| `crates/core` | toute la logique du client : chiffrement, compte, messages, fichiers |
| `crates/proto` | ce que le client et le serveur s'échangent |
| `crates/server` | le serveur |
| `crates/wasm` | le client, rendu utilisable par un navigateur |
| `crates/app` | le client, rendu utilisable par une app installée |
| `crates/setup` | l'installateur de l'app Windows |
| `web` | les écrans du site |
| `android` | l'app Android |
| `windows` | l'app Windows |
| `linux` | l'app Linux |

## Ce qui vient d'ailleurs

`crates/core/src/common-passwords.txt`, la liste des mots de passe refusés, est
tirée de [Richelieu](https://github.com/tarraschk/richelieu), de Maxime
Alay-Eddine et Paul Barbaste, sous licence
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/deed.fr). Les mots y ont
été réduits à leurs lettres, sans majuscules ni accents, et les doublons retirés.
