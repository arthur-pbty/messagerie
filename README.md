# Messagerie

Une messagerie privée pour les amis et la famille. Un compte se crée avec un nom
et un mot de passe. Les messages, les noms et les noms d'appareils sont chiffrés
sur l'appareil : le serveur garde des identifiants et des blocs illisibles.

Fait : comptes, connexion, récupération et liste des appareils, dans le
navigateur. La suite est dans
[la conception](docs/superpowers/specs/2026-12-22-messagerie-design.md).

## Commandes

Il faut [Rust](https://rustup.rs), [mise](https://mise.jdx.dev) et Google Chrome
pour les tests.

| Commande | Effet |
|---|---|
| `make setup` | installe les outils du projet, sans droits administrateur |
| `make dev` | lance l'app sur http://localhost:5173, avec ses données dans `data/` |
| `make test` | vérifie la mise en forme, le code et tous les tests |
| `make build` | construit le serveur (`target/release/messagerie-server`) et le site (`web/dist`) |

## Lancer le serveur

| Variable | Rôle |
|---|---|
| `MESSAGERIE_DATA` | dossier des données, obligatoire |
| `MESSAGERIE_WEB_DIR` | dossier du site ; sans elle, le serveur ne livre que l'API |
| `MESSAGERIE_LISTEN` | adresse d'écoute, `127.0.0.1:8080` par défaut |
| `MESSAGERIE_TRUST_PROXY` | `oui` seulement derrière un proxy, qui donne alors l'adresse des visiteurs |

```bash
MESSAGERIE_DATA=data MESSAGERIE_WEB_DIR=web/dist target/release/messagerie-server
```

Toutes les données tiennent dans `messagerie.db`, dans le dossier des données.
Ce fichier contient aussi les clés du serveur : sans lui, plus personne ne peut
se connecter. Pour le copier pendant que le serveur tourne :

```bash
sqlite3 data/messagerie.db ".backup copie.db"
```

Hors de `localhost`, le site ne marche qu'en HTTPS, avec un proxy devant.

## Où est quoi

| Dossier | Contenu |
|---|---|
| `crates/core` | toute la logique du client : chiffrement, compte, appareils |
| `crates/proto` | ce que le client et le serveur s'échangent |
| `crates/server` | le serveur |
| `crates/wasm` | le client, rendu utilisable par un navigateur |
| `web` | les écrans |
