//! Amis : liens, cartes et surnoms.

use std::collections::{BTreeMap, BTreeSet};

use messagerie_proto::{
    Bytes, ConversationId,
    api::{
        AcceptInvitation, Changes, ErrorCode, InvitationCreated, InvitationFound,
        ListedConversation, NewInvitation, SaveContact, Status,
    },
};

use super::{Change, Client, calls::Calls, sync::Update};
use crate::{
    Conversation, DeviceState, Error, Invitation, Invited, Record, Storage, Transport,
    contact::{Card, Contact},
    invitation::{Pending, Role, Secret, open_received},
    kept::Kept,
    name,
    sealed::encode,
    thread::{Thread, erased},
    transport::{Connection, Failed, session, visitor},
};

const FRIENDS: &str = "friends";

/// Ce que le serveur a dit de nos amis. À chaque ouverture, l'app redemande tout ; en
/// attendant, elle montre ce qu'elle savait.
#[derive(Default)]
pub(super) struct Friends {
    /// 0 tant que le serveur n'a rien dit.
    pub(super) version: u64,
    pub(super) conversations: BTreeMap<ConversationId, Conversation>,
    /// Ce qui est enregistré : la liste, telle que le serveur l'a donnée.
    listed: BTreeMap<ConversationId, ListedConversation>,
    /// La liste vient du serveur, d'aujourd'hui ou d'une ouverture précédente.
    known: bool,
    /// Les discussions où il y a à lire ou à envoyer.
    pub(super) todo: BTreeSet<ConversationId>,
    /// Le serveur vient de changer quelque chose que cette liste ne dit pas encore.
    pub(super) outdated: bool,
    /// Ce que l'interface n'a pas encore appris : une panne a pu couper l'étape.
    pub(super) update: Update,
    pub(super) calls: Calls,
}

impl Friends {
    /// Ce que l'app savait en se fermant. Rien si c'est illisible.
    pub(super) async fn recall(storage: &impl Storage, state: &DeviceState) -> Self {
        let mut friends = Self::default();
        let saved = storage.read(FRIENDS).await.ok().flatten();
        let saved: Option<Vec<ListedConversation>> =
            saved.and_then(|saved| ciborium::from_reader(saved.as_slice()).ok());
        let Some(saved) = saved else { return friends };
        friends.known = true;
        for listed in saved {
            let sealed = listed.contact.as_ref();
            let contact = sealed.and_then(|sealed| Contact::open(state, &listed.friend, &sealed.0));
            let Some(contact) = contact else { continue };
            let Ok(thread) = Thread::load(storage, state, &listed.id).await else { continue };
            let mut conversation = Conversation::new(state, &listed, contact, &thread);
            conversation.recall(Kept::load(storage, &listed.id).await.0.last(), &thread);
            friends.conversations.insert(listed.id, conversation);
            friends.listed.insert(listed.id, listed);
        }
        friends
    }

    fn record(&self) -> Record {
        let listed: Vec<_> = self.listed.values().collect();
        Record { key: FRIENDS.to_owned(), value: Some(encode(&listed)) }
    }
}

impl<T: Transport, S: Storage> Client<T, S> {
    /// `false` : l'app ne sait pas encore si cette personne a des amis.
    pub fn knows_friends(&self) -> bool {
        self.friends.known
    }

    /// Crée un lien à donner à une seule personne. `conversations` contient alors
    /// tous les amis d'avant : le nouveau est celui qui n'y était pas.
    pub async fn invite(&mut self) -> Result<Invitation, Error> {
        if self.friends.version == 0 {
            self.refresh().await?;
        }
        self.save().await;
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let secret = Secret::random();
        let request = NewInvitation {
            id: secret.invitation_id(),
            card: Bytes(secret.seal_card(Role::Inviter, &state.account_id, &Card::of(state))),
            sealed_secret: Bytes(secret.seal(state)),
        };
        let created = session(&self.transport, state).post("/v1/invitations", &request).await;
        let created = self.forget_if_revoked(created.map_err(Error::from)).await?;
        let InvitationCreated { expires_in } = created;
        Ok(Invitation { secret: secret.reveal(), expires_in })
    }

    /// Lit un lien reçu, même sans compte, et le garde jusqu'à la réponse de la
    /// personne : elle a le temps de créer son compte.
    pub async fn open_invitation(&mut self, secret: &str) -> Result<Invited, Error> {
        let secret = Secret::parse(secret).ok_or(Error::ExpiredInvitation)?;
        let path = format!("/v1/invitations/{}", secret.invitation_id());
        let found = visitor(&self.transport).get(&path).await;
        let InvitationFound { from, card, .. } = found.map_err(link_error)?;
        let card = secret.open_card(Role::Inviter, &from, &card.0).ok_or(Error::Server)?;
        let pending = Pending { secret, from, card };
        let invited = pending.shown();
        self.keep(Some(pending)).await;

        if let Some(me) = self.state.as_ref().map(|state| state.account_id) {
            if me == from {
                self.keep(None).await;
                return Err(Error::OwnInvitation);
            }
            self.refresh().await?;
            let id = ConversationId::between(&me, &from);
            if self.is_friend(&id) {
                self.keep(None).await;
                return Err(Error::AlreadyFriends(id));
            }
        }
        Ok(invited)
    }

    /// Le lien ouvert, tant qu'il n'est ni accepté ni refusé.
    pub fn pending_invitation(&self) -> Option<Invited> {
        self.invitation.as_ref().map(Pending::shown)
    }

    /// Refuse l'invitation. Le lien reste valable.
    pub async fn forget_invitation(&mut self) {
        self.keep(None).await;
    }

    pub async fn accept_invitation(&mut self) -> Result<ConversationId, Error> {
        self.save().await;
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let Pending { secret, from, card } =
            self.invitation.as_ref().ok_or(Error::ExpiredInvitation)?;
        if *from == state.account_id {
            self.keep(None).await;
            return Err(Error::OwnInvitation);
        }
        let id = ConversationId::between(&state.account_id, from);
        let path = format!("/v1/invitations/{}/accept", secret.invitation_id());
        let contact = Contact { card: card.clone(), nickname: None };
        let request = AcceptInvitation {
            card: Bytes(secret.seal_card(Role::Invitee, &state.account_id, &Card::of(state))),
            contact: Bytes(contact.seal(state, from)),
        };
        let accepted = session(&self.transport, state).post(&path, &request).await;
        match accepted.map_err(link_error) {
            // Un lien déjà utilisé l'a peut-être été par nous, si la réponse
            // s'est perdue : la liste d'amis le dira.
            Ok(()) | Err(Error::ExpiredInvitation) => self.refresh().await?,
            Err(error) => self.forget_if_revoked(Err(error)).await?,
        }
        self.keep(None).await;
        self.is_friend(&id).then_some(id).ok_or(Error::ExpiredInvitation)
    }

    /// Demande au serveur ce qui a changé, et lit les cartes reçues.
    pub async fn refresh(&mut self) -> Result<(), Error> {
        self.save().await;
        let refreshed = self.list().await;
        self.forget_if_revoked(refreshed).await
    }

    pub(super) async fn list(&mut self) -> Result<(), Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let server = session(&self.transport, state);
        let path = format!("/v1/changes?since={}", self.friends.version);
        let Changes { version, complete, conversations: listed } = server.get(&path).await?;
        let mut updated = Vec::new();
        for mut listed in listed {
            if listed.id != ConversationId::between(&state.account_id, &listed.friend) {
                return Err(Error::Server);
            }
            let conversation = match contact(server, state, &listed).await? {
                Some(contact) => {
                    let thread = Thread::load(&self.storage, state, &listed.id).await?;
                    // La carte reçue ne sert qu'une fois : elle devient une fiche.
                    if listed.received.take().is_some() {
                        listed.contact = Some(Bytes(contact.seal(state, &listed.friend)));
                    }
                    Some(Conversation::new(state, &listed, contact, &thread))
                }
                None => None,
            };
            // Personne n'effacerait un éphémère à temps si l'app reste fermée.
            listed.last = listed.last.filter(|last| last.lasts.is_none());
            updated.push((listed, conversation));
        }
        let changed = complete || !updated.is_empty();
        let mut records = Vec::new();

        let friends = &mut self.friends;
        let Friends { version: known, conversations, outdated, update, .. } = friends;
        *outdated = false;
        for (ListedConversation { id, .. }, updated) in &updated {
            let old = conversations.get(id).map(|conversation| conversation.revision);
            let new = updated.as_ref().map(|conversation| conversation.revision);
            if old.is_some() && new.is_some() && old != new {
                update.must_reload(id);
                records.push(Kept::erased(id));
            }
        }
        if complete {
            conversations.clear();
            friends.listed.clear();
        }
        for (listed, conversation) in updated {
            let id = listed.id;
            if let Some(conversation) = conversation {
                conversations.insert(id, conversation);
                friends.listed.insert(id, listed);
            } else {
                conversations.remove(&id);
                friends.listed.remove(&id);
                records.extend(erased(&id));
            }
        }
        *known = version;
        friends.known = true;
        if changed {
            records.push(friends.record());
            // Un échec se rattrape : à l'ouverture, la liste entière revient.
            let _ = self.storage.write(records).await;
        }
        Ok(())
    }

    pub fn conversations(&self) -> Vec<&Conversation> {
        let mut conversations: Vec<_> = self.friends.conversations.values().collect();
        conversations.sort_by_key(|conversation| conversation.rank());
        conversations
    }

    /// Le nom à montrer à la place de celui que l'ami s'est donné. `None` pour
    /// revenir au sien.
    pub async fn set_nickname(
        &mut self,
        id: &ConversationId,
        nickname: Option<&str>,
    ) -> Result<(), Error> {
        let nickname = nickname.map(name::check).transpose()?.map(str::to_owned);
        self.save().await;
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let conversation = self.friends.conversations.get(id).ok_or(Error::NotFriends)?;
        let contact = Contact { card: conversation.card(), nickname };
        let sealed = contact.seal(state, &conversation.friend);
        let saved = save_contact(session(&self.transport, state), id, sealed, false).await;
        let saved = saved.map_err(|failed| match failed {
            Failed::Refused(ErrorCode::NotFound) => Error::NotFriends,
            failed => failed.into(),
        });
        self.forget_if_revoked(saved).await?;
        if let Some(conversation) = self.friends.conversations.get_mut(id) {
            conversation.nickname = contact.nickname;
        }
        Ok(())
    }

    /// Efface la discussion de tous nos appareils. L'autre garde la sienne, sans
    /// pouvoir y écrire.
    pub async fn remove_friend(&mut self, id: &ConversationId) -> Result<(), Error> {
        self.save().await;
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        if !self.friends.conversations.contains_key(id) {
            return Err(Error::NotFriends);
        }
        let left = leave(session(&self.transport, state), id).await;
        self.forget_if_revoked(left.map_err(Error::from)).await?;
        self.friends.conversations.remove(id);
        self.friends.listed.remove(id);
        let mut records = Vec::from(erased(id));
        records.push(self.friends.record());
        let _ = self.storage.write(records).await;
        Ok(())
    }

    fn is_friend(&self, id: &ConversationId) -> bool {
        let conversation = self.friends.conversations.get(id);
        conversation.is_some_and(|conversation| conversation.status == Status::Friends)
    }

    async fn keep(&mut self, invitation: Option<Pending>) {
        self.invitation = invitation;
        self.changed(Change::State).await;
    }
}

/// Ce que nous savons de cet ami. `None` si la discussion n'est pas à montrer.
async fn contact(
    server: Connection<'_>,
    state: &DeviceState,
    listed: &ListedConversation,
) -> Result<Option<Contact>, Error> {
    let ListedConversation { id, friend, status, contact, received, .. } = listed;
    if *status == Status::Left {
        return Ok(None);
    }
    if let Some(sealed) = contact {
        return Ok(Contact::open(state, friend, &sealed.0));
    }
    let Some(received) = received else { return Ok(None) };
    let Some(card) = open_received(state, friend, received) else {
        // Le serveur a échangé deux cartes, ou l'app de l'autre est trafiquée :
        // impossible de savoir à qui on parlerait.
        leave(server, id).await?;
        return Ok(None);
    };
    let contact = Contact { card, nickname: None };
    save_contact(server, id, contact.seal(state, friend), true).await?;
    Ok(Some(contact))
}

async fn save_contact(
    server: Connection<'_>,
    id: &ConversationId,
    sealed: Vec<u8>,
    from_card: bool,
) -> Result<(), Failed> {
    let request = SaveContact { contact: Bytes(sealed), from_card };
    server.post(&format!("/v1/conversations/{id}/contact"), &request).await
}

async fn leave(server: Connection<'_>, id: &ConversationId) -> Result<(), Failed> {
    server.delete(&format!("/v1/conversations/{id}")).await
}

fn link_error(failed: Failed) -> Error {
    match failed {
        Failed::Refused(ErrorCode::Expired) => Error::ExpiredInvitation,
        failed => failed.into(),
    }
}
