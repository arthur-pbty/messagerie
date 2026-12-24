//! Les messages programmés : les relire, les changer, les annuler. `compose` les
//! écrit, et `sync` les confie au serveur.

use messagerie_proto::{
    ConversationId, MessageId,
    api::{ErrorCode, NewScheduled, Scheduled},
};

use super::{Client, Draft};
use crate::{
    Error, Message, Storage, Transport,
    message::Copies,
    thread::{Thread, Waiting},
    transport::{Failed, left, session},
};

impl<T: Transport, S: Storage> Client<T, S> {
    /// Nos messages programmés dans cette discussion, par heure, avec ceux qui
    /// attendent encore le réseau.
    pub async fn scheduled(&mut self, id: &ConversationId) -> Result<Vec<Message>, Error> {
        self.save().await;
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let conversation = self.friends.conversations.get(id).ok_or(Error::NotFriends)?;
        let copies = Copies::of(state, conversation);
        let path = format!("/v1/conversations/{id}/scheduled");
        let listed = session(&self.transport, state).get(&path).await.map_err(left);
        let listed: Vec<Scheduled> = self.forget_if_revoked(listed).await?;

        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let thread = Thread::load(&self.storage, state, id).await?;
        let mut messages: Vec<_> = listed.iter().map(|one| copies.scheduled(one)).collect();
        // Le serveur l'a peut-être déjà, si sa réponse s'est perdue.
        let deposited = |id| listed.iter().any(|one| one.message_id == id);
        let kept_here = thread.scheduled().filter(|waiting| !deposited(waiting.id));
        messages.extend(kept_here.filter_map(Waiting::shown));
        messages.sort_by_key(|message| message.at);
        Ok(messages)
    }

    /// Ceux que le serveur n'a pas, par heure : ils attendent le réseau, ou il les a
    /// refusés. Ne demande pas le réseau.
    pub async fn scheduled_here(&mut self, id: &ConversationId) -> Result<Vec<Message>, Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let thread = Thread::load(&self.storage, state, id).await?;
        let mut messages: Vec<_> = thread.scheduled().filter_map(Waiting::shown).collect();
        messages.sort_by_key(|message| message.at);
        Ok(messages)
    }

    /// Remplace un message programmé. Sans heure dans `draft`, il part tout de suite.
    /// `MessageGone` s'il est déjà parti, ou annulé depuis un autre appareil.
    pub async fn reschedule(
        &mut self,
        id: &ConversationId,
        message: &MessageId,
        draft: Draft,
    ) -> Result<(), Error> {
        self.save().await;
        // Une heure déjà passée : tout de suite.
        let at = draft.at.unwrap_or(0);
        let content = draft.content()?;
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let conversation = self.friends.conversations.get(id).ok_or(Error::NotFriends)?;
        let copies = Copies::of(state, conversation).seal(*message, &content);
        let mut new = NewScheduled {
            message_id: *message,
            at,
            copies: copies.ok_or(Error::Server)?,
            file: content.file_id(),
            replaces: true,
        };
        let thread = Thread::load(&self.storage, state, id).await?;
        let kept_here = thread.scheduled().any(|waiting| waiting.id == *message);

        let path = format!("/v1/conversations/{id}/scheduled");
        let server = session(&self.transport, state);
        let mut changed = server.post(&path, &new).await;
        if kept_here && changed == Err(Failed::Refused(ErrorCode::MessageGone)) {
            // Le serveur ne l'a peut-être jamais eu.
            new.replaces = false;
            changed = server.post(&path, &new).await;
        }
        self.settled(id, message, changed).await
    }

    /// Sans effet s'il était déjà annulé. `MessageGone` s'il est déjà parti.
    pub async fn unschedule(
        &mut self,
        id: &ConversationId,
        message: &MessageId,
    ) -> Result<(), Error> {
        self.save().await;
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let path = format!("/v1/conversations/{id}/scheduled/{message}");
        let cancelled = session(&self.transport, state).delete(&path).await;
        self.settled(id, message, cancelled).await
    }

    /// Le serveur a tranché : cet appareil n'a plus rien à lui confier.
    async fn settled(
        &mut self,
        id: &ConversationId,
        message: &MessageId,
        answer: Result<(), Failed>,
    ) -> Result<(), Error> {
        if matches!(answer, Ok(()) | Err(Failed::Refused(ErrorCode::MessageGone))) {
            let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
            let mut thread = Thread::load(&self.storage, state, id).await?;
            if thread.scheduled().any(|waiting| waiting.id == *message) {
                thread.forget(message);
                thread.save(&self.storage, id).await?;
            }
            if let Some(conversation) = self.friends.conversations.get_mut(id) {
                conversation.follow(&thread);
            }
        }
        self.forget_if_revoked(answer.map_err(left)).await
    }
}
