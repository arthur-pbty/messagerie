//! L'app telle qu'une interface la pilote : connectée à un compte, ou non.

use zeroize::Zeroizing;

use crate::{Device, DeviceState, Error, Transport, account, device};

pub struct Client<T> {
    transport: T,
    state: Option<DeviceState>,
    revision: u32,
}

impl<T: Transport> Client<T> {
    /// Reprend l'état enregistré. Un état illisible compte comme une app neuve.
    pub fn open(transport: T, saved: Option<&[u8]>) -> Self {
        Self { transport, state: saved.and_then(DeviceState::from_bytes), revision: 0 }
    }

    pub fn account(&self) -> Option<&DeviceState> {
        self.state.as_ref()
    }

    /// Ce que l'app doit enregistrer, chiffré, dès que `revision` change.
    /// `None` veut dire : tout effacer.
    pub fn saved(&self) -> Option<Zeroizing<Vec<u8>>> {
        self.state.as_ref().map(DeviceState::to_bytes)
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub async fn register(
        &mut self,
        name: &str,
        password: &str,
        device_name: &str,
    ) -> Result<(), Error> {
        let state = account::register(&self.transport, name, password, device_name).await?;
        self.replace(Some(state));
        Ok(())
    }

    /// La personne a noté son code : l'appareil n'a plus à le garder.
    pub fn confirm_code(&mut self) {
        if let Some(state) = &mut self.state {
            state.unconfirmed_code = None;
            self.revision += 1;
        }
    }

    pub async fn login(
        &mut self,
        account_id: &str,
        password: &str,
        device_name: &str,
    ) -> Result<(), Error> {
        let state = account::login(&self.transport, account_id, password, device_name).await?;
        self.replace(Some(state));
        Ok(())
    }

    /// Sert aussi à changer de mot de passe depuis un appareil déjà connecté.
    pub async fn recover(
        &mut self,
        account_id: &str,
        code: &str,
        new_password: &str,
        device_name: &str,
    ) -> Result<(), Error> {
        let state =
            account::recover(&self.transport, account_id, code, new_password, device_name).await?;
        let account_id = state.account_id;
        let previous = self.replace(Some(state));
        if let Some(previous) = previous.filter(|previous| previous.account_id == account_id) {
            // Si ça échoue, cet appareil apparaît deux fois dans la liste, sans plus.
            let _ = device::disconnect(&self.transport, &previous, &previous.device.id).await;
        }
        Ok(())
    }

    /// Les appareils connectés : celui-ci d'abord, puis du plus récent au plus ancien.
    pub async fn devices(&mut self) -> Result<Vec<Device>, Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let listed = device::devices(&self.transport, state).await;
        self.forget_if_revoked(listed)
    }

    pub async fn disconnect(&mut self, id: &str) -> Result<(), Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let id = id.parse().map_err(|_| Error::Server)?;
        let disconnected = device::disconnect(&self.transport, state, &id).await;
        self.forget_if_revoked(disconnected)
    }

    /// Déconnecte cet appareil, même s'il l'a déjà été depuis un autre.
    pub async fn logout(&mut self) -> Result<(), Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        match device::disconnect(&self.transport, state, &state.device.id).await {
            Ok(()) | Err(Error::SessionRevoked) => {
                self.replace(None);
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    /// Seul le serveur peut faire oublier un compte : une panne n'efface rien.
    fn forget_if_revoked<R>(&mut self, result: Result<R, Error>) -> Result<R, Error> {
        if matches!(result, Err(Error::SessionRevoked)) {
            self.replace(None);
        }
        result
    }

    fn replace(&mut self, state: Option<DeviceState>) -> Option<DeviceState> {
        self.revision += 1;
        std::mem::replace(&mut self.state, state)
    }
}
