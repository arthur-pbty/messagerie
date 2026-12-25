//! L'app telle qu'une interface la pilote : connectée à un compte, ou non.

mod calls;
mod friends;
mod messages;
mod push;
mod scheduled;
mod sync;

pub use self::{
    messages::{Draft, Page},
    sync::Update,
};

use messagerie_proto::api::{ChangeSettings, ErrorCode, Settings, StorageUse};

use self::friends::Friends;
use crate::{
    Arrival, Arriving, Device, DeviceState, Error, Record, Storage, Transfers, Transport, Waiter,
    account::{self, Renewal},
    device,
    invitation::Pending,
    sealed::encode,
    transport::{Failed, session},
};

const STATE: &str = "state";
const INVITATION: &str = "invitation";

pub struct Client<T, S> {
    transport: T,
    storage: S,
    state: Option<DeviceState>,
    invitation: Option<Pending>,
    friends: Friends,
    /// Ce qu'il reste à écrire pour que le disque corresponde à `state` et à
    /// `invitation`.
    unsaved: Option<Change>,
    /// Les anciennes connexions de cet appareil, à fermer une fois la nouvelle
    /// enregistrée : si l'app se fermait entre les deux, il ne resterait rien.
    replaced: Vec<DeviceState>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    /// Le même compte : ses autres données restent.
    State,
    /// Un autre compte, ou plus aucun : rien de l'ancien ne doit rester.
    Everything,
}

impl<T: Transport, S: Storage> Client<T, S> {
    /// Reprend ce qui est enregistré. Un état illisible compte comme une app neuve.
    pub async fn open(transport: T, storage: S) -> Result<Self, Error> {
        let saved = storage.read(STATE).await?;
        let state = saved.and_then(|saved| DeviceState::from_bytes(&saved));
        let saved = storage.read(INVITATION).await?;
        let invitation = saved.and_then(|saved| ciborium::from_reader(saved.as_slice()).ok());
        let friends = match &state {
            Some(state) => Friends::recall(&storage, state).await,
            None => Friends::default(),
        };
        Ok(Self {
            transport,
            storage,
            state,
            invitation,
            friends,
            unsaved: None,
            replaced: Vec::new(),
        })
    }

    pub fn account(&self) -> Option<&DeviceState> {
        self.state.as_ref()
    }

    /// De quoi attendre la suite de ce que `sync` a rendu. `None` sans compte.
    /// L'attente a son propre `transport` : l'app doit pouvoir l'interrompre.
    pub fn waiter<W: Transport>(&self, transport: W) -> Option<Waiter<W>> {
        let state = self.state.as_ref()?;
        Some(Waiter::new(transport, state, self.friends.version, self.friends.calls.heard))
    }

    /// De quoi envoyer et recevoir des fichiers, avec leur propre `transport`.
    /// `None` sans compte.
    pub fn transfers<W: Transport>(&self, transport: W) -> Option<Transfers<W>> {
        Some(Transfers::new(transport, self.state.as_ref()?))
    }

    /// Les réglages du compte, les mêmes sur tous ses appareils.
    pub async fn settings(&mut self) -> Result<Settings, Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let settings = session(&self.transport, state).get("/v1/account/settings").await;
        self.forget_if_revoked(settings.map_err(Error::from)).await
    }

    /// Garder moins longtemps efface tout de suite.
    pub async fn change_settings(&mut self, change: ChangeSettings) -> Result<(), Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let path = "/v1/account/settings";
        let saved = session(&self.transport, state).post(path, &change).await;
        self.forget_if_revoked(saved.map_err(Error::from)).await
    }

    /// La place que prennent nos fichiers sur le serveur.
    pub async fn storage_use(&mut self) -> Result<StorageUse, Error> {
        self.save().await;
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let used = session(&self.transport, state).get("/v1/account/storage").await;
        self.forget_if_revoked(used.map_err(Error::from)).await
    }

    /// Le disque refuse d'écrire : tout marche encore, mais fermer l'app ferait
    /// perdre ce qui a changé. Chaque appel suivant réessaie.
    pub fn unsaved(&self) -> bool {
        self.unsaved.is_some()
    }

    pub async fn register(
        &mut self,
        name: &str,
        password: &str,
        device_name: &str,
    ) -> Result<(), Error> {
        let state = account::register(&self.transport, name, password, device_name).await?;
        self.enter(state).await;
        Ok(())
    }

    /// La personne a noté son code : l'appareil n'a plus à le garder.
    pub async fn confirm_code(&mut self) {
        if let Some(state) = &mut self.state {
            state.unconfirmed_code = None;
            self.changed(Change::State).await;
        }
    }

    pub async fn login(
        &mut self,
        account_id: &str,
        password: &str,
        device_name: &str,
    ) -> Result<(), Error> {
        let state = account::login(&self.transport, account_id, password, device_name).await?;
        self.enter(state).await;
        Ok(())
    }

    /// Montre cet appareil à un téléphone déjà connecté, qui le fera entrer.
    pub async fn arrive(&mut self, device_name: &str) -> Result<Arrival, Error> {
        self.save().await;
        let arrival = Arrival::new(device_name);
        arrival.open(&self.transport).await?;
        Ok(arrival)
    }

    /// Entre, si un téléphone nous a accueilli. À redemander tant que ce n'est pas le cas.
    pub async fn collect(&mut self, arrival: &Arrival) -> Result<bool, Error> {
        // Déjà entré. Le refaire déconnecterait l'appareil qu'il croirait remplacer : lui-même.
        if self.state.as_ref().is_some_and(|state| arrival.is_from(&state.device)) {
            return Ok(true);
        }
        let Some(state) = arrival.collect(&self.transport).await? else { return Ok(false) };
        self.enter(state).await;
        Ok(true)
    }

    /// Fait entrer dans ce compte l'appareil dont on vient de lire le code.
    pub async fn welcome(&mut self, arriving: &Arriving, password: &str) -> Result<(), Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        account::welcome(&self.transport, state.account_id, arriving, password).await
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
        self.enter(state).await;
        Ok(())
    }

    /// Efface le compte partout, pour toujours. Si la réponse se perd, le compte
    /// reste affiché : la demande suivante apprendra qu'il n'existe plus.
    pub async fn delete_account(&mut self, password: &str) -> Result<(), Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let deleted = account::delete(&self.transport, state, password).await;
        self.forget_if_revoked(deleted).await?;
        self.invitation = None;
        self.forget().await;
        Ok(())
    }

    /// Remplace le code de secours. Le nouveau est dans `unconfirmed_code`.
    pub async fn renew_recovery_code(&mut self, password: &str) -> Result<(), Error> {
        self.save().await;
        let state = self.state.as_mut().ok_or(Error::SessionRevoked)?;
        let renewal = Renewal::prepare(&self.transport, state, password).await?;

        // Noté avant l'envoi : si l'app s'arrête en route, la personne ne doit
        // pas compter sur un code qui ne marche peut-être plus.
        let code = state.unconfirmed_code.take();
        let in_doubt = std::mem::replace(&mut state.recovery_in_doubt, true);
        self.changed(Change::State).await;
        let sent = if self.unsaved() { None } else { Some(self.send_renewal(&renewal).await) };

        let state = self.state.as_mut().ok_or(Error::SessionRevoked)?;
        let result = match sent {
            Some(Ok(())) => {
                state.unconfirmed_code = Some(renewal.code);
                state.recovery_in_doubt = false;
                Ok(())
            }
            // Le serveur l'a peut-être fait quand même.
            Some(Err(
                failed @ (Failed::Network
                | Failed::Unreadable
                | Failed::Refused(ErrorCode::Internal)),
            )) => return Err(failed.into()),
            refused => {
                state.unconfirmed_code = code;
                state.recovery_in_doubt = in_doubt;
                Err(refused.and_then(Result::err).map_or(Error::Storage, Error::from))
            }
        };
        self.changed(Change::State).await;
        self.forget_if_revoked(result).await
    }

    async fn send_renewal(&self, renewal: &Renewal) -> Result<(), Failed> {
        let state = self.state.as_ref().ok_or(Failed::Refused(ErrorCode::SessionRevoked))?;
        renewal.send(&self.transport, state).await
    }

    /// Les appareils connectés : celui-ci d'abord, puis du plus récent au plus ancien.
    pub async fn devices(&mut self) -> Result<Vec<Device>, Error> {
        self.save().await;
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let listed = device::devices(&self.transport, state).await;
        self.forget_if_revoked(listed).await
    }

    pub async fn disconnect(&mut self, id: &str) -> Result<(), Error> {
        self.save().await;
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        let id = id.parse().map_err(|_| Error::Server)?;
        let disconnected = device::disconnect(&self.transport, state, &id).await;
        self.forget_if_revoked(disconnected).await
    }

    /// Déconnecte cet appareil, même s'il l'a déjà été depuis un autre.
    pub async fn logout(&mut self) -> Result<(), Error> {
        let state = self.state.as_ref().ok_or(Error::SessionRevoked)?;
        match device::disconnect(&self.transport, state, &state.device.id).await {
            Ok(()) | Err(Error::SessionRevoked) => {
                self.invitation = None;
                self.forget().await;
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    async fn enter(&mut self, state: DeviceState) {
        let account_id = state.account_id;
        let previous = self.state.replace(state);
        let other_account =
            previous.as_ref().is_some_and(|previous| previous.account_id != account_id);
        if other_account {
            self.replaced.clear();
            self.friends = Friends::default();
            self.changed(Change::Everything).await;
        } else {
            self.replaced.extend(previous);
            self.changed(Change::State).await;
        }
    }

    /// Seul le serveur peut faire oublier un compte : une panne n'efface rien.
    async fn forget_if_revoked<R>(&mut self, result: Result<R, Error>) -> Result<R, Error> {
        if matches!(result, Err(Error::SessionRevoked)) {
            self.forget().await;
        }
        result
    }

    /// Un lien ouvert n'appartient encore à aucun compte : il reste, pour servir
    /// à la prochaine connexion.
    async fn forget(&mut self) {
        self.state = None;
        self.friends = Friends::default();
        self.replaced.clear();
        self.changed(Change::Everything).await;
    }

    async fn changed(&mut self, change: Change) {
        if self.unsaved != Some(Change::Everything) {
            self.unsaved = Some(change);
        }
        self.save().await;
    }

    /// Un échec n'arrête rien : cacher à quelqu'un son nouveau code de secours
    /// parce que son disque est plein serait bien pire.
    async fn save(&mut self) {
        let Some(change) = self.unsaved else { return };
        let state = self.state.as_ref().map(DeviceState::to_bytes);
        let invitation = self.invitation.as_ref().map(encode);
        let records = vec![
            Record { key: STATE.to_owned(), value: state },
            Record { key: INVITATION.to_owned(), value: invitation },
        ];
        let saved = match change {
            Change::State => self.storage.write(records).await,
            Change::Everything => self.storage.replace(records).await,
        };
        if saved.is_err() {
            return;
        }
        self.unsaved = None;
        for replaced in std::mem::take(&mut self.replaced) {
            // Si ça échoue, cet appareil apparaît deux fois dans la liste, sans plus.
            let _ = device::disconnect(&self.transport, &replaced, &replaced.device.id).await;
        }
    }
}
