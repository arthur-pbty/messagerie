//! Appeler : les signaux dans les deux sens, l'accès au relais, et la ligne que
//! l'appel laisse dans la discussion.

use std::collections::VecDeque;

use messagerie_proto::{
    ConversationId, MessageId,
    api::{ErrorCode, NewSignal, Relay, Signals, Status},
};
use sha2::{Digest, Sha256};

use super::Client;
use crate::{
    CallSignal, Error, Heard, Outcome, Storage, Transport,
    content::Content,
    message::Copies,
    transport::{Failed, left, session},
};

/// Assez pour tout ce que le serveur garde.
const REMEMBERED: usize = 200;

/// Ce que cet appareil a déjà entendu.
#[derive(Default)]
pub(super) struct Calls {
    /// Voir `Signals::last`.
    pub(super) heard: u64,
    /// Le serveur ne peut pas faire entendre deux fois le même.
    known: VecDeque<[u8; 32]>,
}

impl Calls {
    /// `false` si ce signal a déjà été entendu.
    fn is_new(&mut self, copy: &[u8]) -> bool {
        let hash = Sha256::digest(copy).into();
        if self.known.contains(&hash) {
            return false;
        }
        if self.known.len() == REMEMBERED {
            self.known.pop_front();
        }
        self.known.push_back(hash);
        true
    }
}

impl<T: Transport, S: Storage> Client<T, S> {
    /// Dit quelque chose à tous les appareils des deux comptes, sauf celui-ci.
    pub async fn signal(
        &mut self,
        id: &ConversationId,
        call: &MessageId,
        signal: CallSignal,
    ) -> Result<(), Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let conversation = self.friends.conversations.get(id).ok_or(Error::NotFriends)?;
        let content = signal.to_bytes(state.device.id)?;
        let copies = Copies::of(state, conversation).seal_signal(*call, &content);
        let typing = signal == CallSignal::Typing;
        let ring = matches!(signal, CallSignal::Ring { .. });
        let new = NewSignal { call: *call, copies: copies.ok_or(Error::Server)?, typing, ring };
        let path = format!("/v1/conversations/{id}/signals");
        let sent = session(&self.transport, state).post(&path, &new).await;
        self.forget_if_revoked(sent.map_err(left)).await
    }

    /// Dit à l'ami que nous écrivons. Il l'oublie après quelques secondes.
    pub async fn typing(&mut self, id: &ConversationId) -> Result<(), Error> {
        self.signal(id, &MessageId::random(), CallSignal::Typing).await
    }

    /// Ce qui a été dit depuis la dernière fois. Ce que rien ne prouve, ou que cette
    /// app ne comprend pas, est ignoré.
    pub async fn signals(&mut self) -> Result<Vec<Heard>, Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let path = format!("/v1/signals?after={}", self.friends.calls.heard);
        let signals = session(&self.transport, state).get(&path).await;
        let Signals { last, signals } = match signals {
            Ok(signals) => signals,
            // Un serveur pas encore à jour.
            Err(Failed::Refused(ErrorCode::NotFound)) => return Ok(Vec::new()),
            Err(failed) => return self.forget_if_revoked(Err(failed.into())).await,
        };
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        self.friends.calls.heard = last;
        let mut heard = Vec::new();
        for signal in signals {
            let conversation = self.friends.conversations.get(&signal.conversation);
            let conversation = conversation.filter(|found| found.status == Status::Friends);
            let Some(conversation) = conversation else { continue };
            let opened = Copies::of(state, conversation).open_signal(&signal);
            if let Some(understood) = opened
                && self.friends.calls.is_new(&signal.copy.0)
            {
                heard.push(Heard {
                    conversation: signal.conversation,
                    call: signal.call,
                    from_me: signal.from == state.account_id,
                    device: signal.device_id,
                    signal: understood,
                });
            }
        }
        Ok(heard)
    }

    /// Par où passer si les deux appareils ne se joignent pas directement.
    pub async fn relay(&mut self) -> Result<Relay, Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let relay = session(&self.transport, state).get("/v1/relay").await;
        self.forget_if_revoked(relay.map_err(Error::from)).await
    }

    /// La ligne d'un appel que nous avons passé, écrite sans réseau. La redire ne la
    /// double pas : elle porte le numéro de l'appel.
    pub async fn log_call(
        &mut self,
        id: &ConversationId,
        call: MessageId,
        video: bool,
        outcome: Outcome,
    ) -> Result<(), Error> {
        let content = Content::Call { video, outcome: outcome.sensible() };
        self.post_as(id, call, content, None).await.map(drop)
    }
}
