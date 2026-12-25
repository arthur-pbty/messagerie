//! Écrire, changer ce qui est écrit, relire, et marquer comme lu.

use std::collections::BTreeSet;

use messagerie_proto::{
    ConversationId, MessageId,
    api::{History, ReadUpTo, Status},
};

use super::Client;
use crate::{
    Attachment, Error, Message, SendState, Storage, Transport,
    content::Content,
    kept::Kept,
    message::Copies,
    thread::{Thread, Waiting},
    transport::{left, session},
};

/// Messages que le serveur cherche d'un coup.
const FOUND_AT_ONCE: usize = 50;

/// Un message à écrire.
#[derive(Clone, Default)]
pub struct Draft {
    /// Peut être vide avec un fichier.
    pub text: String,
    /// Déjà envoyé, avec `Client::transfers`.
    pub file: Option<Attachment>,
    pub reply_to: Option<MessageId>,
    /// L'heure à laquelle il partira, en secondes depuis 1970. Sans elle, il part tout
    /// de suite.
    pub at: Option<i64>,
}

impl Draft {
    pub(super) fn content(self) -> Result<Content, Error> {
        let Self { text, file, reply_to, at: _ } = self;
        match file {
            None => Content::text(&text, reply_to),
            Some(file) => Content::file(file, &text, reply_to),
        }
    }
}

impl From<&str> for Draft {
    fn from(text: &str) -> Self {
        Self { text: text.to_owned(), ..Self::default() }
    }
}

/// Une page d'historique, du plus ancien message au plus récent.
pub struct Page {
    pub messages: Vec<Message>,
    /// Il y en a de plus anciens.
    pub more: bool,
}

impl<T: Transport, S: Storage> Client<T, S> {
    /// Enregistre un message, sans réseau : `sync` l'enverra.
    pub async fn compose(&mut self, id: &ConversationId, draft: Draft) -> Result<Message, Error> {
        let at = draft.at;
        let waiting = self.post(id, draft.content()?, at).await?;
        Ok(waiting.shown().expect("c'est un nouveau message"))
    }

    /// Remplace notre réaction à ce message, ou la retire. Sans réseau, comme `edit`
    /// et `delete_for_all` : l'interface montre le résultat tout de suite.
    pub async fn react(
        &mut self,
        id: &ConversationId,
        to: &MessageId,
        emoji: Option<&str>,
    ) -> Result<(), Error> {
        self.post(id, Content::reaction(*to, emoji)?, None).await.map(drop)
    }

    /// `reply_to` est ce à quoi ce message répondait déjà.
    pub async fn edit(
        &mut self,
        id: &ConversationId,
        to: &MessageId,
        text: &str,
        reply_to: Option<MessageId>,
    ) -> Result<(), Error> {
        self.post(id, Content::edit(*to, text, reply_to)?, None).await.map(drop)
    }

    pub async fn delete_for_all(
        &mut self,
        id: &ConversationId,
        to: &MessageId,
    ) -> Result<(), Error> {
        self.post(id, Content::Deletion { to: *to }, None).await.map(drop)
    }

    /// Les messages suivants, des deux côtés, disparaîtront après ce temps en secondes,
    /// ou resteront. Écrit une ligne dans la discussion, sans réseau.
    pub async fn set_timer(
        &mut self,
        id: &ConversationId,
        lasts: Option<u32>,
    ) -> Result<Message, Error> {
        let waiting = self.post(id, Content::timer(lasts)?, None).await?;
        Ok(waiting.shown().expect("c'est un nouveau message"))
    }

    async fn post(
        &mut self,
        id: &ConversationId,
        content: Content,
        at: Option<i64>,
    ) -> Result<Waiting, Error> {
        self.post_as(id, MessageId::random(), content, at).await
    }

    /// Sans effet si un message attend déjà avec ce numéro.
    pub(super) async fn post_as(
        &mut self,
        id: &ConversationId,
        message: MessageId,
        content: Content,
        at: Option<i64>,
    ) -> Result<Waiting, Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let conversation = self.friends.conversations.get_mut(id);
        let conversation = conversation
            .filter(|conversation| conversation.status == Status::Friends)
            .ok_or(Error::NotFriends)?;
        let mut thread = Thread::load(&self.storage, state, id).await?;
        if let Some(waiting) = thread.outbox.iter().find(|waiting| waiting.id == message) {
            return Ok(waiting.clone());
        }
        let waiting = Waiting { id: message, content, at, state: SendState::Pending };
        thread.outbox.push(waiting.clone());
        thread.save(&self.storage, id).await?;
        conversation.follow(&thread);
        self.friends.todo.insert(*id);
        Ok(waiting)
    }

    /// Efface un message de tous nos appareils. L'ami garde le sien.
    pub async fn delete_for_me(
        &mut self,
        id: &ConversationId,
        message: &MessageId,
    ) -> Result<(), Error> {
        self.save().await;
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let path = format!("/v1/conversations/{id}/messages/{message}");
        let deleted = session(&self.transport, state).delete(&path).await;
        self.forget_if_revoked(deleted.map_err(Error::from)).await
    }

    /// Des messages qui ne sont pas sur la page, pour les citer. Manquent ceux que
    /// nous n'avons plus.
    pub async fn find(
        &mut self,
        id: &ConversationId,
        messages: &[MessageId],
    ) -> Result<Vec<Message>, Error> {
        self.save().await;
        let wanted: BTreeSet<_> = messages.iter().map(MessageId::to_string).collect();
        let wanted: Vec<_> = wanted.into_iter().collect();
        let mut found = Vec::new();
        for wanted in wanted.chunks(FOUND_AT_ONCE) {
            let query = format!("?ids={}", wanted.join(","));
            found.extend(self.history(id, &query).await?.0);
        }
        found.sort_by_key(|message| message.seq);
        Ok(found)
    }

    /// Du plus ancien au plus récent.
    async fn history(
        &mut self,
        id: &ConversationId,
        query: &str,
    ) -> Result<(Vec<Message>, bool), Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let conversation = self.friends.conversations.get(id).ok_or(Error::NotFriends)?;
        let copies = Copies::of(state, conversation);
        let path = format!("/v1/conversations/{id}/messages{query}");
        let history = session(&self.transport, state).get(&path).await.map_err(left);
        let History { entries, more } = match history {
            Ok(history) => history,
            Err(error) => return self.forget_if_revoked(Err(error)).await,
        };
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let thread = Thread::load(&self.storage, state, id).await?;
        let messages = entries.iter().rev().filter_map(|entry| copies.message(entry));
        let mut messages: Vec<_> = messages.collect();
        messages.iter_mut().for_each(|message| thread.apply_changes(message));
        Ok((messages, more))
    }

    /// La page qui précède l'entrée `before`, ou la dernière, avec ce qui attend
    /// encore de partir.
    pub async fn messages(
        &mut self,
        id: &ConversationId,
        before: Option<u64>,
    ) -> Result<Page, Error> {
        self.save().await;
        let query = before.map(|before| format!("?before={before}"));
        let (mut messages, more) = self.history(id, &query.unwrap_or_default()).await?;
        if before.is_none() {
            let mut kept = Kept::default();
            messages.iter().for_each(|message| kept.learn(message));
            kept.save(&self.storage, id).await;
            self.add_waiting(id, &mut messages).await?;
        }
        Ok(Page { messages, more })
    }

    /// Les derniers messages que l'appareil a gardés, sans réseau. Il en manque
    /// peut-être : `messages` donne la vraie page.
    pub async fn kept(&mut self, id: &ConversationId) -> Result<Page, Error> {
        if !self.friends.conversations.contains_key(id) {
            return Err(Error::NotFriends);
        }
        let Kept(mut messages) = Kept::load(&self.storage, id).await;
        self.add_waiting(id, &mut messages).await?;
        Ok(Page { messages, more: false })
    }

    /// Ajoute ce qui attend de partir.
    async fn add_waiting(
        &self,
        id: &ConversationId,
        messages: &mut Vec<Message>,
    ) -> Result<(), Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let thread = Thread::load(&self.storage, state, id).await?;
        // Un message peut être arrivé sans que cet appareil le sache encore.
        let arrived = |id| messages.iter().any(|message| message.id == id);
        let waiting = thread.unsent().filter(|waiting| !arrived(waiting.id));
        let waiting: Vec<_> = waiting.filter_map(Waiting::shown).collect();
        messages.extend(waiting);
        messages.iter_mut().for_each(|message| thread.apply_changes(message));
        Ok(())
    }

    /// Tout ce que cet appareil a reçu de cette discussion est lu. S'il en reste à
    /// recevoir, `unread` ne bouge pas : à redire quand ce sera arrivé.
    pub async fn mark_read(&mut self, id: &ConversationId) -> Result<(), Error> {
        self.save().await;
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let conversation = self.friends.conversations.get(id).ok_or(Error::NotFriends)?;
        if conversation.unread == 0 {
            return Ok(());
        }
        let (path, read) =
            (format!("/v1/conversations/{id}/read"), ReadUpTo { seq: conversation.seq });
        let marked: Result<(), _> = session(&self.transport, state).post(&path, &read).await;
        self.forget_if_revoked(marked.map_err(left)).await?;
        if let Some(conversation) = self.friends.conversations.get_mut(id)
            && conversation.is_up_to_date()
        {
            conversation.unread = 0;
        }
        Ok(())
    }

    /// Efface un message qui ne partira pas. Un message qui attend encore reste : il est
    /// peut-être déjà arrivé.
    pub async fn discard(&mut self, id: &ConversationId, message: &MessageId) -> Result<(), Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let conversation = self.friends.conversations.get_mut(id).ok_or(Error::NotFriends)?;
        let mut thread = Thread::load(&self.storage, state, id).await?;
        thread.outbox.retain(|waiting| waiting.id != *message || waiting.is_pending());
        thread.save(&self.storage, id).await?;
        conversation.follow(&thread);
        Ok(())
    }
}
