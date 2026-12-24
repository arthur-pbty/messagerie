//! Attendre des nouveautés sans occuper l'app.

use messagerie_proto::api::Latest;
use zeroize::Zeroizing;

use crate::{DeviceState, Error, Transport, transport::with_token};

/// Séparé de `Client`, qui reste libre d'écrire pendant l'attente. Après chaque
/// `Client::sync`, en demander un nouveau.
pub struct Waiter<T> {
    transport: T,
    token: Zeroizing<String>,
    /// Ce que l'app connaît déjà.
    version: u64,
    /// Le dernier signal d'appel entendu.
    heard: u64,
}

impl<T: Transport> Waiter<T> {
    pub(crate) fn new(transport: T, state: &DeviceState, version: u64, heard: u64) -> Self {
        Self { transport, token: Zeroizing::new(state.token.clone()), version, heard }
    }

    /// Rend la main dès qu'il y a du nouveau, ou au bout de 25 secondes. Dans les
    /// deux cas, et si l'appareil a été déconnecté, `Client::sync` puis
    /// `Client::signals` diront la suite. Rend `true` si un signal d'appel attend.
    pub async fn wait(&self) -> Result<bool, Error> {
        let path = format!("/v1/wait?since={}&heard={}", self.version, self.heard);
        let latest: Latest = with_token(&self.transport, &self.token).get(&path).await?;
        Ok(latest.signal != self.heard)
    }
}
