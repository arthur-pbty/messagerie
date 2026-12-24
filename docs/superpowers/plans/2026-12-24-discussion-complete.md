# Discussion complète (étape 1, morceau 3) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Dans une discussion, envoyer des photos, des vidéos, des fichiers et des vocaux, réagir, répondre, modifier, supprimer pour soi ou pour tous, et programmer un message qui partira même app fermée.

**Architecture:** Une réaction, une modification ou une suppression est une entrée du journal qui en désigne une autre (`about`). Le serveur met alors à jour la copie de l'historique : la modification et la suppression la remplacent, la réaction s'y attache. L'historique reste donc une simple liste de messages. Un fichier est chiffré par morceaux dans l'app avec une clé à usage unique, puis envoyé à côté du message, qui transporte cette clé. Un message programmé est une paire de copies scellées que le serveur garde, puis inscrit dans le journal à l'heure dite : les apps savent déjà lire une entrée qui n'a que sa copie.

**Tech Stack:** celle du morceau 2, sans rien ajouter. Dans le navigateur : `MediaRecorder`, `createImageBitmap`, `OffscreenCanvas`.

**Spec:** `docs/superpowers/specs/2026-12-22-messagerie-design.md`

## À télécharger

Rien.

## Déjà vérifié par un essai jetable, dans Chrome et SQLite

- Vocal : Chrome sous Linux enregistre en MP4/Opus et en WebM/Opus, 10 Ko pour 3 secondes. Le MP4 donne sa durée, le WebM répond `Infinity` ; on peut avancer dans les deux. La durée voyage donc dans le message.
- Photo de 4 000 × 3 000 tournée, avec un texte témoin dans ses EXIF : ramenée à 1 920 × 2 560 et redressée en 182 ms dans un Worker, le témoin a disparu. Aperçu de 24 pixels : 861 octets.
- 100 Mo en morceaux de 1 Mio dans SQLite, réglé comme le serveur : 1,1 s pour écrire, 27 ms au pire par morceau ; 0,1 s pour lire ; 0,5 s pour effacer.

## Global Constraints

- Les contraintes des plans `2026-12-22-comptes.md` et `2026-12-22-amis-et-messages.md` restent valables.
- Ne jamais modifier `0001_accounts.sql` ni `0002_conversations.sql` : tout va dans `0003_discussion.sql`. Personne n'a encore de compte réel : le format des messages et de l'appareil peut changer sans reprise.
- Aucune nouvelle bibliothèque, ni Rust ni npm.
- Tout nouvel appel du Worker est classé : `LOCAL` (sans réseau), `REPEATABLE` (refaisable sans autre effet), ou ni l'un ni l'autre. Un transfert de fichier ne passe jamais par la file `alone`.
- Un fichier reçu ne s'ouvre jamais comme une page : images limitées à JPEG, PNG, GIF et WebP, tout le reste téléchargé en `application/octet-stream`.
- À la fin de chaque tâche, `make test` passe. Travail sur la branche `discussion-complete`.

| Limite | Valeur |
|---|---|
| Un fichier | 100 Mio ; 1 pièce jointe par message, 10 choisies d'un coup |
| Place par compte | 5 Gio (`MESSAGERIE_ACCOUNT_BYTES`) : ses fichiers dont il garde encore le message |
| Morceau de fichier | 1 Mio + 16 octets ; taille totale complétée à un multiple de 64 Kio |
| Fichier envoyé sans son message | effacé après 7 jours |
| Photo | 2 560 pixels au plus grand côté, JPEG à 85 % ; aperçu de 24 pixels, 4 Kio au plus |
| Affichée sans toucher | image de 10 Mio au plus |
| Vocal | 15 minutes, 32 kbit/s, 48 barres |
| Réaction | une par personne et par message, 40 octets au plus |
| Messages programmés | 100 par compte, entre 1 minute et 366 jours à l'avance |
| Modification | sans limite de temps, texte seulement |

## Review Focus

1. Le réseau coupe, ou la page se ferme, pendant l'envoi d'une photo : l'envoi reprend, ou l'app prévient ; jamais de message sans sa photo (tâches 5 et 6).
2. Un message programmé quand le serveur était éteint, l'ami retiré entre-temps, ou modifié à la seconde où il part : une fois au plus, jamais après avoir été annulé (tâche 9).
3. Un fichier piégé : page web nommée `photo.jpg`, nom avec `../` ou qui s'écrit à l'envers, dimensions absurdes (tâches 5 et 7).
4. Un message supprimé pour tous pendant que l'autre est hors ligne, y répond ou y réagit : plus aucun contenu nulle part, et rien ne se bloque (tâches 1 et 2).
5. Micro refusé, photo illisible par ce navigateur, plus de place : une phrase claire, et ce qui était écrit reste là (tâches 7 et 8).

## Fichiers

```
crates/proto/src/     ids.rs (+ FileId)   api/{conversations,files,scheduled,mod}.rs
crates/core/src/      content.rs message.rs history.rs thread.rs   réactions, modifications, pièces jointes
                      attachment.rs transfer.rs                    chiffrer, envoyer et recevoir un fichier
                      client/{messages,scheduled,sync}.rs
crates/server/src/    journal.rs amend.rs                          ce qui change un message déjà là
                      files.rs scheduled.rs                        routes/{conversations,files,scheduled}.rs
                      migrations/0003_discussion.sql
crates/server/tests/  amend.rs files.rs scheduled.rs messages.rs conversations.rs
crates/wasm/src/      lib.rs fetch.rs
web/src/core/         worker.ts client.ts types.ts transfers.ts
web/src/lib/          thread.svelte.ts messages.ts links.ts pictures.ts recorder.svelte.ts files.svelte.ts
web/src/parts/        Bubble Actions Reactions Quote Attachment Picture Player Recorder Schedule Composer (.svelte)
web/src/screens/      Conversation Scheduled Account (.svelte)
web/tests/            core/{changes,transfers,pictures,links}.test.ts   e2e/{discussion,files,voice,scheduled}.spec.ts
```

### Task 1: Le serveur change un message déjà là

**Files:**
- Create: `crates/server/migrations/0003_discussion.sql`, `crates/server/src/amend.rs`
- Modify: `crates/proto/src/api/{conversations,friends,mod}.rs`, `crates/server/src/{db,journal,conversations,app}.rs`, `crates/server/src/routes/conversations.rs`
- Test: `crates/server/tests/amend.rs`

**Interfaces:**
- Produces:

```rust
pub enum AboutKind { Reaction, Edit, Deletion }
pub struct About { pub message: MessageId, pub kind: AboutKind }
// NewMessage + `about: Option<About>` ; Entry + `about: Option<MessageId>`, `reactions: Vec<SealedReaction>`
pub struct SealedReaction { pub from: AccountId, pub copy: Bytes }
// ListedConversation + `revision: u64` : change quand ce compte a changé ce que le journal ne dit pas
// ErrorCode + MessageGone
DELETE /v1/conversations/{id}/messages/{message}     // pour soi
GET    /v1/conversations/{id}/messages?ids=a,b,c      // 50 au plus, → History, pour les citations
```
```sql
ALTER TABLE entries ADD COLUMN about BLOB;                              -- le message concerné
ALTER TABLE entries ADD COLUMN erased INTEGER NOT NULL DEFAULT 0;       -- supprimé pour tous
ALTER TABLE participants ADD COLUMN revision INTEGER NOT NULL DEFAULT 0;
CREATE TABLE reactions (conversation_id, seq, account_id, author_id, content,
    PRIMARY KEY (conversation_id, seq, account_id, author_id),
    FOREIGN KEY (conversation_id, seq, account_id) REFERENCES copies ON DELETE CASCADE) STRICT;
```

- Une entrée avec `about` n'a jamais de ligne dans `copies` et ne compte pas comme non lue.
- `Edit` et `Deletion` : par l'auteur seulement. Les copies reçues remplacent celles du message, seulement là où il en reste une : un message effacé pour soi ne revient pas. Le bloc MLS du message, et ceux de ses modifications précédentes, sont effacés.
- `Deletion` efface aussi les réactions et marque `erased`. Ensuite, toute entrée sur ce message donne `MessageGone`, comme sur un message inconnu ou dont on n'a plus de copie.
- `Reaction` : remplace la précédente du même auteur.
- Effacer pour soi : retire sa copie, augmente `revision`, réveille ses autres appareils, pas ceux de l'ami.

- [ ] **Step 1: Écrire les tests**

```rust
an_edit_replaces_both_copies                  // history : une seule entrée, à sa place, avec la nouvelle copie ; mls de l'ancienne à NULL
a_deletion_leaves_nothing_readable            // aucune des copies, réactions ni blocs MLS d'avant dans aucune table
only_the_author_can_edit_or_delete            // l'ami : invalid_request, rien ne change
one_reaction_per_person                       // deux de suite : la seconde reste ; une de chacun : deux
reacting_is_not_an_unread_message
nothing_applies_to_a_deleted_message          // edit, réaction, seconde suppression : message_gone
erasing_for_oneself_spares_the_friend         // history sans lui d'un côté, avec de l'autre ; revision + 1 d'un seul côté
an_edit_does_not_bring_back_an_erased_message
quoted_messages_are_found_by_id               // inconnus ignorés ; 51 : invalid_request ; un étranger : not_found
sending_a_change_twice_applies_it_once
a_morceau_2_database_is_upgraded              // base créée avec 0001 et 0002 seulement, un message dedans : toujours là
```

- [ ] **Step 2:** `cargo test -p messagerie-server --test amend` → échec de compilation, puis échecs.
- [ ] **Step 3: Implémenter** `amend::apply(db, id, session, about, copies) -> Result<(), ApiError>`, appelé par `journal::send` dans la même transaction, et les deux routes.
- [ ] **Step 4:** même commande, puis `cargo test --workspace` → tout passe.
- [ ] **Step 5: Commit** « Le serveur change un message déjà là »

### Task 2: Réagir, répondre, modifier, supprimer dans le noyau

**Files:**
- Modify: `crates/core/src/{content,message,history,thread,conversation,error,lib}.rs`, `crates/core/src/client/{messages,sync}.rs`, `crates/wasm/src/lib.rs`
- Test: les fichiers voisins, `crates/server/tests/messages.rs`

**Interfaces:**
- Consumes: tâche 1.
- Produces:

```rust
pub(crate) enum Content {
    Text { text: String, reply_to: Option<MessageId> },
    Reaction { to: MessageId, emoji: Option<String> },                    // None : retirée
    Edit { to: MessageId, text: String, reply_to: Option<MessageId> },
    Deletion { to: MessageId },
    Unknown,
}
pub struct Draft { pub text: String, pub reply_to: Option<MessageId> }   // tâche 5 : + file ; tâche 9 : + at
pub enum Body { Text { text: String, edited: bool }, Deleted, Unknown, Unreadable }
// Message + `reply_to: Option<MessageId>`, `reactions: Vec<Reaction>` ; pub struct Reaction { pub from_me: bool, pub emoji: String }
pub struct Change { pub message: MessageId, pub from_me: bool, pub what: Changed }
pub enum Changed { Reaction(Option<String>), Edited(String), Deleted }
// Update + `changes: Vec<(ConversationId, Change)>`
impl Client {
    pub async fn compose(&mut self, id: &ConversationId, draft: Draft) -> Result<Message, Error>;
    pub async fn react(&mut self, id, to: &MessageId, emoji: Option<&str>) -> Result<(), Error>;
    pub async fn edit(&mut self, id, to: &MessageId, text: &str, reply_to: Option<MessageId>) -> Result<(), Error>;
    pub async fn delete_for_all(&mut self, id, to: &MessageId) -> Result<(), Error>;
    pub async fn delete_for_me(&mut self, id, message: &MessageId) -> Result<(), Error>;   // demande le réseau
    pub async fn find(&mut self, id, messages: &[MessageId]) -> Result<Vec<Message>, Error>;
}
```

- `react`, `edit` et `delete_for_all` passent par la boîte d'envoi : ils marchent hors ligne et partent dans l'ordre.
- Le même contenu scellé sert au groupe et aux copies. Celle d'un `Edit` ou d'un `Deletion` est liée au message visé, puisqu'elle prend sa place : lue à la place d'un message, elle doit désigner ce message, sinon elle est illisible. Celle d'une réaction a son propre contexte, `messagerie/v1/reaction/copy`.
- `MessageGone` : l'action quitte la boîte d'envoi et la discussion est à relire. Rien ne reste bloqué derrière.
- Une entrée avec `about` dont le bloc MLS manque : discussion à relire. Une entrée sans `about` et sans copie : effacée par nous depuis un autre appareil, donc pas montrée.
- `revision` a changé : discussion à relire.
- Emoji : 1 à 40 octets, sans lettre, espace ni caractère de contrôle ; sinon `InvalidMessage` à l'envoi, ignoré à la réception.

- [ ] **Step 1: Écrire les tests**

```rust
// content.rs, history.rs
a_reaction_is_an_emoji                        // ok : 👍 👨‍👩‍👧 1️⃣ 🇫🇷 ; refusés : « ok », «   », 41 octets
a_copy_moved_to_another_message_is_unreadable // Edit de A servi à la place de B ; copie de message servie comme réaction
// messages.rs, avec deux apps par personne
a_reaction_reaches_every_device               // et se retrouve en relisant ; la retirer aussi
a_reply_finds_its_message                     // `reply_to`, puis `find`
an_edit_shows_everywhere                      // en direct et en relisant ; edited ; le dernier message de la liste suit
a_deleted_message_is_gone_everywhere          // Body::Deleted ; plus aucune trace dans la base
changes_made_offline_leave_in_order           // écrire, modifier un ancien, réagir : au retour du réseau, tout est là
a_reaction_to_a_deleted_message_blocks_nothing   // supprimé entre-temps : la suite de la boîte d'envoi part
a_device_off_for_two_months_sees_the_final_text  // modifié deux fois, puis blocs MLS effacés
a_message_edited_before_being_read_is_read_once  // l'appareil n'avait lu ni l'un ni l'autre ; ses clés suivent toujours
erasing_on_one_device_erases_on_the_other
storms_end_the_same_everywhere                // étendu : réactions, modifications et suppressions au milieu des coupures
```

- [ ] **Step 2:** `cargo test -p messagerie-core && cargo test -p messagerie-server --test messages` → échec.
- [ ] **Step 3: Implémenter.**
- [ ] **Step 4:** même commande, puis `STORMS=100 cargo test -p messagerie-server --test messages storms` → tout passe.
- [ ] **Step 5: Commit** « Réactions, réponses, modification et suppression »

### Task 3: Réagir, répondre, modifier, supprimer à l'écran

**Files:**
- Create: `web/src/lib/links.ts`, `web/src/parts/{Actions,Reactions,Quote}.svelte`
- Modify: `web/src/core/{worker,client,types}.ts`, `web/src/lib/{thread.svelte,session.svelte,messages}.ts`, `web/src/parts/{Bubble,Composer}.svelte`, `web/src/screens/{Conversation,Conversations}.svelte`
- Test: `web/tests/core/{changes,links}.test.ts`, `web/tests/e2e/discussion.spec.ts`

**Interfaces:**
- Consumes: tâche 2.
- Produces:

```ts
type Message = { …; kind: 'text' | 'deleted' | 'unknown' | 'unreadable'; edited: boolean; replyTo: string | null; reactions: { fromMe: boolean; emoji: string }[] };
type Change = { message: string; fromMe: boolean } & ({ kind: 'reaction'; emoji: string | null } | { kind: 'edited'; text: string } | { kind: 'deleted' });
type News = { …; changes: { conversation: string; change: Change }[] };
type Draft = { text: string; replyTo?: string };
interface Client {
  send(id: string, draft: Draft): Promise<Message>;                          // LOCAL
  react(id: string, message: string, emoji: string | null): Promise<void>;   // LOCAL
  edit(id: string, message: string, text: string, replyTo: string | null): Promise<void>;   // LOCAL
  deleteForAll(id: string, message: string): Promise<void>;                  // LOCAL
  deleteForMe(id: string, message: string): Promise<void>;                   // REPEATABLE
  find(id: string, messages: string[]): Promise<Message[]>;                  // REPEATABLE
}
export function parts(text: string): (string | { href: string })[];   // links.ts
```

- `Thread` montre l'action tout de suite. Il n'applique une modification ou une suppression que si son auteur est celui du message.
- **Bouton « Actions »** (⋯) à côté de chaque message envoyé, visible au survol, au clavier, et toujours dans le lecteur d'écran. Sur un écran tactile, toucher le message l'ouvre. C'est un `<dialog>` : en bas de l'écran sur un téléphone, à côté du message ailleurs.
- Contenu : 👍 ❤️ 😂 😮 😢 🙏 puis « Autre » (un champ qui prend l'emoji du clavier), « Répondre », « Copier », « Modifier » (son propre texte), « Supprimer ».
- « Supprimer » demande : « Pour moi » ou, pour ses propres messages, « Pour tous ». Texte, avec le nom de l'ami : « Pour tous : il disparaît aussi chez Zoé, qui a pu le lire avant. »
- Répondre ou modifier : un bandeau au-dessus du champ, avec une croix ; Échap annule. Modifier garde de côté ce qui était en cours d'écriture.
- Toucher une citation mène au message, en chargeant les pages d'avant s'il le faut. Message cité supprimé : « Message supprimé ». Introuvable : « Message d'avant ».
- Sous un message modifié : « modifié ». À la place d'un message supprimé : « Message supprimé ».
- Liens : seulement `http://` et `https://`, sans la ponctuation finale, dans un nouvel onglet, `rel="noopener noreferrer"`.

- [ ] **Step 1: Écrire les tests**

```ts
// links.test.ts
'links are found, and nothing else'   // « Voir https://a.fr/x?y=1. » ; (https://a.fr/b_(c)) ; javascript:, data:, « a.fr » : du texte
// changes.test.ts
'a change by someone else is ignored' // edited et deleted dont fromMe ne va pas avec le message
'a change to a message not loaded yet is harmless'
// discussion.spec.ts
'react, change and remove'            // en direct chez l'autre, sans recharger
'reply, and follow the quote to an old message'      // cité 60 messages plus haut
'edit keeps the unfinished text'
'delete for me, delete for all'       // l'autre voit « Message supprimé » ; après rechargement aussi
'actions work with a keyboard, a finger and a screen reader'
'a link opens elsewhere without a trace'   // autre onglet, sans Referer ni window.opener
'long names, many reactions, 360 px'
```

- [ ] **Step 2:** `mise exec -- pnpm --dir web test:core && mise exec -- pnpm --dir web exec playwright test --trace off discussion` → échec.
- [ ] **Step 3: Implémenter.**
- [ ] **Step 4:** même commande, puis `pnpm --dir web check` → tout passe.
- [ ] **Step 5: Regarder** chaque état en clair, en sombre, à 360 px et à 1 280 px, et corriger.
- [ ] **Step 6: Commit** « Réagir, répondre, modifier et supprimer »

### Task 4: Le serveur garde des fichiers

**Files:**
- Create: `crates/proto/src/api/files.rs`, `crates/server/src/files.rs`, `crates/server/src/routes/files.rs`
- Modify: `crates/proto/src/{ids,api/mod}.rs`, `crates/server/src/{app,config,cleanup,journal,amend,conversations}.rs`, `crates/server/migrations/0003_discussion.sql`, `README.md`
- Test: `crates/server/tests/files.rs`

**Interfaces:**
- Consumes: tâche 1.
- Produces:

```rust
pub struct FileId;                                                  // 16 octets
pub const CHUNK_BYTES: u64 = 1024 * 1024 + 16;                      // chiffré
pub struct NewFile { pub size: u64 }  pub struct FileCreated { pub id: FileId }  pub struct StorageUse { pub used: u64, pub limit: u64 }
// NewMessage + `file: Option<FileId>` ; ErrorCode + StorageFull, FileGone
POST /v1/conversations/{id}/files        NewFile → FileCreated
POST /v1/files/{id}/{place}              octets bruts → 204
GET  /v1/files/{id}/{place}              → octets bruts
GET  /v1/account/storage                 → StorageUse
```
```sql
CREATE TABLE files (id BLOB PRIMARY KEY, conversation_id BLOB NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    account_id TEXT NOT NULL, size INTEGER NOT NULL, message_id BLOB, created_at INTEGER NOT NULL) STRICT;
CREATE TABLE chunks (file_id BLOB NOT NULL REFERENCES files (id) ON DELETE CASCADE, place INTEGER NOT NULL,
    content BLOB NOT NULL, PRIMARY KEY (file_id, place)) STRICT;
```

- La place est réservée à la création : `size` compte tout de suite. Chaque morceau doit avoir exactement la taille attendue ; envoyé deux fois, le premier reste.
- Écrire : le propriétaire, tant que `message_id` est vide. Lire : les participants qui n'ont pas quitté la discussion.
- Envoyer le message rattache le fichier. Incomplet, inconnu, d'un autre ou déjà rattaché : `FileGone`, et le message ne part pas.
- `files::sweep(db, conversation)` efface les fichiers dont plus personne n'a le message. Appelé après une suppression, un départ, un compte supprimé. Un compte supprimé perd aussi ses fichiers sans message ; ceux des messages reçus par ses amis restent.
- Le ménage efface les fichiers sans message après 7 jours.

- [ ] **Step 1: Écrire les tests**

```rust
a_file_comes_back_intact                      // 2,5 Mio : 3 morceaux
chunks_have_exact_sizes                       // trop court, trop long, place inconnue : invalid_request
a_message_never_leaves_without_its_file       // un morceau manque : file_gone, rien dans le journal
a_file_belongs_to_one_message_and_one_sender
strangers_cannot_read_a_file                  // ni après avoir quitté la discussion
deleting_for_all_erases_the_file              // plus aucun morceau dans la base
a_file_stays_while_someone_has_it             // effacé pour soi d'un côté : l'autre le lit ; des deux : effacé
a_deleted_account_leaves_its_photos_to_friends
the_account_limit_is_enforced                 // storage_full ; supprimer pour tous rend la place ; effacer pour soi aussi
an_abandoned_upload_is_erased_after_a_week
others_are_served_during_a_long_upload        // 100 Mio en morceaux ; un message d'un autre compte répond en moins d'une seconde
```

- [ ] **Step 2:** `cargo test -p messagerie-server --test files` → échec.
- [ ] **Step 3: Implémenter.** Limite de corps à `CHUNK_BYTES` sur la seule route des morceaux. `MESSAGERIE_ACCOUNT_BYTES` dans `config.rs` et le README.
- [ ] **Step 4:** même commande, puis `cargo test --workspace` → tout passe.
- [ ] **Step 5: Commit** « Le serveur garde des fichiers chiffrés »

### Task 5: Chiffrer, envoyer et recevoir un fichier

**Files:**
- Create: `crates/core/src/{attachment,transfer}.rs`
- Modify: `crates/core/src/{content,message,thread,transport,error,lib}.rs`, `crates/core/src/client/{mod,messages,sync}.rs`, `crates/wasm/src/{lib,fetch}.rs`
- Test: les fichiers voisins, `crates/server/tests/files.rs`

**Interfaces:**
- Consumes: tâches 2 et 4.
- Produces:

```rust
pub struct Attachment { pub id: FileId, pub key: FileKey, pub size: u64, pub name: String, pub kind: AttachmentKind }
pub enum AttachmentKind {
    Image { format: ImageFormat, width: u32, height: u32, preview: Vec<u8> },   // ImageFormat : Jpeg, Png, Gif, Webp
    Video { width: u32, height: u32, preview: Vec<u8> },
    Voice { seconds: u32, bars: Vec<u8> },
    File,                                                                        // aussi pour un genre inconnu
}
// Content + File { file: Attachment, text: String, reply_to } ; Body + File { file, text } ; Draft + `file: Option<Attachment>`
// SendState + Lost : son fichier n'est plus sur le serveur
pub struct Transfers<T>;                       // comme Waiter : son propre transport, l'app reste libre
impl<T, S> Client<T, S> { pub fn transfers<W: Transport>(&self, transport: W) -> Option<Transfers<W>>; }
impl<T: Transport> Transfers<T> {
    pub async fn start(&self, id: &ConversationId, size: u64) -> Result<Upload, Error>;   // Error::FileTooLarge avant tout envoi
    pub async fn push(&self, upload: &mut Upload, bytes: &[u8]) -> Result<(), Error>;     // CLEAR_CHUNK (1 Mio), sauf le dernier
    pub async fn resend(&self, upload: &mut Upload) -> Result<(), Error>;                 // après Error::Network : les mêmes octets
    pub fn finish(upload: Upload, name: &str, kind: AttachmentKind) -> Result<Attachment, Error>;
    pub async fn pull(&self, file: &Attachment, place: u32) -> Result<Zeroizing<Vec<u8>>, Error>;
}
impl<T, S> Client<T, S> { pub async fn storage_use(&mut self) -> Result<StorageUse, Error>; }
// Request + `binary: bool` : corps et réponse bruts, « application/octet-stream »
```

- XChaCha20-Poly1305, clé au hasard par fichier. Nonce : numéro du morceau. Données associées : `messagerie/v1/file`, ID du fichier, numéro, nombre de morceaux. Un morceau déplacé, manquant ou d'un autre fichier ne s'ouvre pas.
- Un morceau n'est chiffré qu'une fois : `resend` renvoie les octets gardés. Rechiffrer un contenu qui aurait changé userait deux fois le même nonce.
- Nom reçu ou envoyé : 255 octets au plus, sans `/`, `\`, caractère de contrôle ni caractère qui inverse le sens d'écriture ; vide → « fichier ».
- Reçu avec une taille au-delà de 100 Mio, des dimensions nulles ou au-delà de 20 000, un aperçu de plus de 4 Kio ou plus de 64 barres : traité comme `File`, sans aperçu.
- `FileGone` à l'envoi : le message passe à `Lost`, et la suite part.

- [ ] **Step 1: Écrire les tests**

```rust
every_size_survives                           // 0, 1, 64 Kio, 1 Mio - 1, 1 Mio, 1 Mio + 1, 2,5 Mio
size_is_hidden                                // 1 octet et 60 Ko : même taille sur le serveur
damaged_moved_or_missing_chunks_are_refused
a_cut_upload_resumes_with_the_same_bytes      // coupure avant et après réception : octets identiques, fichier intact
dangerous_names_are_cleaned                   // « ../../.bashrc », « photo\u{202e}gpj.exe », « a\0b », 300 « é », « »
absurd_attachments_become_plain_files
a_photo_reaches_every_device                  // et se retrouve en relisant
a_message_whose_file_is_gone_blocks_nothing   // 8 jours hors ligne : Lost, le message suivant part
the_server_never_sees_a_name_or_a_key         // ni dans les demandes, ni dans la base
```

- [ ] **Step 2:** `cargo test -p messagerie-core attachment && cargo test -p messagerie-server --test files` → échec.
- [ ] **Step 3: Implémenter.**
- [ ] **Step 4:** même commande, puis `cargo test --workspace` → tout passe.
- [ ] **Step 5: Commit** « Fichiers chiffrés par l'app »

### Task 6: Les transferts dans le navigateur

**Files:**
- Create: `web/src/core/transfers.ts`, `web/src/lib/pictures.ts`
- Modify: `web/src/core/{worker,client,types}.ts`
- Test: `web/tests/core/{transfers,pictures}.test.ts`

**Interfaces:**
- Consumes: tâche 5.
- Produces:

```ts
type Attachment = { id: string; key: string; size: number; name: string } & (
  | { kind: 'image'; type: 'image/jpeg' | 'image/png' | 'image/gif' | 'image/webp'; width: number; height: number; preview: string }
  | { kind: 'video'; width: number; height: number; preview: string }
  | { kind: 'voice'; seconds: number; bars: number[] } | { kind: 'file' });
type Prepared = { blob: Blob; name: string; details: Pick<Attachment, 'kind' | …> };
interface Client {
  upload(id: string, file: Prepared, options: Watched): Promise<Attachment>;
  download(file: Attachment, options: Watched): Promise<Blob>;
  storageUse(): Promise<{ used: number; limit: number }>;    // REPEATABLE
}
type Watched = { signal?: AbortSignal; onProgress?: (done: number) => void };   // de 0 à 1
export function prepare(file: File): Promise<Prepared>;                          // pictures.ts, dans le Worker
```

- Envois et réceptions passent à côté de `alone`, trois à la fois au plus. Écrire, lire et recevoir continuent pendant ce temps.
- Coupure : l'envoi attend le retour du réseau, au rythme de `RETRY_SECONDS`, puis renvoie le même morceau. 60 secondes au plus par morceau. `signal` arrête tout.
- `prepare` : JPEG, PNG, WebP et tout ce que `createImageBitmap` sait lire → JPEG redressé, 2 560 pixels au plus, fond blanc sous la transparence, `photo.jpg`. GIF → tel quel. Vidéo dont on obtient une première image → `video`, telle quelle. Tout le reste, ou un échec → `file`, tel quel.

- [ ] **Step 1: Écrire les tests**

```ts
'a file goes there and back'                     // 3,5 Mio, progression croissante jusqu'à 1
'messages leave while a file is on its way'      // morceau retenu par `hold` : send() puis reçu par l'ami
'an upload survives a cut'
'a cancelled upload sends nothing more'
'a file that changed on disk is refused'
'a photo loses its place and stands upright'     // EXIF avec lieu et orientation 6
'a small photo is not enlarged, a GIF is untouched, a broken photo is a file'
```

- [ ] **Step 2:** `mise exec -- pnpm --dir web test:core transfers pictures` → échec.
- [ ] **Step 3: Implémenter.**
- [ ] **Step 4:** `mise exec -- pnpm --dir web test:core` → tout passe.
- [ ] **Step 5: Commit** « Transferts dans le navigateur »

### Task 7: Photos, vidéos et fichiers à l'écran

**Files:**
- Create: `web/src/lib/files.svelte.ts`, `web/src/parts/{Attachment,Picture}.svelte`
- Modify: `web/src/parts/{Composer,Bubble,Quote}.svelte`, `web/src/screens/{Conversation,Conversations,Account}.svelte`, `web/src/lib/{thread.svelte,session.svelte,messages}.ts`
- Test: `web/tests/e2e/files.spec.ts`

**Interfaces:**
- Consumes: tâche 6.
- Produces: `class Files { url(file: Attachment): Promise<string>; save(file: Attachment): Promise<void> }`, adresses `blob:` gardées tant que l'app est ouverte, 200 Mio au plus, les plus anciennes oubliées.

- Bouton « Joindre » (+) : « Photo ou vidéo », « Fichier », puis « Programmer » à la tâche 10. On peut aussi coller une image ou déposer des fichiers sur la discussion.
- Les fichiers choisis s'affichent au-dessus du champ, chacun avec sa croix. Rien ne part avant « Envoyer ». Un seul fichier : le texte écrit l'accompagne. Plusieurs : un message chacun, puis le texte.
- Pendant l'envoi : aperçu flou, pourcentage, « Annuler ». Sans réseau : « Partira au retour du réseau ». Fermer la page demande confirmation.
- Photo : aperçu flou à ses dimensions, puis l'image. La toucher l'ouvre en grand, avec « Enregistrer » et « Fermer ». Plus de 10 Mio, vidéo ou fichier : nom, taille, et rien n'est téléchargé avant de toucher.
- Vidéo que le navigateur ne sait pas lire : « Ce navigateur ne sait pas lire cette vidéo. » et « Enregistrer ».
- Liste des discussions et citations : « Photo », « Vidéo », « Message vocal », ou le nom du fichier.
- Compte : « Tes photos et fichiers prennent 1,2 Go sur 5 Go. »
- Textes : « Ce fichier est trop lourd. Le maximum est de 100 Mo. » ; « Tu n'as plus de place. Supprime des photos ou des fichiers pour tous, puis réessaie. » ; « Ce fichier n'est plus sur le serveur. Envoie-le de nouveau. »

- [ ] **Step 1: Écrire les tests**

```ts
'send a photo, see it, open it, save it'
'several photos and a text arrive in order'
'paste a picture, drop a file'
'a file comes back identical, with its name'
'a web page named photo.jpg never runs'        // et `photo.svg` : téléchargés, jamais ouverts comme une page
'too big, or no room left, says so and keeps the text'
'cancel an upload'
'closing during an upload asks first'
'a photo sent without network leaves when it comes back'
'nothing jumps when photos appear'             // la position de lecture ne bouge pas
'usable at 360 px, with keyboard only and a screen reader'
```

- [ ] **Step 2:** `mise exec -- pnpm --dir web exec playwright test --trace off files` → échec.
- [ ] **Step 3: Implémenter.**
- [ ] **Step 4:** même commande, puis `pnpm --dir web check` → tout passe.
- [ ] **Step 5: Regarder** en clair, en sombre, à 360 px et à 1 280 px, avec de vraies photos hautes, larges et minuscules.
- [ ] **Step 6: Commit** « Photos, vidéos et fichiers »

### Task 8: Messages vocaux

**Files:**
- Create: `web/src/lib/recorder.svelte.ts`, `web/src/parts/{Recorder,Player}.svelte`
- Modify: `web/src/parts/{Composer,Bubble}.svelte`, `web/src/lib/messages.ts`, `web/playwright.config.ts`
- Test: `web/tests/e2e/voice.spec.ts`

**Interfaces:**
- Consumes: tâches 6 et 7.
- Produces: `class Recorder { seconds: number; bars: number[]; start(): Promise<void>; stop(): Promise<Prepared>; cancel(): void }`

- Premier format accepté par le navigateur : `audio/mp4;codecs=mp4a.40.2`, `audio/mp4;codecs=opus`, `audio/webm;codecs=opus`.
- Champ vide : le bouton « Envoyer » laisse la place à « Message vocal ». Un toucher commence, un autre envoie ; « Annuler » jette. Durée et barres bougent pendant l'enregistrement. À 15 minutes, il s'arrête et attend « Envoyer ».
- Le micro est rendu dès l'arrêt, l'annulation ou le départ de l'écran.
- Lecture : un bouton, les barres où l'on peut avancer (`<input type="range">`), la durée, et la vitesse 1×, 1,5×, 2×. Un seul vocal à la fois.
- Micro refusé : « L'app n'a pas accès au micro. Autorise-le dans les réglages du navigateur, puis réessaie. » Pas de micro : « Aucun micro trouvé sur cet appareil. »

- [ ] **Step 1: Écrire les tests** (micro simulé : `--use-fake-device-for-media-stream`)

```ts
'record, send, listen'                         // la durée affichée est celle de l'enregistrement
'cancel leaves nothing and frees the microphone'
'leaving the conversation frees the microphone'
'a refused microphone is explained, and the text stays'
'move forward, change speed, one at a time'
'usable with a keyboard and a screen reader'
```

- [ ] **Step 2:** `mise exec -- pnpm --dir web exec playwright test --trace off voice` → échec.
- [ ] **Step 3: Implémenter.**
- [ ] **Step 4:** même commande → tout passe.
- [ ] **Step 5: Commit** « Messages vocaux »

### Task 9: Messages programmés, serveur et noyau

**Files:**
- Create: `crates/proto/src/api/scheduled.rs`, `crates/server/src/{scheduled,routes/scheduled}.rs`, `crates/core/src/client/scheduled.rs`
- Modify: `crates/server/migrations/0003_discussion.sql`, `crates/server/src/{app,main,conversations,files}.rs`, `crates/core/src/{thread,message,lib}.rs`, `crates/core/src/client/{messages,sync}.rs`, `crates/wasm/src/lib.rs`
- Test: `crates/server/tests/scheduled.rs`

**Interfaces:**
- Consumes: tâches 1, 2, 4 et 5.
- Produces:

```rust
pub struct NewScheduled { pub message_id: MessageId, pub at: i64, pub copies: BTreeMap<AccountId, Bytes>, pub file: Option<FileId>, pub replaces: bool }
pub struct Scheduled { pub message_id: MessageId, pub at: i64, pub copy: Bytes, pub missed: bool }
GET | POST /v1/conversations/{id}/scheduled        DELETE /v1/conversations/{id}/scheduled/{message}
// ListedConversation + `scheduled: u32`
impl App { pub async fn release(&self); }          // chaque seconde dans main.rs, et au démarrage
// core : Draft + `at: Option<i64>` ; SendState + Scheduled, Missed ; Conversation + `scheduled: u32`
impl Client {
    pub async fn scheduled(&mut self, id: &ConversationId) -> Result<Vec<Message>, Error>;   // par heure, avec ceux qui attendent le réseau
    pub async fn reschedule(&mut self, id, message: &MessageId, draft: Draft) -> Result<(), Error>;   // MessageGone : déjà parti
    pub async fn unschedule(&mut self, id, message: &MessageId) -> Result<(), Error>;                 // idem
}
```
```sql
CREATE TABLE scheduled (conversation_id, message_id, account_id, device_id, at, missed, PRIMARY KEY (conversation_id, message_id)) STRICT;
CREATE TABLE scheduled_copies (conversation_id, message_id, account_id, content, PRIMARY KEY (conversation_id, message_id, account_id)) STRICT;
```

- Programmer passe par la boîte d'envoi : sans réseau, c'est gardé, puis déposé. Si l'heure est passée entre-temps, il part aussitôt. Changer ou annuler demande le réseau.
- `release` : dans une même transaction, inscrit l'entrée, sans bloc MLS, avec ses copies, et retire le message programmé. L'heure affichée est celle du départ réel.
- Amis séparés à l'heure dite : `missed`, et il ne partira plus jamais seul, même s'ils redeviennent amis. Quitter la discussion ou supprimer son compte efface ses messages programmés et leurs fichiers.
- Déposé deux fois, ou déposé de nouveau après son départ (réponse perdue) : un seul message. `replaces` sur un message parti ou annulé : `MessageGone`.
- Tout changement augmente `revision` : les autres appareils relisent.

- [ ] **Step 1: Écrire les tests**

```rust
a_scheduled_message_leaves_on_time            // rien une seconde avant ; à l'heure, reçu par l'ami, toutes ses apps fermées côté auteur
nothing_shows_before_the_hour                 // ni entrée, ni version de l'ami, ni non-lu
the_server_was_off_at_the_hour                // restart() après l'heure : part une fois
the_keys_changed_in_between                   // nouvel appareil de l'ami, 60 messages, mot de passe changé : lisible partout
changing_and_cancelling_from_another_device
changed_at_the_last_second                    // reschedule après release : message_gone, un seul message
sent_twice_leaves_once                        // réponse perdue, renvoyé après le départ
no_longer_friends_at_the_hour                 // missed ; redevenir amis ne le fait pas partir
leaving_erases_scheduled_messages_and_files
scheduled_with_a_photo                        // annulé : fichier effacé ; parti : lisible
written_offline_and_due_already
scheduling_has_limits                         // le 101e, et plus de 366 jours : invalid_request
```

- [ ] **Step 2:** `cargo test -p messagerie-server --test scheduled` → échec.
- [ ] **Step 3: Implémenter.** `reschedule` avec `at` à maintenant sert à « Envoyer maintenant ».
- [ ] **Step 4:** même commande, puis `cargo test --workspace` → tout passe.
- [ ] **Step 5: Commit** « Messages programmés »

### Task 10: Programmer un message à l'écran

**Files:**
- Create: `web/src/parts/Schedule.svelte`, `web/src/screens/Scheduled.svelte`
- Modify: `web/src/core/{worker,client,types}.ts`, `web/src/parts/Composer.svelte`, `web/src/screens/Conversation.svelte`, `web/src/App.svelte`, `web/src/lib/{dates,messages,session.svelte}.ts`
- Test: `web/tests/e2e/scheduled.spec.ts`, `web/tests/core/text.test.ts`

**Interfaces:**
- Consumes: tâche 9.
- Produces: `Draft` + `at?: number` ; `scheduled(id)` REPEATABLE ; `reschedule`, `unschedule` ni l'un ni l'autre ; `suggestions(now: Date): { label: string; at: Date }[]` dans `dates.ts` ; adresse `#discussion/{id}/programmes`.

- « Joindre » → « Programmer » ouvre : « Ce soir à 20:00 » (jusqu'à 19:30), « Demain à 8:00 », « Lundi à 8:00 », ou une date et une heure (`<input type="datetime-local">`). Le bouton dit exactement quand : « Programmer pour demain à 8:00 ». Une heure passée : « Choisis une heure à venir. »
- Au-dessus du champ, s'il y en a : « 2 messages programmés », qui ouvre la liste : contenu, date, « Modifier », « Envoyer maintenant », « Supprimer ».
- « N'est pas parti : vous n'étiez plus amis. » ; « Il vient de partir. » si on arrive trop tard ; « Sera programmé au retour du réseau. »
- L'heure choisie est un instant précis : en voyage, elle s'affiche à l'heure locale.

- [ ] **Step 1: Écrire les tests**

```ts
// text.test.ts
'suggestions make sense at any hour'           // 7:00, 19:45, 23:59, un dimanche, un lundi, le changement d'heure du 28 mars 2027
// scheduled.spec.ts
'write now, arrive later, with the app closed'
'change the text, the hour, send now, delete'  // et depuis un autre appareil
'a past hour is refused'
'a photo can be scheduled'
'scheduled offline, leaves when the network is back'
'usable at 360 px, with keyboard only and a screen reader'
```

- [ ] **Step 2:** `mise exec -- pnpm --dir web exec playwright test --trace off scheduled` → échec.
- [ ] **Step 3: Implémenter.**
- [ ] **Step 4:** même commande, puis `pnpm --dir web check` → tout passe.
- [ ] **Step 5: Regarder** en clair, en sombre, à 360 px et à 1 280 px.
- [ ] **Step 6: Commit** « Programmer un message »

### Task 11: Le tout ensemble

**Files:**
- Modify: `web/tests/e2e/built.spec.ts`, `README.md`, `docs/superpowers/specs/2026-12-22-messagerie-design.md`
- Create: `docs/decisions/2026-12-24-discussion-complete.md`

- [ ] **Step 1: Étendre le parcours du site construit**

```ts
'whole journey works on the built site'       // + photo, vocal, réaction, réponse, modification, suppression, message programmé
'no blocked content and no other server'      // sur ce même parcours
'a long evening stays fast'                   // 500 messages dont 100 photos : ouvrir la discussion en moins de 2 secondes
```

- [ ] **Step 2:** `make build && STORMS=100 make test` → tout passe ; corriger ce qui échoue.
- [ ] **Step 3: Chercher les secrets oubliés :** clés de fichiers, noms et emojis absents de la base, du journal du serveur et du stockage du navigateur en clair.
- [ ] **Step 4: Écrire** les choix faits en codant, et mettre à jour le README et la conception.
- [ ] **Step 5: Commit** « Discussion complète »

## Pas dans ce morceau

- Morceau 4 : appels audio et visio.
- Morceau 5 : « lu », « en train d'écrire », messages éphémères, réglage qui désactive les copies. Ils étaient prévus ici ; ils passent après les appels, qu'Arthur a demandés.
- Morceau 6 : notifications app fermée, abus à grande échelle, relecture de sécurité.
- Pas demandé : plusieurs photos dans un même message, envoyer un message à répétition, transférer un message.

## Limites connues

- La page doit rester ouverte jusqu'à la fin de l'envoi d'une photo ou d'un fichier. Les apps Android, Windows et iPhone feront mieux.
- Une vidéo ou un fichier part tel quel, avec le lieu de prise de vue si le téléphone l'y a mis.
- Supprimer pour tous n'efface pas ce que l'ami a déjà copié, enregistré ou photographié, et une app trafiquée peut l'ignorer.
- Un serveur piraté peut cacher une modification, une réaction ou une suppression, retarder un message programmé, ou l'envoyer trop tôt. Il ne peut ni les lire, ni en inventer.
- Un vocal enregistré avec Firefox est en WebM. Le lecteur de l'iPhone ne le lit pas : à convertir dans l'app iPhone. À vérifier avec un vrai Safari avant la mise en service.
- Le fichier de la base ne rétrécit pas quand on efface des photos : la place libérée resservira. En attendant, des morceaux chiffrés peuvent y rester, sans leur clé.
- La place par compte ne protège pas le disque du serveur si beaucoup de comptes se remplissent : à traiter avec les abus, au morceau 6.
