//! Recevoir et envoyer, une étape à la fois : la liste des discussions, puis
//! chacune de celles où il y a quelque chose à faire.

use messagerie_proto::{
    Bytes, ConversationId, DeviceId, MessageId,
    api::{
        ChangeAccepted, ChangeKind, Entries, Entry, EntryKind, ErrorCode, GroupState,
        MessageAccepted, NewChange, NewMessage, NewScheduled, Status,
    },
};
use serde_bytes::ByteBuf;

use super::{Client, friends::Friends};
use crate::{
    Change as MessageChange, Conversation, DeviceState, Error, Message, Outcome, SendState,
    Storage, Transport,
    content::Content,
    group::{Change, Group, Person, Read},
    kept::Kept,
    message::Copies,
    thread::{Thread, Waiting},
    transport::{Connection, Failed, session},
};

/// Un autre appareil a pu écrire entre notre lecture et notre envoi. Au-delà,
/// quelque chose ne va pas : mieux vaut réessayer plus tard.
const ATTEMPTS: usize = 5;
/// Un appareil renouvelle ses clés quand il n'y a pas touché depuis autant
/// d'entrées : une clé volée ne sert pas longtemps.
const RENEWED_EVERY: u64 = 50;

/// Ce que l'interface doit montrer après une étape.
#[derive(Default)]
pub struct Update {
    /// Reçus, envoyés, ou qui ne partiront pas. Un message déjà montré est à remplacer.
    pub messages: Vec<(ConversationId, Message)>,
    /// À appliquer ensuite aux messages montrés.
    pub changes: Vec<(ConversationId, MessageChange)>,
    /// Les discussions à relire avec `Client::messages`.
    pub reload: Vec<ConversationId>,
    /// Il reste des étapes.
    pub more: bool,
}

impl Update {
    pub(super) fn must_reload(&mut self, id: &ConversationId) {
        if !self.reload.contains(id) {
            self.reload.push(*id);
        }
    }
}

impl<T: Transport, S: Storage> Client<T, S> {
    /// Fait une étape. En cas d'erreur, rien n'est perdu : l'étape sera refaite.
    pub async fn sync(&mut self) -> Result<Update, Error> {
        self.save().await;
        let next = self.friends.todo.pop_first();
        let done = match &next {
            Some(id) => self.exchange(id).await,
            None => self.look_around().await,
        };
        if let Err(Error::Network) = done {
            self.friends.todo.extend(next);
        }
        self.forget_if_revoked(done).await?;
        let mut update = std::mem::take(&mut self.friends.update);
        update.more = !self.friends.todo.is_empty() || self.friends.outdated;
        Ok(update)
    }

    async fn look_around(&mut self) -> Result<(), Error> {
        self.list().await?;
        let Friends { conversations, todo, .. } = &mut self.friends;
        let busy = conversations.values().filter(|conversation| conversation.needs_attention());
        *todo = busy.map(|conversation| conversation.id).collect();
        Ok(())
    }

    async fn exchange(&mut self, id: &ConversationId) -> Result<(), Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let Friends { conversations, outdated, update, .. } = &mut self.friends;
        let Some(conversation) = conversations.get_mut(id) else { return Ok(()) };
        let thread = Thread::load(&self.storage, state, id).await?;
        let shown = (update.messages.len(), update.changes.len());
        let mut exchange = Exchange {
            server: session(&self.transport, state),
            storage: &self.storage,
            state,
            people: conversation.people(state),
            copies: Copies::of(state, conversation),
            conversation,
            outdated,
            update,
            group: thread.group.as_ref().and_then(|group| Group::from_bytes(group)),
            thread,
            changed: false,
        };
        let done = exchange.run().await;
        let Exchange { conversation, thread, .. } = exchange;
        conversation.follow(&thread);
        self.keep_up(id, shown).await;
        match done {
            // Cette discussion seule est en panne. Les autres continuent, et elle
            // aura un nouvel essai avec la prochaine nouveauté.
            Err(
                Failed::Unreadable
                | Failed::Refused(ErrorCode::InvalidRequest | ErrorCode::Internal),
            ) => Ok(()),
            done => Ok(done?),
        }
    }
}

impl<T: Transport, S: Storage> Client<T, S> {
    /// Ajoute aux messages gardés ce qui est arrivé depuis `(messages, changes)`.
    async fn keep_up(&self, id: &ConversationId, (messages, changes): (usize, usize)) {
        let update = &self.friends.update;
        if update.reload.contains(id) {
            // Ils ne sont peut-être plus vrais : `messages` les redonnera.
            let _ = self.storage.write(vec![Kept::erased(id)]).await;
            return;
        }
        let (messages, changes) = (&update.messages[messages..], &update.changes[changes..]);
        if messages.is_empty() && changes.is_empty() {
            return;
        }
        let mut kept = Kept::load(&self.storage, id).await;
        messages.iter().for_each(|(_, message)| kept.learn(message));
        changes.iter().for_each(|(_, change)| kept.apply(change));
        kept.save(&self.storage, id).await;
    }
}

/// Une étape sur une discussion.
struct Exchange<'a, S> {
    server: Connection<'a>,
    storage: &'a S,
    state: &'a DeviceState,
    people: [Person; 2],
    copies: Copies,
    conversation: &'a mut Conversation,
    outdated: &'a mut bool,
    update: &'a mut Update,
    thread: Thread,
    group: Option<Group>,
    /// `thread` ou `group` ne sont plus ce qu'il y a sur le disque.
    changed: bool,
}

enum Stop {
    /// Quelqu'un a changé la discussion entre-temps, ou nos clés ne la suivent
    /// plus : à reprendre depuis le début.
    Again,
    Failed(Failed),
}

impl From<Failed> for Stop {
    fn from(failed: Failed) -> Self {
        match failed {
            Failed::Refused(ErrorCode::Outdated) => Self::Again,
            failed => Self::Failed(failed),
        }
    }
}

impl<S: Storage> Exchange<'_, S> {
    async fn run(&mut self) -> Result<(), Failed> {
        let done = self.attempts().await;
        // Même après une coupure : refaire des clés déjà adoptées dérangerait
        // tous les autres appareils.
        if self.changed {
            self.save().await;
        }
        done
    }

    async fn attempts(&mut self) -> Result<(), Failed> {
        for _ in 0..ATTEMPTS {
            match self.attempt().await {
                Ok(()) => return Ok(()),
                Err(Stop::Again) => {}
                Err(Stop::Failed(Failed::Refused(ErrorCode::NotFriends))) => {
                    self.conversation.status = Status::Removed;
                }
                // Quittée depuis un autre appareil : la liste va le dire.
                Err(Stop::Failed(Failed::Refused(ErrorCode::NotFound))) => return Ok(()),
                Err(Stop::Failed(failed)) => return Err(failed),
            }
        }
        Err(Failed::Unreadable)
    }

    async fn attempt(&mut self) -> Result<(), Stop> {
        self.deposit().await?;
        if self.group.is_none() {
            self.enter().await?;
        }
        let gone = self.read().await?;
        // Sans disque, on peut lire, mais rien ne part : une clé dont l'usage
        // n'est pas enregistré servirait deux fois.
        if self.changed && !self.save().await {
            return Ok(());
        }
        self.send(&gone).await
    }

    /// Confie au serveur les messages programmés. Les clés du groupe n'y servent pas :
    /// elles auront changé quand ils partiront.
    async fn deposit(&mut self) -> Result<(), Failed> {
        while self.is_friend()
            && let Some(Waiting { id, content, at: Some(at), .. }) = self.thread.next(true).cloned()
        {
            let copies = self.copies.seal(id, &content).ok_or(Failed::Unreadable)?;
            let file = content.file_id();
            let new = NewScheduled { message_id: id, at, copies, file, replaces: false };
            match self.server.post(&self.path("scheduled"), &new).await {
                // Parti ou annulé, si une réponse s'était perdue.
                Ok(()) | Err(Failed::Refused(ErrorCode::MessageGone)) => {
                    self.thread.forget(&id);
                    self.changed = true;
                    self.reload();
                    // Sans disque, il sera déposé à nouveau, sans effet : plus tard.
                    if !self.save().await {
                        return Ok(());
                    }
                    *self.outdated = true;
                }
                Err(Failed::Refused(ErrorCode::FileGone)) => {
                    self.stop(SendState::Lost, |other| other.id == id);
                }
                Err(Failed::Refused(ErrorCode::InvalidRequest)) => {
                    self.stop(SendState::Refused, |other| other.id == id);
                }
                Err(failed) => return Err(failed),
            }
        }
        Ok(())
    }

    fn is_friend(&self) -> bool {
        self.conversation.status == Status::Friends
    }

    fn path(&self, end: &str) -> String {
        format!("/v1/conversations/{}/{end}", self.conversation.id)
    }

    /// Entre dans le groupe, ou en commence un s'il y a quelque chose à dire. Ce
    /// qui précède se lit dans l'historique.
    async fn enter(&mut self) -> Result<(), Stop> {
        let GroupState { last_seq, group_info } = self.server.get(&self.path("group")).await?;
        let id = self.conversation.id;
        self.update.must_reload(&id);
        self.thread.seq = last_seq;
        self.changed = true;
        // Entrer change les clés de tout le monde : inutile si le disque ne peut
        // pas garder les nôtres.
        if !self.is_friend() || !self.save().await {
            return Ok(());
        }
        let joined = group_info
            .and_then(|group_info| Group::join(&id, self.state, &self.people, &group_info.0).ok());
        if let Some((group, change)) = joined {
            match self.publish(ChangeKind::Change, group, change).await {
                // Un ami malveillant peut remplir un groupe jusqu'à ce que plus
                // personne n'y tienne : on fait comme s'il était abîmé.
                Err(Stop::Failed(Failed::Refused(ErrorCode::InvalidRequest))) => {}
                published => return published,
            }
        }
        if !self.thread.is_waiting() {
            return Ok(());
        }
        let (group, change) = Group::start(&id, self.state);
        self.publish(ChangeKind::Start, group, change).await
    }

    /// Adopte ces clés si le serveur accepte le changement.
    async fn publish(
        &mut self,
        kind: ChangeKind,
        group: Group,
        change: Change,
    ) -> Result<(), Stop> {
        let Change { mls, group_info, members } = change;
        let (mls, group_info) = (mls.map(Bytes), Bytes(group_info));
        let change = NewChange { kind, after: self.thread.seq, mls, group_info, members };
        let ChangeAccepted { seq } = self.server.post(&self.path("changes"), &change).await?;
        self.group = Some(group);
        self.thread.seq = seq;
        self.thread.last_change = seq;
        self.thread.changed_at = seq;
        self.changed = true;
        Ok(())
    }

    /// Lit la suite, et rend les appareils à exclure.
    async fn read(&mut self) -> Result<Vec<DeviceId>, Stop> {
        let path = self.path(&format!("entries?after={}", self.thread.seq));
        let Entries { entries, more, last_seq, last_change, gone } = self.server.get(&path).await?;
        // Trop de retard, ou une base ramenée en arrière : l'historique ira plus vite.
        let follows = !more
            && last_seq >= self.thread.seq
            && entries.iter().all(|entry| self.read_entry(entry))
            && (self.group.is_none() || last_change == self.thread.last_change);
        if follows { Ok(gone) } else { Err(self.lost()) }
    }

    /// Nos clés ne suivent plus : il faut entrer à nouveau.
    fn lost(&mut self) -> Stop {
        self.group = None;
        self.changed = true;
        Stop::Again
    }

    /// `false` si nos clés ne suivent plus.
    fn read_entry(&mut self, entry: &Entry) -> bool {
        let follows = match (entry.kind, entry.message_id) {
            (EntryKind::Start, _) => false,
            (EntryKind::Change, _) => self.read_change(entry),
            (EntryKind::Message, Some(id)) => self.read_message(entry, id),
            (EntryKind::Message, None) => true,
        };
        if follows {
            self.thread.seq = entry.seq;
            self.changed = true;
        }
        follows
    }

    /// Nos propres blocs ne se relisent pas.
    fn is_from_here(&self, entry: &Entry) -> bool {
        entry.device_id == self.state.device.id
    }

    fn read_change(&mut self, entry: &Entry) -> bool {
        // Le nôtre, mais l'app s'est arrêtée avant d'enregistrer les clés.
        if self.is_from_here(entry) {
            return false;
        }
        let (Some(group), Some(mls)) = (&mut self.group, &entry.mls) else { return false };
        let follows = matches!(group.read(&self.people, &mls.0), Ok(Read::Changed));
        if follows {
            self.thread.last_change = entry.seq;
        }
        follows
    }

    fn read_message(&mut self, entry: &Entry, id: MessageId) -> bool {
        let from_me = entry.from == self.state.account_id;
        if from_me {
            self.thread.forget(&id);
        }
        let from_here = self.is_from_here(entry);
        let mut content = None;
        if let (Some(group), Some(mls), false) = (&mut self.group, &entry.mls, from_here) {
            match group.read(&self.people, &mls.0) {
                Ok(Read::Message { from, id: read, content: found })
                    if from == entry.from && read == id =>
                {
                    content = Some(found);
                }
                // Le serveur ne laisse écrire qu'avec les clés du moment : les
                // nôtres n'en sont pas.
                _ => return false,
            }
        }
        if let Some(target) = entry.about {
            let content = content.and_then(|content| Content::from_bytes(&content));
            let change = content.and_then(|content| MessageChange::new(content, from_me));
            match change.filter(|change| change.message == target) {
                Some(change) => self.apply(change),
                // Le nôtre, ou trop ancien pour avoir encore son bloc.
                None => self.reload(),
            }
        } else if entry.copy.is_some() {
            let message = match content {
                Some(content) => {
                    let content = Content::from_bytes(&content);
                    let message = Message::sent(id, entry.seq, entry.at, from_me, content);
                    Some(Message { lasts: entry.lasts, ..message })
                }
                None => self.copies.message(entry),
            };
            message.into_iter().for_each(|message| self.show(message));
        }
        // Sinon, un autre de nos appareils l'a effacé avant que celui-ci le lise.
        true
    }

    fn show(&mut self, mut message: Message) {
        self.thread.apply_changes(&mut message);
        self.conversation.last_sent = Some(message.clone());
        self.update.messages.push((self.conversation.id, message));
    }

    fn apply(&mut self, change: MessageChange) {
        if let Some(last) = &mut self.conversation.last_sent {
            change.apply(last);
        }
        self.update.changes.push((self.conversation.id, change));
    }

    fn reload(&mut self) {
        self.update.must_reload(&self.conversation.id);
    }

    async fn send(&mut self, gone: &[DeviceId]) -> Result<(), Stop> {
        if !self.is_friend() {
            self.refuse();
        } else if self.thread.is_waiting() {
            self.renew(gone).await?;
        }
        while let Some(waiting) = self.thread.next(false).cloned() {
            let Some(group) = &mut self.group else { return Ok(()) };
            let content = waiting.content.to_bytes();
            let Ok(mls) = group.encrypt(self.state, &waiting.id, &content) else {
                return Err(self.lost());
            };
            if !self.save().await {
                return Ok(());
            }
            let message = NewMessage {
                message_id: waiting.id,
                last_change: self.thread.last_change,
                mls: Bytes(mls),
                copies: self.copies.seal(waiting.id, &waiting.content).ok_or(Failed::Unreadable)?,
                about: waiting.content.about(),
                file: waiting.content.file_id(),
                timer: match waiting.content {
                    Content::Timer { lasts } => Some(lasts.unwrap_or(0)),
                    _ => None,
                },
                quiet: matches!(
                    waiting.content,
                    Content::Call { outcome: Outcome::Answered { .. }, .. }
                ),
            };
            match self.server.post(&self.path("messages"), &message).await {
                Ok(sent) => self.sent(waiting, sent),
                // Son message a disparu entre-temps, ou ce n'est pas le nôtre. Ce
                // qui a déjà été montré se défait en relisant.
                Err(Failed::Refused(ErrorCode::MessageGone | ErrorCode::InvalidRequest))
                    if message.about.is_some() =>
                {
                    self.thread.forget(&waiting.id);
                    self.changed = true;
                    self.reload();
                }
                Err(Failed::Refused(ErrorCode::FileGone)) => {
                    self.stop(SendState::Lost, |other| other.id == waiting.id)
                }
                Err(failed) => return Err(failed.into()),
            }
        }
        Ok(())
    }

    /// Exclut les appareils déconnectés avant de leur écrire, et renouvelle de
    /// temps en temps les clés de celui-ci.
    async fn renew(&mut self, gone: &[DeviceId]) -> Result<(), Stop> {
        let old = self.thread.seq.saturating_sub(self.thread.changed_at) >= RENEWED_EVERY;
        let Some(group) = self.group.as_ref().filter(|_| old || !gone.is_empty()) else {
            return Ok(());
        };
        match group.change(self.state, gone) {
            Ok((group, change)) => self.publish(ChangeKind::Change, group, change).await,
            Err(_) => Err(self.lost()),
        }
    }

    fn sent(&mut self, waiting: Waiting, sent: MessageAccepted) {
        let MessageAccepted { seq, at, lasts } = sent;
        if let Content::Timer { lasts } = waiting.content {
            self.conversation.settled_lasts = lasts;
        }
        self.thread.forget(&waiting.id);
        // Sinon, quelqu'un d'autre a écrit juste avant : on relira les deux.
        if seq == self.thread.seq + 1 {
            self.thread.seq = seq;
        }
        self.changed = true;
        match waiting.change() {
            Some(change) => self.apply(change),
            None => {
                let message = Message::sent(waiting.id, seq, at, true, Some(waiting.content));
                self.show(Message { lasts, ..message });
            }
        }
    }

    /// Les nouveaux messages restent visibles. Les changements, eux, se défont.
    fn refuse(&mut self) {
        let before = self.thread.outbox.len();
        self.thread.outbox.retain(|waiting| waiting.content.about().is_none());
        if self.thread.outbox.len() != before {
            self.changed = true;
            self.reload();
        }
        self.stop(SendState::Missed, Waiting::is_scheduled);
        self.stop(SendState::Refused, |_| true);
    }

    /// Ceux-là ne partiront pas, mais restent visibles.
    fn stop(&mut self, state: SendState, concerns: impl Fn(&Waiting) -> bool) {
        let id = self.conversation.id;
        let waiting = self.thread.outbox.iter_mut().filter(|waiting| waiting.is_pending());
        for waiting in waiting.filter(|waiting| concerns(waiting)) {
            waiting.state = state;
            self.changed = true;
            if waiting.is_scheduled() {
                // Il n'a pas sa place dans la discussion, mais dans une liste à part.
                self.update.must_reload(&id);
            } else {
                self.update.messages.extend(waiting.shown().map(|shown| (id, shown)));
            }
        }
    }

    /// `false` si le disque refuse.
    async fn save(&mut self) -> bool {
        self.thread.forget_group();
        self.thread.group =
            self.group.as_ref().map(|group| ByteBuf::from(std::mem::take(&mut *group.to_bytes())));
        let saved = self.thread.save(self.storage, &self.conversation.id).await.is_ok();
        self.changed &= !saved;
        saved
    }
}
