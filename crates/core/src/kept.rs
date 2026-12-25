//! Les derniers messages d'une discussion, gardés sur l'appareil pour s'ouvrir sans
//! attendre le serveur. Lui seul fait foi : tout ce qui est ici se redemande.

use messagerie_proto::ConversationId;

use crate::{Change, Message, Record, Storage, sealed::encode};

/// Assez pour remplir l'écran et remonter un peu.
const KEPT: usize = 60;

/// Du plus ancien au plus récent.
#[derive(Default)]
pub(crate) struct Kept(pub(crate) Vec<Message>);

impl Kept {
    /// Illisible ou absent : rien n'est gardé.
    pub(crate) async fn load(storage: &impl Storage, id: &ConversationId) -> Self {
        let saved = storage.read(&key(id)).await.ok().flatten();
        Self(
            saved
                .and_then(|saved| ciborium::from_reader(saved.as_slice()).ok())
                .unwrap_or_default(),
        )
    }

    /// Un message éphémère n'est jamais gardé : personne ne l'effacerait à temps si
    /// l'app reste fermée.
    pub(crate) fn learn(&mut self, message: &Message) {
        self.0.retain(|kept| kept.id != message.id);
        if message.seq.is_some() && message.lasts.is_none() {
            self.0.push(message.clone());
        }
    }

    pub(crate) fn apply(&mut self, change: &Change) {
        self.0.iter_mut().for_each(|message| change.apply(message));
    }

    /// Un échec n'est pas grave : le serveur a tout.
    pub(crate) async fn save(mut self, storage: &impl Storage, id: &ConversationId) {
        self.0.sort_by_key(|message| message.seq);
        self.0.drain(..self.0.len().saturating_sub(KEPT));
        let record = Record { key: key(id), value: Some(encode(&self.0)) };
        let _ = storage.write(vec![record]).await;
    }

    pub(crate) fn erased(id: &ConversationId) -> Record {
        Record { key: key(id), value: None }
    }
}

fn key(id: &ConversationId) -> String {
    format!("messages/{id}")
}
