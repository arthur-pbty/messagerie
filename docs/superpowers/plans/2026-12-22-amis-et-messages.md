# Amis et messages (étape 1, morceau 2) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Dans le navigateur, ajouter un ami avec un lien de 10 minutes, s'écrire en direct depuis tous ses appareils sans que le serveur puisse lire, retirer un ami, supprimer son compte et refaire son code de secours.

**Architecture:** Chaque amitié est un groupe MLS dont les membres sont les appareils des deux comptes. Un appareil y entre seul, avec l'état public du groupe déposé sur le serveur, après avoir vérifié que chaque membre est certifié par l'un des deux comptes. Le serveur tient un journal numéroté par discussion et garde de chaque message une copie scellée par compte (HPKE) : c'est l'historique. Toute la logique est dans `crates/core`, qui enregistre lui-même son état.

**Tech Stack:** celle du morceau 1, plus OpenMLS 0.9.2, hpke-rs 0.7 et qrcodegen 1.8.

**Spec:** `docs/superpowers/specs/2026-12-22-messagerie-design.md`

## À télécharger

| Quoi | D'où | Taille |
|---|---|---|
| OpenMLS 0.9.2, hpke-rs 0.7 et leurs dépendances (108 paquets, déjà sur le PC depuis l'essai) | crates.io | 8 Mo |
| qrcodegen 1.8, sans dépendance | crates.io | 15 Ko |
| Les 5 000 mots de passe français les plus courants, liste Richelieu (CC BY 4.0) | GitHub, `tarraschk/richelieu` | 38 Ko |

OpenMLS 0.10.0 vient de sortir. On garde 0.9.2 : elle a été essayée, et aucune faille connue ne la touche au 22 décembre 2026. À revoir avant la mise en service.

## Déjà vérifié par un essai jetable, sur PC et en WebAssembly

Entrer seul dans un groupe, à 3 puis 8 appareils ; sauvegarder et recharger ; deux changements simultanés ; exclure un appareil ; revenir après avoir perdu ses clés ; repérer un intrus et revenir en arrière. Dans le navigateur : créer 11 ms, entrer 20 ms, chiffrer ou lire 1 ms. État d'une discussion : 9 Ko à 3 appareils, 25 Ko à 8. Un message : 186 octets.

## Global Constraints

- Les contraintes du plan `2026-12-22-comptes.md` restent valables : `#![forbid(unsafe_code)]`, contextes en `messagerie/v1/…`, secrets effacés et jamais affichés, journal du serveur sans adresse IP, nom, ID ni jeton, textes tutoyés dans `web/src/lib/messages.ts`, aucun autre serveur appelé, utilisable à 360 px, au clavier, au lecteur d'écran, en clair et en sombre.
- Versions : `openmls = "=0.9.2"` (option `js` en WebAssembly), `openmls_rust_crypto`, `openmls_memory_storage` et `openmls_traits` en `0.6`, `hpke-rs = "0.7"` sans options par défaut, `hpke-rs-rust-crypto = "0.7"`, `qrcodegen = "1.8"`.
- MLS : `MLS_128_DHKEMX25519_CHACHA20POLY1305_SHA256_Ed25519`, `MIXED_CIPHERTEXT_WIRE_FORMAT_POLICY`, `padding_size(128)`, `max_past_epochs(0)`, `use_ratchet_tree_extension(true)`.
- Ne jamais modifier `0001_accounts.sql`. Personne n'a encore de compte réel : le format enregistré sur l'appareil peut changer sans reprise.
- À la fin de chaque tâche, `make test` passe. Travail sur la branche `amis-et-messages`.

| Limite | Valeur |
|---|---|
| Lien d'ami | 10 minutes, une fois, 10 actifs par compte ; le 11e remplace le plus ancien |
| Texte | 1 à 4 000 caractères |
| Blocs MLS sur le serveur | effacés après 30 jours ; les copies restent |
| Appareil pas utilisé depuis 6 mois (183 jours) | déconnecté tout seul, sinon les vieux appareils s'accumulent dans chaque discussion |
| Clés d'un appareil dans une discussion | renouvelées avant un envoi s'il y a eu 50 entrées depuis la dernière fois |
| Lecture | 200 entrées d'un coup ; 50 messages par page d'historique |
| Attente de nouveautés | 25 secondes |
| Envois et changements, par compte | 100 d'un coup, puis 1 par seconde |
| Liens créés, par compte | 20 d'un coup, puis 1 toutes les 5 minutes |
| Liens ouverts, par adresse IP | 60 d'un coup, puis 1 toutes les 10 secondes |
| Corps d'une demande | 128 Kio pour `changes` et `messages`, 64 Kio ailleurs |

## Review Focus

1. Quelqu'un sans compte ouvre le lien, s'inscrit, change d'app pour noter son code, et la page se recharge : l'ami est quand même ajouté (tâches 4 et 10).
2. Un téléphone éteint deux mois retrouve tous les messages et peut répondre (tâche 6).
3. Les deux s'écrivent au même instant, ou le réseau coupe en plein envoi : ni perte ni doublon (tâche 6).
4. Un appareil perd ses clés, ou le serveur annonce un membre inventé : la discussion se répare seule, sans chiffrer pour l'intrus (tâches 3 et 6).
5. Le serveur repart d'une sauvegarde de la veille : on continue de s'écrire, même si l'un des deux a déjà réécrit (tâche 6).

## Fichiers

```
crates/proto/src/   ids.rs (+ ConversationId MessageId InvitationId)   api/{mod,account,friends,conversations}.rs
crates/core/src/    storage.rs                               ce que chaque app fournit pour enregistrer
                    content.rs history.rs group.rs           chiffrement d'un message
                    invitation.rs contact.rs conversation.rs amis
                    client/{mod,friends,sync}.rs waiter.rs   logique de l'app
crates/server/src/  conversations.rs cleanup.rs              journal, réveil, ménage
                    routes/{invitations,conversations,changes,account}.rs   migrations/0002_conversations.sql
crates/server/tests/  friends.rs conversations.rs messages.rs waiting.rs
crates/wasm/src/    lib.rs fetch.rs disk.rs
web/src/screens/    Conversations Conversation AddFriend Invited Friend Account RenewCode DeleteAccount (.svelte)
web/tests/          core/conversations.test.ts   e2e/{friends,conversations}.spec.ts
```

### Task 1: Le noyau enregistre lui-même

Aujourd'hui, l'app enregistre après chaque réponse. Avec MLS, il faut enregistrer entre le chiffrement et l'envoi, sinon une app fermée au mauvais moment réutiliserait une clé.

**Files:**
- Create: `crates/core/src/storage.rs`, `crates/wasm/src/disk.rs`
- Modify: `crates/core/src/{client,state,account,error}.rs`, `crates/wasm/src/lib.rs`, `web/src/core/{worker,storage,types,client}.ts`, `web/src/lib/{session.svelte,messages}.ts`
- Test: `crates/server/tests/{client.rs,support/mod.rs}`, `web/tests/core/client.test.ts`

**Interfaces:**
- Produces:

```rust
#[async_trait] pub trait Storage {                                 // ?Send en wasm32, comme Transport
    async fn read(&self, key: &str) -> Option<Zeroizing<Vec<u8>>>;             // None : absent ou abîmé
    async fn write(&self, records: Vec<Record>) -> Result<(), StorageError>;     // tout ou rien
    async fn replace(&self, records: Vec<Record>) -> Result<(), StorageError>;   // efface tout le reste, d'un seul coup
}
pub struct Record { pub key: String, pub value: Option<Zeroizing<Vec<u8>>> }   // None efface
impl<T: Transport, S: Storage> Client<T, S> {
    pub async fn open(transport: T, storage: S) -> Self;
    pub async fn confirm_code(&mut self);
    pub fn unsaved(&self) -> bool;                                 // chaque appel suivant réessaie d'enregistrer
}   // disparaissent : saved, revision, close_replaced
// DeviceState reçoit `certificate: DeviceCertificate`. Clé d'enregistrement : "state". Error::Storage → "storage"
// tests : support::Disk, un Storage en mémoire partagé entre deux Client, avec refuse_writes(bool) et records()
```

- Se déconnecter, perdre sa session ou passer à un autre compte utilise `replace` : rien de l'ancien compte ne reste.
- Dans le navigateur, chaque enregistrement est scellé avec son nom en donnée associée. `open` inscrit un numéro d'onglet au hasard, et chaque écriture le vérifie dans la même transaction : un onglet figé, puis réveillé, ne peut pas écraser ce que le nouveau a enregistré.

- [ ] **Step 1: Écrire les tests** (ceux de `client.rs` passent à la nouvelle interface)

```rust
the_new_session_is_saved_before_the_old_is_closed   // recover : write("state") avant DELETE /v1/devices/{ancien} ; si write échoue, pas de DELETE
a_full_disk_never_hides_the_recovery_code           // write échoue : register réussit, unsaved() ; write remarche : devices() → !unsaved()
a_revoked_session_erases_every_record               // y compris une clé que Client ne connaît pas
recovering_another_account_erases_the_first
```
```ts
'a swapped record is refused'      // deux enregistrements échangés dans IndexedDB → absents
'a frozen tab cannot write over the new one'   // deux DeviceStorage ouverts : le premier est refusé, le second garde ses données
'a full disk is reported'          // écriture IndexedDB refusée → Account.unsaved === true
```

- [ ] **Step 2:** `cargo test -p messagerie-server --test client` → échec de compilation.
- [ ] **Step 3: Implémenter `Storage` et `Client`**, puis `Disk` en WebAssembly et `storage.ts`.
- [ ] **Step 4: Afficher `unsaved`** : « Cet appareil n'a plus de place. Libères-en, sinon l'app oubliera ton compte en se fermant. »
- [ ] **Step 5:** `make test` → tout passe.
- [ ] **Step 6: Commit** « Le noyau enregistre lui-même »

### Task 2: Le contenu d'un message et ses copies

**Files:**
- Create: `crates/core/src/{content,history}.rs`
- Modify: `crates/proto/src/ids.rs`, `crates/core/src/{lib,error}.rs`, `Cargo.toml`

**Interfaces:**
- Produces:

```rust
// proto : 16 octets, écrits en base64url comme DeviceId
pub struct ConversationId; impl ConversationId { pub fn between(a: &AccountId, b: &AccountId) -> Self; }
pub struct MessageId; pub struct InvitationId;
// core
pub enum Content { Text(String), Unknown }                     // Unknown : écrit par une app plus récente
impl Content {
    pub(crate) fn text(text: &str) -> Result<Self, Error>;     // sans les espaces autour ; sinon InvalidMessage
    pub(crate) fn to_bytes(&self) -> Zeroizing<Vec<u8>>;       // CBOR {"kind": "text", "text": …}, complété à un multiple de 128 octets
    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self>;
}
pub(crate) struct HistoryKeys; impl HistoryKeys { pub(crate) fn derive(account_key: &[u8]) -> Self; pub(crate) fn public(&self) -> [u8; 32]; }
pub(crate) struct Label { pub conversation: ConversationId, pub message: MessageId, pub from: AccountId, pub to: AccountId }
pub(crate) fn seal_copy(from: &HistoryKeys, to: &[u8; 32], label: &Label, content: &[u8]) -> Vec<u8>;
pub(crate) fn open_copy(to: &HistoryKeys, from: &[u8; 32], label: &Label, sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>>;
```

`between` : les 16 premiers octets de SHA-256(`messagerie/v1/conversation` ‖ 0 ‖ le plus petit ID ‖ le plus grand). Copies : HPKE en mode Auth, `DhKem25519`, `HkdfSha256`, `ChaCha20Poly1305`, `info` = `messagerie/v1/message/copy`, `aad` = `Label` ; la paire de clés vient de `Key::derive(account_key, "messagerie/v1/account/history")`. Appels relevés pendant l'essai :

```rust
let hpke = Hpke::<HpkeRustCrypto>::new(Mode::Auth, kem, kdf, aead);    let keys = hpke.derive_key_pair(seed)?;
let (enc, sealed) = hpke.seal(to_public, INFO, aad, content, None, None, Some(keys.private_key()))?;    // copie = enc ‖ sealed
hpke.open(enc, keys.private_key(), INFO, aad, sealed, None, None, Some(from_public))?;
```

- [ ] **Step 1: Écrire les tests**

```rust
both_sides_find_the_same_conversation         // between(a, b) == between(b, a), et une valeur calculée à part en Python
a_text_survives_sealing                       // emoji, retours à la ligne, 4 000 caractères
empty_or_too_long_texts_are_refused           // "", " \n ", 4 001 caractères → InvalidMessage
a_newer_kind_of_message_is_recognized         // {"kind": "sticker", "x": 1} → Unknown
length_is_hidden                              // "oui" et "non merci" : même taille une fois scellés
a_copy_only_opens_where_it_belongs            // autre destinataire, expéditeur, message ou discussion, octet changé → None
history_keys_never_change                     // valeur figée : la changer rendrait l'historique illisible
```

- [ ] **Step 2:** `cargo test -p messagerie-core -p messagerie-proto` → échec de compilation.
- [ ] **Step 3: Implémenter.** Même commande → tout passe.
- [ ] **Step 4: Commit** « Contenu des messages et copies scellées »

### Task 3: Une discussion chiffrée entre appareils

**Files:**
- Create: `crates/core/src/group.rs`
- Modify: `Cargo.toml`, `crates/core/{Cargo.toml,src/lib.rs}`

**Interfaces:**
- Consumes: `DeviceState::{device, certificate}`, `ConversationId`, `MessageId`
- Produces:

```rust
pub(crate) struct Person { pub account: AccountId, pub identity_key: [u8; 32] }
pub(crate) struct Change { pub mls: Option<Vec<u8>>, pub group_info: Vec<u8>, pub members: Vec<DeviceId> }   // mls absent pour `start`
pub(crate) enum Read { Message { from: AccountId, id: MessageId, content: Zeroizing<Vec<u8>> }, Changed }
pub(crate) struct Unusable;
impl Group {
    pub(crate) fn start(id: &ConversationId, me: &DeviceState) -> (Self, Change);
    pub(crate) fn join(id: &ConversationId, me: &DeviceState, people: &[Person], group_info: &[u8]) -> Result<(Self, Change), Unusable>;
    pub(crate) fn change(&self, me: &DeviceState, gone: &[DeviceId]) -> Result<(Self, Change), Unusable>;   // exclut `gone` et renouvelle mes clés
    pub(crate) fn encrypt(&mut self, me: &DeviceState, id: &MessageId, content: &[u8]) -> Result<Vec<u8>, Unusable>;
    pub(crate) fn read(&mut self, people: &[Person], mls: &[u8]) -> Result<Read, Unusable>;   // en cas d'erreur, rien ne bouge
    pub(crate) fn to_bytes(&self) -> Zeroizing<Vec<u8>>;
    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self>;
}
```

**Règles**
- L'identité MLS d'un appareil est son `DeviceCertificate`, en CBOR dans un `BasicCredential`. Après chaque entrée ou changement, tous les membres sont vérifiés : certificat signé par la clé d'identité d'une des personnes attendues, clé de signature égale à `device_key`, aucun appareil en double. Sinon `Unusable`.
- L'ID du groupe est `ConversationId` suivi de 16 octets au hasard. `join` vérifie ce début.
- `change` et la lecture d'un changement travaillent sur une copie, gardée seulement en cas de succès : aucun changement n'est jamais « en attente » dans le groupe.
- `join` part toujours d'un stockage vide : OpenMLS 0.9.2 laisserait sinon d'anciennes clés derrière lui.

**Appels OpenMLS qui marchent**, relevés pendant l'essai. `Provider` réunit `RustCrypto` et un `MemoryStorage`, dont le champ public `values` se sauvegarde en CBOR trié.

```rust
MlsGroup::builder().with_group_id(id).ciphersuite(SUITE) /* réglages */ .build(&p, &signer, credential_with_key)?;
group.export_group_info(p.crypto(), &signer, true)?;                       // état public, arbre compris
MlsGroup::external_commit_builder().with_config(join_config).skip_lifetime_validation()   // sans quoi un groupe de plus de 3 mois est refusé
    .build_group(&p, group_info, credential_with_key)?.load_psks(p.storage())?
    .build(p.rand(), p.crypto(), &signer, |_| true)?.finalize(&p)?;        // (groupe, bundle) ; bundle.into_commit()
group.commit_builder().force_self_update(true).propose_removals(places).load_psks(p.storage())?
    .create_group_info(true).use_ratchet_tree_extension(true)
    .build(p.rand(), p.crypto(), &signer, |_| true)?.stage_commit(&p)?;    // bundle.into_messages() → (commit, _, group_info)
group.merge_pending_commit(&p)?;
group.set_aad(message_id); group.create_message(&p, &signer, content)?;    // relu par ProcessedMessage::aad()
group.process_message(&p, message)?;                                       // StagedCommitMessage(c) → merge_staged_commit(&p, *c)
```

- [ ] **Step 1: Écrire les tests**

```rust
several_devices_can_talk                      // 2 appareils et 1 : chacun lit tout, sauf ce qu'il a écrit lui-même
a_message_is_read_once                        // relire → Unusable
a_refused_change_is_forgotten                 // change() abandonné, puis lecture du changement de l'autre → Changed
a_removed_device_reads_nothing_more
a_device_that_lost_its_keys_comes_back        // join avec le même appareil : une seule place dans `members`
an_intruder_is_refused                        // compte étranger, certificat copié sans la clé : join et read → Unusable, le message suivant se lit
a_group_from_another_conversation_is_refused
an_old_group_accepts_new_devices              // clé du créateur valable de 1 600 000 000 à 1 600 100 000
a_group_survives_a_restart                    // from_bytes(to_bytes())
state_does_not_grow                           // 200 messages et 20 changements : moins de 1,2 fois la taille de départ
garbage_does_no_harm                          // octets au hasard, message tronqué → Unusable, le message suivant se lit
```

- [ ] **Step 2:** `cargo test -p messagerie-core group` → échec de compilation.
- [ ] **Step 3: Implémenter `group.rs`.**
- [ ] **Step 4:** même commande → 11 tests passent.
- [ ] **Step 5: Commit** « Discussions chiffrées entre appareils »

### Task 4: Liens et amis

**Files:**
- Create: `crates/core/src/{invitation,contact,conversation}.rs`, `crates/core/src/client/friends.rs`, `crates/server/src/{conversations.rs,routes/{invitations,changes,conversations}.rs}`, `crates/server/migrations/0002_conversations.sql`, `crates/proto/src/api/friends.rs`
- Modify: `crates/server/src/{app,db,limits,error,auth}.rs`, `crates/core/src/{sealed,error}.rs`
- Test: `crates/server/tests/friends.rs`

**Interfaces:**
- Consumes: `HistoryKeys::public`, `ConversationId::between`, `Storage`
- Produces:

```rust
pub struct Invitation { pub secret: String, pub expires_in: i64 }    // secret : 22 caractères, placés après `#ami/`
pub struct Invited { pub secret: String, pub account_id: AccountId, pub name: String }
pub enum Status { Friends, Removed, Left, Deleted }
pub struct Conversation { pub id: ConversationId, pub friend: AccountId, pub status: Status, pub name: String,
                          pub nickname: Option<String>, pub unread: u32, pub verification_code: String, /* … */ }
impl Client {
    pub async fn invite(&mut self) -> Result<Invitation, Error>;
    pub async fn open_invitation(&mut self, secret: &str) -> Result<Invited, Error>;   // sans compte aussi ; gardée sous la clé "invitation"
    pub async fn pending_invitation(&self) -> Option<Invited>;
    pub async fn forget_invitation(&mut self);
    pub async fn accept_invitation(&mut self) -> Result<ConversationId, Error>;
    pub async fn refresh(&mut self) -> Result<(), Error>;        // ce qui a changé, cartes reçues comprises
    pub fn conversations(&self) -> Vec<&Conversation>;           // sans `Left` ; nouveaux amis, puis dernier message d'abord
    pub async fn set_nickname(&mut self, id: &ConversationId, nickname: Option<&str>) -> Result<(), Error>;
    pub async fn remove_friend(&mut self, id: &ConversationId) -> Result<(), Error>;
}
pub fn qr(text: &str) -> Vec<Vec<bool>>;                         // true : noir
// Error += ExpiredInvitation, OwnInvitation, AlreadyFriends, NotFriends. ErrorCode += NotFriends (403), Outdated (409)
// serveur : Session { account_id, device_id }
```

**Routes**

| Route | Entrée | Sortie |
|---|---|---|
| `POST /v1/invitations` | `id`, `card`, `sealed_secret` | `expires_in` |
| `GET /v1/invitations/{id}`, sans session | | `from`, `card`, `expires_in` |
| `POST /v1/invitations/{id}/accept` | `card`, `contact` | |
| `GET /v1/changes?since=V` | | `version`, `complete`, `conversations` |
| `POST /v1/conversations/{id}/contact` | `contact`, `from_card` | |
| `DELETE /v1/conversations/{id}` | | |

Une conversation = `id`, `friend`, `status`, `contact?`, `received? {card, sealed_secret}`, `last_seq`, `unread`, `last?` (tâche 5). Un lien inconnu, expiré ou déjà utilisé donne `expired`.

**Base**

```sql
ALTER TABLE accounts ADD COLUMN version INTEGER NOT NULL DEFAULT 0;
CREATE TABLE invitations   (id BLOB PRIMARY KEY, account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  card BLOB NOT NULL, sealed_secret BLOB NOT NULL, expires_at INTEGER NOT NULL) STRICT;
CREATE TABLE conversations (id BLOB PRIMARY KEY, last_seq INTEGER NOT NULL DEFAULT 0, last_change INTEGER NOT NULL DEFAULT 0,
  group_info BLOB) STRICT;
CREATE TABLE participants  (conversation_id BLOB NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
  account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  friend_id TEXT NOT NULL,                                       -- sans lien : le compte de l'ami peut disparaître
  status TEXT NOT NULL CHECK (status IN ('friends', 'removed', 'left', 'deleted')),
  contact BLOB, card BLOB, sealed_secret BLOB, read_seq INTEGER NOT NULL DEFAULT 0, version INTEGER NOT NULL,
  PRIMARY KEY (conversation_id, account_id)) STRICT;
CREATE TABLE group_members (conversation_id BLOB NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
  device_id BLOB NOT NULL, PRIMARY KEY (conversation_id, device_id)) STRICT;
CREATE TABLE entries       (conversation_id BLOB NOT NULL REFERENCES conversations(id) ON DELETE CASCADE, seq INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('start', 'change', 'message')), account_id TEXT NOT NULL, device_id BLOB NOT NULL,
  message_id BLOB, mls BLOB, created_at INTEGER NOT NULL,
  PRIMARY KEY (conversation_id, seq), UNIQUE (conversation_id, message_id)) STRICT;
CREATE TABLE copies        (conversation_id BLOB NOT NULL, seq INTEGER NOT NULL,
  account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE, content BLOB NOT NULL,
  PRIMARY KEY (conversation_id, seq, account_id),
  FOREIGN KEY (conversation_id, seq) REFERENCES entries(conversation_id, seq) ON DELETE CASCADE) STRICT;
```

**Règles**
- *Carte* = `account_id`, `name`, `identity_key`, `history_key`, en CBOR complété à 320 octets, scellée par le secret du lien (`messagerie/v1/invitation/inviter` ou `…/invitee`). `InvitationId` = 16 premiers octets de `Key::derive(secret, "messagerie/v1/invitation/id")`. Le secret est aussi déposé scellé par la clé de compte, pour que tous les appareils de l'inviteur puissent ouvrir la carte de l'autre.
- *Fiche* = `name`, `nickname`, `identity_key`, `history_key`, complétée à 512 octets, scellée par la clé de compte (`messagerie/v1/contact/<ID de l'ami>`). Elle fige les clés de l'ami.
- Une carte reçue illisible, ou qui n'annonce pas l'ID donné par le serveur : l'amitié est retirée aussitôt. `from_card` signale une fiche tirée d'une carte : sans effet si un autre appareil l'a déjà traitée, pour ne pas écraser un surnom.
- Toute modification augmente `accounts.version` et la recopie dans la ligne `participants` touchée. `changes` rend les lignes plus récentes que `since`. Si `since` vaut 0 ou dépasse la version du serveur, il rend tout, avec `complete`. L'app n'enregistre pas sa liste d'amis : elle la redemande en entier à l'ouverture.
- Retirer un ami : ma ligne passe à `left`, sans fiche ni copies ; la sienne à `removed`. Un nouveau lien remet les deux à `friends`, garde le surnom, et ma lecture repart du dernier message. Quand plus personne ne garde la discussion, ses entrées et l'état du groupe sont effacés, `last_change` revient à 0, et la numérotation continue.
- Accepter un lien alors qu'on est déjà amis (deux liens croisés) l'use sans rien changer d'autre. `accept_invitation` qui reçoit `expired` regarde d'abord si l'ami est déjà là : la première réponse a pu se perdre.
- *Code de vérification* : 12 groupes de 5 chiffres, comme Signal, 6 par personne, le plus petit ID d'abord. La moitié d'une personne vient de SHA-256(`messagerie/v1/verification-code` ‖ `account_id` ‖ `identity_key` ‖ `history_key`) : 6 paquets de 5 octets, chacun modulo 100 000. Des chiffres, pour ne jamais ressembler au code de secours.

- [ ] **Step 1: Écrire les tests**

```rust
a_link_makes_friends_on_both_sides            // nom et ID justes des deux côtés
a_link_works_once                             // ouvert par deux personnes, accepté par la première → ExpiredInvitation pour l'autre
a_link_lasts_10_minutes                       // 599 s → Ok, 601 s → ExpiredInvitation
someone_without_an_account_can_open_a_link    // open avant register ; pending_invitation() après réouverture ; accept après register
my_own_link_and_a_friend_s_link_stay_valid    // OwnInvitation, AlreadyFriends ; le lien marche encore pour une autre personne
a_lost_answer_does_not_lose_the_friend        // accept reçu mais réponse perdue, second essai → Ok
every_device_learns_about_a_friend            // y compris si celui qui a créé le lien reste éteint
the_eleventh_link_replaces_the_oldest
the_server_never_sees_names_nor_secrets       // nom, surnom, secret : absents des demandes et de la base
a_server_cannot_swap_cards                    // carte d'un autre lien, ou celle de l'inviteur, mise dans la base → amitié retirée
removing_a_friend                             // chez moi : absent ; chez l'autre : Removed, avec le nom
friends_again                                 // même ConversationId, Friends des deux côtés
crossed_links_make_one_friendship             // chacun accepte le lien de l'autre
a_nickname_reaches_my_other_devices           // et une carte traitée en retard ne l'efface pas
verification_codes_match                      // égaux des deux côtés ; différents dès qu'une clé change
```

- [ ] **Step 2:** `cargo test -p messagerie-server --test friends` → échec de compilation.
- [ ] **Step 3: Implémenter le serveur, puis le noyau.**
- [ ] **Step 4:** même commande → 15 tests passent.
- [ ] **Step 5: Commit** « Liens et amis »

### Task 5: Le journal des discussions sur le serveur

**Files:**
- Create: `crates/proto/src/api/conversations.rs`, `crates/server/src/cleanup.rs`
- Modify: `crates/server/src/{conversations,app,main,limits}.rs`, `crates/server/src/routes/{conversations,changes}.rs`
- Test: `crates/server/tests/conversations.rs`

**Interfaces:**
- Consumes: les tables et `Session` de la tâche 4
- Produces: `app()` rend maintenant `App { pub router: Router, … }`, avec `pub async fn cleanup(&self)`. `main` l'appelle au démarrage puis toutes les heures, et les tests par `TestServer::cleanup()`

| Route | Entrée | Sortie |
|---|---|---|
| `GET /v1/conversations/{id}/group` | | `last_seq`, `group_info?` |
| `POST /v1/conversations/{id}/changes` | `kind`, `after`, `mls?`, `group_info`, `members` | `seq` |
| `POST /v1/conversations/{id}/messages` | `message_id`, `last_change`, `mls`, `copies` (ID de compte → bloc) | `seq`, `at` |
| `GET /v1/conversations/{id}/entries?after=S` | | `entries`, `more`, `last_seq`, `last_change`, `gone` |
| `GET /v1/conversations/{id}/messages?before=S` | | `entries` (récents d'abord), `more` |
| `POST /v1/conversations/{id}/read` | `seq` | |

Une entrée = `seq`, `kind`, `from`, `device_id`, `message_id?`, `mls?`, `copy?` (la mienne), `at`.

**Règles**
- Un changement n'est accepté que si `after` est le dernier numéro : celui qui change les clés a tout lu. Pour entrer, `after` est le `last_seq` donné par `group`. Le changement remplace `group_info` et `group_members`.
- Un message n'est accepté que si `last_change` est à jour et si aucun appareil de `group_members` n'a été déconnecté. `gone` donne la liste de ces appareils à exclure. Il faut exactement une copie par participant.
- Sinon `outdated`, et rien n'est écrit. En `removed` ou `deleted`, on lit mais écrire donne `not_friends`. En `left`, ou hors de la discussion : `not_found`.
- Un `message_id` déjà reçu du même compte rend le `seq` d'origine, avant toute autre vérification.
- `cleanup` vide `mls` après 30 jours, efface les liens expirés et déconnecte les appareils pas vus depuis 183 jours.

- [ ] **Step 1: Écrire les tests**

```rust
entries_are_numbered_in_order
a_change_needs_everything_read                // `after` en retard → outdated
a_message_needs_the_current_keys              // `last_change` en retard → outdated
a_disconnected_device_must_be_excluded_first  // outdated et `gone` = [lui] ; après un changement sans lui → accepté
sending_twice_keeps_one_message               // même seq, une seule ligne, même après un changement de clés
every_participant_gets_a_copy                 // copie manquante, en trop ou pour un étranger → invalid_request
strangers_see_nothing                         // les six routes → not_found
no_writing_without_friendship                 // removed → not_friends, lecture possible
unread_messages_are_counted                   // 3 reçus → 3 ; read(2e) → 1 ; read(1er) → 1 ; les miens ne comptent pas
old_blocks_are_erased                         // +30 jours et cleanup : `mls` vide, copies gardées, liens expirés effacés
forgotten_devices_are_disconnected            // pas vu depuis 182 jours → gardé ; 184 jours → SessionRevoked, et dans `gone`
the_longest_message_fits                      // 4 000 emojis acceptés ; 129 Kio → invalid_request
sending_is_limited                            // le 101e → rate_limited ; 1 s plus tard → accepté
```

- [ ] **Step 2:** `cargo test -p messagerie-server --test conversations` → échec de compilation.
- [ ] **Step 3: Implémenter.** Même commande → 13 tests passent.
- [ ] **Step 4: Commit** « Journal des discussions »

### Task 6: Envoyer et recevoir

**Files:**
- Create: `crates/core/src/client/sync.rs`
- Modify: `crates/core/src/{conversation,client/mod,error}.rs`
- Test: `crates/server/tests/{messages.rs,support/mod.rs}`

**Interfaces:**
- Consumes: `Group`, `seal_copy`, `open_copy`, `Content`, `Storage`, les routes de la tâche 5
- Produces:

```rust
pub struct Message { pub id: MessageId, pub seq: Option<u64>, pub from_me: bool, pub at: Option<i64>, pub body: Body, pub state: SendState }
pub enum Body { Text(String), Unknown, Unreadable }
pub enum SendState { Sent, Pending, Refused }
pub struct Update { pub messages: Vec<(ConversationId, Message)>, pub reload: Vec<ConversationId>, pub more: bool }
pub struct Page { pub messages: Vec<Message>, pub more: bool }                // du plus ancien au plus récent
impl Client {
    pub async fn compose(&mut self, id: &ConversationId, text: &str) -> Result<Message, Error>;   // enregistre, sans réseau ; NotFriends si on ne l'est plus
    pub async fn sync(&mut self) -> Result<Update, Error>;       // une étape : la liste (`refresh`), ou une seule discussion
    pub async fn messages(&mut self, id: &ConversationId, before: Option<u64>) -> Result<Page, Error>;   // sans `before` : avec ceux en attente
    pub async fn mark_read(&mut self, id: &ConversationId) -> Result<(), Error>;
    pub async fn discard(&mut self, id: &ConversationId, message: &MessageId) -> Result<(), Error>;      // un message Refused
}
// Conversation += last: Option<Message>
```

Enregistré sous `conversation/<id>` : `device`, `group`, `seq` (dernière entrée lue), `last_change`, `changed_at` (mon dernier changement), `outbox`. Si `device` n'est plus cet appareil, le groupe est ignoré et la file gardée.

**Une étape sur une discussion**, reprise au début sur `outdated`. Après 5 fois : `Error::Server`, la discussion reste à faire et ses messages `Pending`.

```
1. Sans groupe utilisable : GET group, `join`, envoyer le changement.
   Rien sur le serveur, ou `join` refuse : `start` s'il y a un message à envoyer, sinon continuer sans groupe.
   Plus amis : continuer sans groupe.
   Puis seq = le numéro reçu, ou last_seq sans groupe. La discussion va dans `reload`.
2. GET entries?after=seq. Dans l'ordre :
   message de cet appareil → le retirer de la file, le lire dans la copie
   autre message           → le lire avec le groupe (même expéditeur et même numéro que l'entrée), sinon dans la copie, sinon Unreadable
   changement              → l'appliquer
3. Oublier le groupe et revenir en 1 si : `start`, changement illisible ou fait par cet appareil, `more`, last_seq < seq,
   ou last_change qui n'est pas le mien une fois tout lu.
4. Enregistrer groupe, seq et file en une écriture. Si elle échoue : montrer les messages reçus, ne rien envoyer.
5. File non vide. Plus amis, ou réponse `not_friends` : tout passe en Refused.
   Sinon, si `gone` n'est pas vide ou si seq - changed_at ≥ 50, envoyer d'abord un changement.
   Puis, pour chaque message : chiffrer, enregistrer, envoyer avec une copie par compte.
```

- [ ] **Step 1: Écrire les tests**

```rust
a_message_reaches_every_device                // 2 appareils chacun, dans les deux sens, une seule fois
the_server_learns_nothing                     // texte absent des demandes et de la base ; ni ID, ni discussion, ni jeton dans le journal
history_opens_on_a_new_device                 // connecté après 60 messages : 50, puis 10, dans l'ordre
a_phone_off_for_two_months                    // 40 messages, +61 jours, cleanup : tout est lisible, il répond, l'autre le lit
both_write_at_once                            // 20 tours croisés : mêmes messages, même ordre, aucun doublon
a_cut_while_sending                           // avant puis après réception par le serveur : un exemplaire, Sent
closing_between_saving_and_sending            // app rouverte depuis Storage : le message part une fois
nothing_leaves_unsaved                        // write échoue pendant compose : Error::Storage, rien en file ; pendant sync : aucun POST, toujours Pending
a_disconnected_device_is_shut_out             // jeton refusé ; les blocs MLS suivants ne s'ouvrent pas avec son état
lost_keys_heal                                // `conversation/<id>` effacé, puis abîmé : on s'écrit encore
a_forged_member_is_never_trusted              // changement et group_info d'un intrus mis dans la base : rien n'est chiffré pour lui, la discussion repart
a_restored_backup                             // base ramenée 5 entrées en arrière, dont un changement de clés : on s'écrit dans les deux sens,
                                              // y compris si l'un a déjà envoyé 10 messages quand l'autre revient
the_first_messages_wait_for_the_friend        // l'inviteur est éteint : il lit tout en revenant
refused_messages_stay_visible                 // retiré pendant l'envoi : Refused, encore là après réouverture, discard l'efface
a_new_device_after_the_friendship             // l'ami m'a retiré, je connecte un appareil : historique lisible, aucune erreur
keys_are_renewed                              // 50 entrées sans changement de sa part : le 51e envoi change ses clés
a_new_password_keeps_waiting_messages         // recover avec un message Pending : il part
nothing_is_lost_in_a_storm                    // 4 appareils, 300 actions au hasard (écrire, couper, fermer, rouvrir, disque plein, clés perdues,
                                              // déconnecter), 30 tirages rejouables : partout les mêmes messages, chacun une fois
```

- [ ] **Step 2:** `cargo test -p messagerie-server --test messages` → échec de compilation.
- [ ] **Step 3: Implémenter.** Même commande, 20 fois de suite → 18 tests passent à chaque fois.
- [ ] **Step 4: Commit** « Envoyer et recevoir »

### Task 7: En direct

**Files:**
- Create: `crates/core/src/waiter.rs`
- Modify: `crates/server/src/{conversations,app,main}.rs`, `crates/server/src/routes/{changes,devices}.rs`
- Test: `crates/server/tests/waiting.rs`

**Interfaces:**
- Produces: `GET /v1/wait?since=V` → `version`, et

```rust
impl<T: Transport + Clone, S: Storage> Client<T, S> { pub fn waiter(&self) -> Option<Waiter<T>>; }   // None sans compte
impl<T: Transport> Waiter<T> { pub async fn wait(&self) -> Result<(), Error>; }                     // séparé, pour ne pas bloquer Client
```

Une version différente de `since`, dans un sens ou dans l'autre, répond aussitôt. Un seul signal `tokio::sync::watch` réveille toutes les attentes, et chacune relit sa version dans la base. S'abonner avant de lire la base, sinon un message arrivé entre les deux attendrait 25 secondes. À l'arrêt, `main` laisse 5 secondes aux demandes en cours.

- [ ] **Step 1: Écrire les tests**

```rust
a_message_wakes_the_friend_at_once            // moins d'une seconde
nothing_new_answers_after_25_seconds          // horloge de tokio en pause
news_from_just_before_is_not_missed           // changement avant l'attente → réponse immédiate
a_disconnected_device_is_told_at_once         // SessionRevoked pendant l'attente
```

- [ ] **Step 2:** `cargo test -p messagerie-server --test waiting` → échec de compilation.
- [ ] **Step 3: Implémenter**, puis vérifier à la main qu'un serveur avec une attente ouverte s'arrête en moins de 6 secondes.
- [ ] **Step 4:** même commande → 4 tests passent.
- [ ] **Step 5: Commit** « Nouveautés en direct »

### Task 8: Supprimer son compte, refaire son code de secours

**Files:**
- Create: `crates/server/src/routes/account.rs`
- Modify: `crates/core/src/{account,vault,state,client/mod}.rs`, `crates/server/src/{app,conversations}.rs`, `crates/proto/src/api/account.rs`
- Test: `crates/server/tests/accounts.rs`

**Interfaces:**
- Consumes: `login/start` et `login/finish`, qui donnent le ticket ; `Vault::seal`
- Produces:

| Route, avec session | Entrée |
|---|---|
| `POST /v1/account/delete` | `ticket` |
| `POST /v1/account/recovery` | `ticket`, `vault: SealedVault`, `recovery_proof` |

```rust
impl Client {
    pub async fn delete_account(&mut self, password: &str) -> Result<(), Error>;
    pub async fn renew_recovery_code(&mut self, password: &str) -> Result<(), Error>;   // le nouveau est dans unconfirmed_code
}
// DeviceState += recovery_in_doubt: bool, enregistré à true avant l'envoi, remis à false par la réponse
```

Le ticket doit être celui du compte de la session. Supprimer un compte efface tout ce qui lui appartient, copies comprises. Chez ses amis, la discussion passe à `deleted` et reste lisible.

- [ ] **Step 1: Écrire les tests**

```rust
deleting_needs_the_password                   // mauvais → InvalidCredentials, compte intact
a_deleted_account_is_gone                     // compte, appareils, fiches, liens et copies effacés ; connexion → InvalidCredentials ; autres appareils → SessionRevoked
friends_keep_the_conversation                 // Deleted, messages lisibles, compose → NotFriends
a_new_code_replaces_the_old_one               // ancien → InvalidCredentials ; nouveau et mot de passe → Ok
a_cut_during_the_change_is_remembered         // réponse perdue : recovery_in_doubt après réouverture ; refaire → false, et le dernier code marche
a_ticket_only_serves_its_own_account
```

- [ ] **Step 2:** `cargo test -p messagerie-server --test accounts` → les nouveaux échouent.
- [ ] **Step 3: Implémenter.** Même commande → tout passe.
- [ ] **Step 4: Commit** « Supprimer son compte, refaire son code de secours »

### Task 9: Amis et messages dans le navigateur

**Files:**
- Modify: `crates/wasm/src/lib.rs`, `web/src/core/{types,client,worker}.ts`
- Test: `web/tests/core/conversations.test.ts`, `web/tests/e2e/built.spec.ts`

**Interfaces:**
- Consumes: tout `Client`, `Waiter`, `qr`
- Produces:

```ts
export type Message = { id: string; seq: number | null; fromMe: boolean; at: number | null;
  kind: 'text' | 'unknown' | 'unreadable'; text: string; state: 'sent' | 'pending' | 'refused' };
export type Conversation = { id: string; friend: string; status: 'friends' | 'removed' | 'deleted'; name: string;
  nickname: string | null; unread: number; last: Message | null; verificationCode: string };
export type News = { conversations: Conversation[]; messages: { conversation: string; message: Message }[]; reload: string[]; online: boolean };
export interface Client {   // en plus de l'existant
  onNews(callback: (news: News) => void): void;
  invite(): Promise<{ secret: string; expiresIn: number }>;   qr(text: string): Promise<boolean[][]>;
  openInvitation(secret: string): Promise<Invited>;           pendingInvitation(): Promise<Invited | null>;
  forgetInvitation(): Promise<void>;                          acceptInvitation(): Promise<string>;      // ID de la discussion
  setNickname(id: string, nickname: string | null): Promise<void>;   removeFriend(id: string): Promise<void>;
  send(id: string, text: string): Promise<Message>;           // répond dès que le message est enregistré ici
  messages(id: string, before?: number): Promise<{ messages: Message[]; more: boolean }>;
  markRead(id: string): Promise<void>;                        discard(id: string, message: string): Promise<void>;
  deleteAccount(password: string): Promise<void>;             renewRecoveryCode(password: string): Promise<Account>;
}
export type Invited = { secret: string; id: string; name: string };
// Account += recoveryInDoubt: boolean
```

Le Worker suit les nouveautés seul : `sync` jusqu'à `more === false`, puis `wait`, hors de la file d'appels. En cas d'échec, il réessaie après 1, 2, 5, 10, puis 30 secondes, et aussitôt au retour du réseau, au retour sur l'onglet ou quand on écrit. Après une inscription ou une connexion, `navigator.storage.persist()`.

- [ ] **Step 1: Écrire les tests**

```ts
'a message arrives without asking'                    // second compte : un `Core` créé dans le test
'a message written offline leaves when the network is back'
'conversations survive a reload'
'another tab takes over with the waiting messages'
'nothing readable is stored'                          // texte, nom de l'ami, secret du lien
'a revoked session stops everything'                  // plus aucune demande ensuite
'the browser is asked to keep the data'
'first load stays under 700 KB'                       // au lieu de 500 : le chiffrement des messages s'ajoute
```

- [ ] **Step 2:** `mise exec -- pnpm --dir web test:core` → les nouveaux échouent.
- [ ] **Step 3: Implémenter.** Noter dans le commit la taille compressée du noyau.
- [ ] **Step 4:** même commande, puis `make test` → tout passe.
- [ ] **Step 5: Commit** « Amis et messages dans le navigateur »

### Task 10: Écrans des amis et du compte

**Files:**
- Create: `web/src/screens/{Conversations,AddFriend,Invited,Friend,RenewCode,DeleteAccount}.svelte`, `web/src/parts/{QrCode,Confirm}.svelte`
- Rename: `web/src/screens/Home.svelte` → `Account.svelte`
- Modify: `web/src/App.svelte`, `web/src/lib/{session.svelte,messages}.ts`
- Test: `web/tests/e2e/{friends.spec.ts,steps.ts,accounts.spec.ts}`

| Adresse | Écran | | Adresse | Écran |
|---|---|---|---|---|
| (vide) | discussions | | `#ajouter` | créer un lien |
| `#discussion/<id>` | discussion | | `#ami/<secret>` | lien reçu |
| `#discussion/<id>/fiche` | fiche de l'ami | | `#compte`, `#compte/code`, `#compte/supprimer` | compte |

Utiliser le skill `frontend-design`, dans le style déjà en place. L'image d'un ami est la doublure d'enveloppe dessinée à partir de son ID (`lining.ts`).

**Décisions**
- `Conversations` est l'accueil : les amis, « Ajouter un ami » et « Mon compte ». Jusqu'à la tâche 11, `#discussion/<id>` montre la fiche.
- Le lien est `location.origin`, puis `/#ami/`, puis le secret. Il est remplacé dans l'adresse dès sa lecture, pour ne pas rester dans l'historique du navigateur.
- Aucun nom dans le titre de l'onglet, pour la même raison : `Title` sépare le titre affiché et celui de l'onglet.
- Un onglet ouvert par un lien prend la main tout seul sur celui où l'app était ouverte.
- Lien reçu : l'écran montre le nom et l'ID de la personne. Avec un compte : « Accepter » et « Refuser ». Sans compte : « Créer un compte » et « J'ai déjà un compte ». L'ami est ajouté dès que le compte est ouvert, avant même de noter le code : ce temps ne compte pas dans les 10 minutes.
- Au lancement, une invitation gardée mais expirée est oubliée sans rien dire.
- `AddFriend` montre le lien, le QR code, le temps restant, « Copier », et « Partager » là où `navigator.share` existe. Quand l'ami accepte, sa discussion s'ouvre. Déjà amis : la discussion s'ouvre aussi.
- La fiche montre l'ID, le surnom, le code de vérification et « Retirer ». Si on n'est plus amis, « Supprimer la discussion » à la place.

**Textes imposés**

| Où | Texte |
|---|---|
| Aucun ami | Il n'y a encore personne ici. Ajoute quelqu'un pour commencer à discuter. |
| Lien créé | Envoie ce lien à une seule personne. Il marche une fois, pendant 10 minutes. |
| `expired_invitation` | Ce lien ne marche plus : il a déjà servi, ou ses 10 minutes sont passées. Demande un nouveau lien à la personne qui te l'a envoyé. |
| Expiré pendant l'inscription | Ton compte est prêt, mais le lien de {nom} n'était plus valable. Demande-lui un nouveau lien. |
| `own_invitation` | C'est ton propre lien. Envoie-le à la personne que tu veux ajouter. |
| Lien reçu, sans compte | {nom} t'invite à discuter. Crée ton compte et vous serez amis. |
| Retirer, confirmation | Retirer {nom} ? La discussion disparaîtra de tous tes appareils. {nom} gardera la sienne, mais ne pourra plus t'écrire. |
| Supprimer la discussion, confirmation | Supprimer la discussion avec {nom} ? Elle disparaîtra de tous tes appareils. |
| Code de vérification | Compare ces chiffres avec ceux de {nom}, côte à côte ou de vive voix. S'ils sont identiques, personne ne s'est glissé entre vous. |
| Refaire son code | Ton ancien code de secours ne marchera plus. |
| `recoveryInDoubt` | Le changement de code de secours a été coupé : l'ancien ne marche peut-être plus. Refais-en un maintenant. |
| Supprimer, confirmation | Ton compte, tes discussions et ta liste d'amis seront effacés pour toujours. Tes amis garderont les messages que tu leur as envoyés. |

- [ ] **Step 1: Écrire les tests**

```ts
'a link makes two people friends'                     // deux navigateurs ; chacun voit l'autre, sans recharger
'someone without an account signs up and is added'    // le nom de l'inviteur est affiché avant l'inscription
'reloading during sign-up keeps the invitation'       // rechargé sur l'écran du code : l'ami est là ensuite
'a link opened in a second tab takes over by itself'
'refusing a link leaves it usable'                    // par la même personne, plus tard
'a used, expired or own link is explained'
'no secret in the address, no name in the tab title'
'a nickname replaces the name'
'removing a friend asks first'
'a new recovery code replaces the old one'
'deleting the account needs the password'
'usable at 360 px and with keyboard only'             // lien créé puis accepté sans souris
```

- [ ] **Step 2:** `mise exec -- pnpm --dir web test:e2e --trace off` → les nouveaux échouent.
- [ ] **Step 3: Implémenter les écrans.**
- [ ] **Step 4:** même commande, puis `pnpm --dir web check` → tout passe.
- [ ] **Step 5: Regarder chaque écran** en clair, en sombre et à 360 px, et corriger ce qui cloche.
- [ ] **Step 6: Commit** « Écrans des amis et du compte »

### Task 11: Écrans des discussions

**Files:**
- Create: `web/src/screens/Conversation.svelte`, `web/src/parts/{Bubble,Composer}.svelte`, `web/src/lib/dates.ts`
- Modify: `web/src/{App,screens/Conversations}.svelte`, `web/src/lib/{session.svelte,messages}.ts`
- Test: `web/tests/e2e/conversations.spec.ts`, `web/tests/core/text.test.ts`

Une colonne sur téléphone, liste et discussion côte à côte à partir de 800 px. Utiliser le skill `frontend-design`.

**Décisions**
- Entrée envoie et Maj+Entrée va à la ligne ; sur un écran tactile, Entrée va à la ligne et le bouton envoie.
- Une discussion affichée et visible est marquée comme lue. Le nombre de non-lus est dans la liste et dans le titre de l'onglet : « (2) Messagerie ».
- Deux amis affichés sous le même nom : leur ID apparaît sous le nom.
- Un nouveau message ne fait pas défiler la page si on lit plus haut ; un bouton ramène en bas.

**Textes imposés**

| Où | Texte |
|---|---|
| Discussion vide | Vous êtes amis. Écris le premier message. |
| En attente | Partira dès que la connexion revient |
| `refused` | Pas envoyé : vous n'êtes plus amis. |
| `removed` | Vous n'êtes plus amis. Tu peux relire la discussion, mais plus y écrire. |
| `deleted` | Ce compte n'existe plus. Tu peux relire la discussion, mais plus y écrire. |
| `unknown` | Ce message demande une version plus récente de l'app. |
| `unreadable` | Ce message est illisible. |

- [ ] **Step 1: Écrire les tests**

```ts
'two people talk live'                                // sans recharger, moins de 3 secondes
'a conversation opens on the last message, older ones on demand'   // 60 messages
'waiting and refused messages look different'
'unread messages are counted, in the list and in the tab title'
'two friends with the same name can be told apart'
'Enter sends, Shift+Enter starts a new line'
'text appears exactly as written'                     // <b>, retours à la ligne ; un lien de 300 caractères ne déborde pas à 360 px
'reading older messages is not interrupted'
'a removed friend sees why writing is impossible'
'usable at 360 px, with keyboard only and a screen reader'   // role="log", nouveaux messages annoncés
```

- [ ] **Step 2:** `mise exec -- pnpm --dir web test:e2e --trace off` → les nouveaux échouent.
- [ ] **Step 3: Implémenter les écrans.**
- [ ] **Step 4:** même commande, puis `pnpm --dir web check` → tout passe.
- [ ] **Step 5: Regarder chaque écran** en clair, en sombre, à 360 px et à 1 280 px, et corriger ce qui cloche.
- [ ] **Step 6: Commit** « Écrans des discussions »

### Task 12: Avant d'inviter la famille

**Files:**
- Create: `crates/core/src/common-passwords.txt`
- Modify: `crates/core/src/password.rs`, `crates/server/src/{db,app}.rs`, `web/src/App.svelte`, `README.md`, `docs/superpowers/specs/2026-12-22-messagerie-design.md`
- Test: les fichiers voisins, `web/tests/e2e/built.spec.ts`

**Mots de passe.** Le nom et le mot de passe sont comparés sans majuscules, accents, ni chiffres ou ponctuation au début et à la fin. `common-passwords.txt` contient les mots de Richelieu ainsi réduits, d'au moins 4 lettres, triés et sans doublon, avec la source et la licence en tête.

- [ ] **Step 1: Écrire les tests**

```rust
common_french_passwords_are_refused           // qsdfghjklm, Marseille13, Camille2012!, « Zoe2010!!! » et « 2010zoé2010 » pour Zoé ; acceptés : « trois chats dorment », « quatre chiens courent »
the_database_is_private_in_an_existing_folder // dossier en 0755 : messagerie.db, -wal et -shm en 0600
a_forgotten_proxy_setting_is_reported_once    // X-Forwarded-For sans MESSAGERIE_TRUST_PROXY : un avertissement, sans adresse
```
```ts
'a slow start says so'                        // après une seconde : « Ouverture… »
'whole journey works on the built site'       // étendu : lien, inscription de l'ami, message, réponse, suppression du compte
'no blocked content and no other server'      // sur ce même parcours
```

- [ ] **Step 2:** `make test` → les nouveaux échouent.
- [ ] **Step 3: Implémenter.**
- [ ] **Step 4: Écrire la documentation.** README : ce qui marche, le réglage du proxy et ce qui arrive si on l'oublie, la source de la liste. Conception : « Refaire un code de secours », ce qui se passe quand on retire un ami ou supprime un compte. Choix faits en codant : un nouveau fichier dans `docs/decisions/`, et les défauts corrigés retirés de celui des comptes.
- [ ] **Step 5:** `make build && make test` → tout passe.
- [ ] **Step 6: Commit** « Prêt à inviter la famille »

## Pas dans ce morceau

- Morceau 3 : réactions, suppression, modification, réponses, photos, fichiers, vocaux, messages éphémères, « lu », « en train d'écrire », liens cliquables, réglage qui désactive les copies, place maximale par compte.
- Morceau 5 : notifications quand l'app est fermée, protections contre les abus à grande échelle, relecture de sécurité.

## Limites connues

- Un serveur piraté peut cacher qu'un appareil a été déconnecté, retarder des messages, mentir sur leur heure ou faire revenir un ami retiré. Il ne peut ni les lire, ni en inventer, sauf en livrant un site piégé : la version web reste le maillon faible, comme dit dans la conception.
- Quelqu'un qui a à la fois un téléphone volé et une copie du serveur lit l'historique, même si ce téléphone a été déconnecté : la clé de compte est restée dessus. À traiter à la relecture de sécurité.
- Safari efface ce qu'un site a enregistré quand on ne le visite pas pendant 7 jours. Il faut alors se reconnecter avec l'ID et le mot de passe ; l'historique revient grâce aux copies. À vérifier avant la mise en service : si ajouter le site à l'écran d'accueil l'évite.
- Un ami qui trafique son app peut envoyer un texte et en laisser un autre dans l'historique.
