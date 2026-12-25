//! Être réveillé quand l'app est fermée.

use messagerie_proto::api::{PushKey, Subscription};

use super::Client;
use crate::{Error, Storage, Transport, transport::session};

const PATH: &str = "/v1/push";

impl<T: Transport, S: Storage> Client<T, S> {
    /// La clé avec laquelle s'abonner. `None` si ce serveur ne prévient pas.
    pub async fn push_key(&mut self) -> Result<Option<String>, Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let key = session(&self.transport, state).get("/v1/push/key").await;
        let PushKey { key } = self.forget_if_revoked(key.map_err(Error::from)).await?;
        Ok(key)
    }

    /// Réveille cet appareil à cette adresse, à la place de la précédente.
    pub async fn subscribe(
        &mut self,
        endpoint: String,
        auth: String,
        silent: bool,
    ) -> Result<(), Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let subscription = Subscription { endpoint, auth, silent };
        let done = session(&self.transport, state).post(PATH, &subscription).await;
        self.forget_if_revoked(done.map_err(Error::from)).await
    }

    pub async fn unsubscribe(&mut self) -> Result<(), Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let done = session(&self.transport, state).delete(PATH).await;
        self.forget_if_revoked(done.map_err(Error::from)).await
    }
}
