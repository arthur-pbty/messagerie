//! Façade du noyau pour le navigateur.
//!
//! Les erreurs sont lancées sous forme de texte : le code de `Error::code`.
#![cfg(target_arch = "wasm32")]

mod disk;
mod fetch;
mod shown;

use js_sys::Uint8Array;
use messagerie_core::{
    Attachment, AttachmentKind, Client, Draft, Error, Outcome, Transfers, Upload, Waiter,
};
use messagerie_proto::{ConversationId, MessageId};
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::prelude::*;
use web_sys::AbortSignal;
use zeroize::Zeroizing;

use crate::{
    disk::Disk,
    fetch::{Fetch, Limit},
};

#[wasm_bindgen(start)]
fn start() {
    std::panic::set_hook(Box::new(|panic| {
        web_sys::console::error_1(&panic.to_string().into());
    }));
}

/// Cet appareil, qui attend d'être accueilli.
#[wasm_bindgen]
pub struct Arrival(messagerie_core::Arrival);

#[wasm_bindgen]
impl Arrival {
    /// Le QR code à montrer, comme `qr`, et le temps qu'il dure en secondes.
    pub fn shown(&self) -> String {
        let squares = messagerie_core::qr(&self.0.text());
        json!({ "squares": squares, "expiresIn": messagerie_core::ARRIVAL_SECONDS }).to_string()
    }
}

/// Une seule méthode à la fois : attendre la fin de chacune avant la suivante.
#[wasm_bindgen]
pub struct Core(Client<Fetch, Disk>);

#[wasm_bindgen]
impl Core {
    /// `limit` dit, avant chaque demande au serveur, quand l'abandonner.
    pub async fn open(disk: Disk, limit: Limit) -> Result<Self, JsValue> {
        Client::open(Fetch::Limited(limit), disk).await.map(Self).map_err(code)
    }

    /// Le compte en JSON, ou `null`.
    pub fn account(&self) -> String {
        let account = self.0.account().map(|state| {
            json!({
                "id": state.account_id,
                "name": state.name,
                "unconfirmedCode": state.unconfirmed_code,
                "recoveryInDoubt": state.recovery_in_doubt,
                "unsaved": self.0.unsaved(),
            })
        });
        json!(account).to_string()
    }

    pub async fn register(
        &mut self,
        name: String,
        password: String,
        device_name: String,
    ) -> Result<(), JsValue> {
        let password = Zeroizing::new(password);
        self.0.register(&name, &password, &device_name).await.map_err(code)
    }

    #[wasm_bindgen(js_name = confirmCode)]
    pub async fn confirm_code(&mut self) {
        self.0.confirm_code().await;
    }

    pub async fn login(
        &mut self,
        id: String,
        password: String,
        device_name: String,
    ) -> Result<(), JsValue> {
        let password = Zeroizing::new(password);
        self.0.login(&id, &password, &device_name).await.map_err(code)
    }

    /// Montre cet appareil à un téléphone déjà connecté, qui le fera entrer.
    pub async fn arrive(&mut self, device_name: String) -> Result<Arrival, JsValue> {
        self.0.arrive(&device_name).await.map(Arrival).map_err(code)
    }

    /// `true` une fois entré. À redemander tant que ce n'est pas le cas.
    pub async fn collect(&mut self, arrival: &Arrival) -> Result<bool, JsValue> {
        self.0.collect(&arrival.0).await.map_err(code)
    }

    pub async fn recover(
        &mut self,
        id: String,
        recovery_code: String,
        new_password: String,
        device_name: String,
    ) -> Result<(), JsValue> {
        let (recovery_code, new_password) =
            (Zeroizing::new(recovery_code), Zeroizing::new(new_password));
        self.0.recover(&id, &recovery_code, &new_password, &device_name).await.map_err(code)
    }

    /// Les appareils en JSON.
    pub async fn devices(&mut self) -> Result<String, JsValue> {
        let devices = self.0.devices().await.map_err(code)?;
        let devices = devices.iter().map(|device| {
            json!({
                "id": device.id,
                "name": device.name,
                "lastSeenAt": device.last_seen_at,
                "current": device.current,
                "verified": device.verified,
            })
        });
        Ok(json!(devices.collect::<Vec<_>>()).to_string())
    }

    pub async fn disconnect(&mut self, id: String) -> Result<(), JsValue> {
        self.0.disconnect(&id).await.map_err(code)
    }

    pub async fn logout(&mut self) -> Result<(), JsValue> {
        self.0.logout().await.map_err(code)
    }

    #[wasm_bindgen(js_name = deleteAccount)]
    pub async fn delete_account(&mut self, password: String) -> Result<(), JsValue> {
        let password = Zeroizing::new(password);
        self.0.delete_account(&password).await.map_err(code)
    }

    #[wasm_bindgen(js_name = renewRecoveryCode)]
    pub async fn renew_recovery_code(&mut self, password: String) -> Result<(), JsValue> {
        let password = Zeroizing::new(password);
        self.0.renew_recovery_code(&password).await.map_err(code)
    }

    /// `{ secret, expiresIn }` en JSON.
    pub async fn invite(&mut self) -> Result<String, JsValue> {
        let invitation = self.0.invite().await.map_err(code)?;
        let (secret, expires_in) = (invitation.secret, invitation.expires_in);
        Ok(json!({ "secret": secret, "expiresIn": expires_in }).to_string())
    }

    /// L'invitation en JSON, ou `{ conversation }` si cette personne est déjà
    /// une amie.
    #[wasm_bindgen(js_name = openInvitation)]
    pub async fn open_invitation(&mut self, secret: String) -> Result<String, JsValue> {
        match self.0.open_invitation(&secret).await {
            Ok(invited) => Ok(shown::invited(&invited).to_string()),
            Err(Error::AlreadyFriends(id)) => Ok(json!({ "conversation": id }).to_string()),
            Err(error) => Err(code(error)),
        }
    }

    /// Le lien ouvert en JSON, ou `null`.
    #[wasm_bindgen(js_name = pendingInvitation)]
    pub fn pending_invitation(&self) -> String {
        json!(self.0.pending_invitation().as_ref().map(shown::invited)).to_string()
    }

    #[wasm_bindgen(js_name = forgetInvitation)]
    pub async fn forget_invitation(&mut self) {
        self.0.forget_invitation().await;
    }

    /// Rend l'ID de la discussion.
    #[wasm_bindgen(js_name = acceptInvitation)]
    pub async fn accept_invitation(&mut self) -> Result<String, JsValue> {
        self.0.accept_invitation().await.map(|id| id.to_string()).map_err(code)
    }

    /// Les discussions en JSON, dans l'ordre où les montrer.
    pub fn conversations(&self) -> String {
        let conversations = self.0.conversations().into_iter().map(shown::conversation);
        json!(conversations.collect::<Vec<_>>()).to_string()
    }

    #[wasm_bindgen(js_name = setNickname)]
    pub async fn set_nickname(
        &mut self,
        id: String,
        nickname: Option<String>,
    ) -> Result<(), JsValue> {
        self.0.set_nickname(&conversation(&id)?, nickname.as_deref()).await.map_err(code)
    }

    #[wasm_bindgen(js_name = removeFriend)]
    pub async fn remove_friend(&mut self, id: String) -> Result<(), JsValue> {
        self.0.remove_friend(&conversation(&id)?).await.map_err(code)
    }

    /// `draft` est `{ text, file?, replyTo?, at? }` en JSON. Rend le message en JSON, enregistré
    /// mais pas encore parti.
    pub async fn compose(&mut self, id: String, draft: String) -> Result<String, JsValue> {
        let draft = written(&draft)?;
        let message = self.0.compose(&conversation(&id)?, draft).await.map_err(code)?;
        Ok(shown::message(&message).to_string())
    }

    /// Nos messages programmés, en JSON.
    pub async fn scheduled(&mut self, id: String) -> Result<String, JsValue> {
        let scheduled = self.0.scheduled(&conversation(&id)?).await.map_err(code)?;
        Ok(json!(scheduled.iter().map(shown::message).collect::<Vec<_>>()).to_string())
    }

    /// Ceux que le serveur n'a pas, en JSON.
    #[wasm_bindgen(js_name = scheduledHere)]
    pub async fn scheduled_here(&mut self, id: String) -> Result<String, JsValue> {
        let scheduled = self.0.scheduled_here(&conversation(&id)?).await.map_err(code)?;
        Ok(json!(scheduled.iter().map(shown::message).collect::<Vec<_>>()).to_string())
    }

    /// `draft` est comme pour `compose`. Sans heure, le message part tout de suite.
    pub async fn reschedule(
        &mut self,
        id: String,
        changed: String,
        draft: String,
    ) -> Result<(), JsValue> {
        let (id, changed, draft) = (conversation(&id)?, message(&changed)?, written(&draft)?);
        self.0.reschedule(&id, &changed, draft).await.map_err(code)
    }

    pub async fn unschedule(&mut self, id: String, cancelled: String) -> Result<(), JsValue> {
        self.0.unschedule(&conversation(&id)?, &message(&cancelled)?).await.map_err(code)
    }

    /// Sans `emoji`, retire notre réaction.
    pub async fn react(
        &mut self,
        id: String,
        to: String,
        emoji: Option<String>,
    ) -> Result<(), JsValue> {
        let (id, to) = (conversation(&id)?, message(&to)?);
        self.0.react(&id, &to, emoji.as_deref()).await.map_err(code)
    }

    pub async fn edit(
        &mut self,
        id: String,
        to: String,
        text: String,
        reply_to: Option<String>,
    ) -> Result<(), JsValue> {
        let (id, to) = (conversation(&id)?, message(&to)?);
        let reply_to = reply_to.as_deref().map(message).transpose()?;
        self.0.edit(&id, &to, &text, reply_to).await.map_err(code)
    }

    #[wasm_bindgen(js_name = deleteForAll)]
    pub async fn delete_for_all(&mut self, id: String, to: String) -> Result<(), JsValue> {
        self.0.delete_for_all(&conversation(&id)?, &message(&to)?).await.map_err(code)
    }

    #[wasm_bindgen(js_name = deleteForMe)]
    pub async fn delete_for_me(&mut self, id: String, to: String) -> Result<(), JsValue> {
        self.0.delete_for_me(&conversation(&id)?, &message(&to)?).await.map_err(code)
    }

    /// Les messages trouvés, en JSON.
    pub async fn find(&mut self, id: String, wanted: Vec<String>) -> Result<String, JsValue> {
        let wanted = wanted.iter().map(|id| message(id)).collect::<Result<Vec<_>, _>>()?;
        let found = self.0.find(&conversation(&id)?, &wanted).await.map_err(code)?;
        Ok(json!(found.iter().map(shown::message).collect::<Vec<_>>()).to_string())
    }

    /// `{ messages, more }` en JSON.
    pub async fn messages(&mut self, id: String, before: Option<u32>) -> Result<String, JsValue> {
        let page = self.0.messages(&conversation(&id)?, before.map(u64::from)).await;
        let page = page.map_err(code)?;
        let messages: Vec<_> = page.messages.iter().map(shown::message).collect();
        Ok(json!({ "messages": messages, "more": page.more }).to_string())
    }

    #[wasm_bindgen(js_name = markRead)]
    pub async fn mark_read(&mut self, id: String) -> Result<(), JsValue> {
        self.0.mark_read(&conversation(&id)?).await.map_err(code)
    }

    pub async fn discard(&mut self, id: String, refused: String) -> Result<(), JsValue> {
        self.0.discard(&conversation(&id)?, &message(&refused)?).await.map_err(code)
    }

    /// Fait une étape : `{ messages, changes, reload, more }` en JSON. À rappeler tant que
    /// `more` est vrai.
    pub async fn sync(&mut self) -> Result<String, JsValue> {
        let update = self.0.sync().await.map_err(code)?;
        Ok(shown::update(&update).to_string())
    }

    /// De quoi attendre la suite de ce que `sync` a rendu, tant que `signal` le
    /// permet. `undefined` sans compte.
    pub fn waiter(&self, signal: AbortSignal) -> Option<News> {
        self.0.waiter(Fetch::Until(signal)).map(News)
    }

    /// De quoi envoyer ou recevoir un fichier. `undefined` sans compte. `limit` dit,
    /// avant chaque morceau, quand l'abandonner.
    pub fn files(&self, limit: Limit) -> Option<Files> {
        self.0.transfers(Fetch::Limited(limit)).map(Files)
    }

    /// `signal` est en JSON.
    pub async fn signal(
        &mut self,
        id: String,
        call: String,
        signal: String,
    ) -> Result<(), JsValue> {
        let signal = serde_json::from_str(&signal).map_err(|_| code(Error::InvalidMessage))?;
        self.0.signal(&conversation(&id)?, &message(&call)?, signal).await.map_err(code)
    }

    /// Ce qui a été entendu depuis la dernière fois, en JSON.
    pub async fn signals(&mut self) -> Result<String, JsValue> {
        let heard = self.0.signals().await.map_err(code)?;
        Ok(json!(heard.iter().map(shown::heard).collect::<Vec<_>>()).to_string())
    }

    /// Dit à l'ami que nous écrivons.
    pub async fn typing(&mut self, id: String) -> Result<(), JsValue> {
        self.0.typing(&conversation(&id)?).await.map_err(code)
    }

    /// Les messages suivants disparaîtront après ce temps, en secondes.
    #[wasm_bindgen(js_name = setTimer)]
    pub async fn set_timer(&mut self, id: String, lasts: Option<u32>) -> Result<(), JsValue> {
        self.0.set_timer(&conversation(&id)?, lasts).await.map(drop).map_err(code)
    }

    /// `{ presence, keep }` en JSON.
    pub async fn settings(&mut self) -> Result<String, JsValue> {
        Ok(json!(self.0.settings().await.map_err(code)?).to_string())
    }

    /// `{ presence?, keep? }` en JSON. `keep` à 0 : toujours.
    #[wasm_bindgen(js_name = changeSettings)]
    pub async fn change_settings(&mut self, change: String) -> Result<(), JsValue> {
        let change = serde_json::from_str(&change).map_err(|_| code(Error::InvalidMessage))?;
        self.0.change_settings(change).await.map_err(code)
    }

    /// Des `RTCIceServer` en JSON.
    pub async fn relay(&mut self) -> Result<String, JsValue> {
        let relay = self.0.relay().await.map_err(code)?;
        let servers = if relay.urls.is_empty() { vec![] } else { vec![relay] };
        Ok(json!(servers).to_string())
    }

    /// `ended` est `{ video, outcome, seconds }` en JSON.
    #[wasm_bindgen(js_name = logCall)]
    pub async fn log_call(
        &mut self,
        id: String,
        call: String,
        ended: String,
    ) -> Result<(), JsValue> {
        let Ended { video, outcome, seconds } =
            serde_json::from_str(&ended).map_err(|_| code(Error::InvalidMessage))?;
        let outcome = match outcome {
            How::Missed => Outcome::Missed,
            How::Declined => Outcome::Declined,
            How::Answered => Outcome::Answered { seconds },
        };
        self.0.log_call(&conversation(&id)?, message(&call)?, video, outcome).await.map_err(code)
    }

    /// La clé avec laquelle s'abonner aux notifications.
    #[wasm_bindgen(js_name = pushKey)]
    pub async fn push_key(&mut self) -> Result<Option<String>, JsValue> {
        self.0.push_key().await.map_err(code)
    }

    pub async fn subscribe(&mut self, endpoint: String, auth: String) -> Result<(), JsValue> {
        self.0.subscribe(endpoint, auth, false).await.map_err(code)
    }

    pub async fn unsubscribe(&mut self) -> Result<(), JsValue> {
        self.0.unsubscribe().await.map_err(code)
    }

    /// `{ used, limit }` en JSON, en octets.
    #[wasm_bindgen(js_name = storageUse)]
    pub async fn storage_use(&mut self) -> Result<String, JsValue> {
        Ok(json!(self.0.storage_use().await.map_err(code)?).to_string())
    }
}

/// Une attente. Le reste de l'app peut servir pendant ce temps.
#[wasm_bindgen]
pub struct News(Waiter<Fetch>);

#[wasm_bindgen]
impl News {
    /// Rend la main quand il faut rappeler `sync`, puis `signals` si c'est `true`.
    pub async fn wait(self) -> Result<bool, JsValue> {
        self.0.wait().await.map_err(code)
    }
}

/// Un transfert. Le reste de l'app peut servir pendant ce temps.
#[wasm_bindgen]
pub struct Files(Transfers<Fetch>);

#[wasm_bindgen]
impl Files {
    /// Réserve la place de `size` octets.
    pub async fn send(self, id: String, size: f64) -> Result<Sending, JsValue> {
        let upload = self.0.start(&conversation(&id)?, size as u64).await.map_err(code)?;
        Ok(Sending { transfers: self.0, upload })
    }

    /// `file` est en JSON, comme dans un message.
    pub fn receive(self, file: String) -> Result<Receiving, JsValue> {
        let file = serde_json::from_str(&file).map_err(|_| code(Error::InvalidFile))?;
        Ok(Receiving { transfers: self.0, file, place: 0 })
    }
}

#[wasm_bindgen]
pub struct Sending {
    transfers: Transfers<Fetch>,
    upload: Upload,
}

#[wasm_bindgen]
impl Sending {
    /// 1 Mio, sauf le dernier morceau. Après une coupure, c'est `resend` qu'il faut
    /// appeler.
    pub async fn push(&mut self, bytes: Vec<u8>) -> Result<(), JsValue> {
        self.transfers.push(&mut self.upload, &bytes).await.map_err(code)
    }

    pub async fn resend(&mut self) -> Result<(), JsValue> {
        self.transfers.resend(&mut self.upload).await.map_err(code)
    }

    /// `details` est le genre du fichier, en JSON. Rend le fichier en JSON, à joindre
    /// à un message.
    pub fn finish(self, name: String, details: String) -> Result<String, JsValue> {
        let kind: AttachmentKind =
            serde_json::from_str(&details).map_err(|_| code(Error::InvalidFile))?;
        let file = self.upload.finish(&name, kind).map_err(code)?;
        Ok(json!(file).to_string())
    }
}

#[wasm_bindgen]
pub struct Receiving {
    transfers: Transfers<Fetch>,
    file: Attachment,
    place: u32,
}

#[wasm_bindgen]
impl Receiving {
    /// Le morceau suivant, ou `undefined` à la fin. À rappeler après une coupure.
    pub async fn next(&mut self) -> Result<Option<Uint8Array>, JsValue> {
        if self.place == self.file.chunks() {
            return Ok(None);
        }
        let bytes = self.transfers.pull(&self.file, self.place).await.map_err(code)?;
        self.place += 1;
        Ok(Some(Uint8Array::from(bytes.as_slice())))
    }
}

/// Le QR code d'un lien, en JSON : `true` pour un carré noir.
#[wasm_bindgen]
pub fn qr(link: &str) -> String {
    json!(messagerie_core::qr(link)).to_string()
}

/// Ce que la personne a écrit.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Written {
    text: String,
    file: Option<Attachment>,
    reply_to: Option<MessageId>,
    at: Option<i64>,
}

/// Un appel terminé.
#[derive(Deserialize)]
struct Ended {
    video: bool,
    outcome: How,
    seconds: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum How {
    Missed,
    Declined,
    Answered,
}

fn written(draft: &str) -> Result<Draft, JsValue> {
    let Written { text, file, reply_to, at } =
        serde_json::from_str(draft).map_err(|_| code(Error::InvalidMessage))?;
    Ok(Draft { text, file, reply_to, at })
}

fn message(id: &str) -> Result<MessageId, JsValue> {
    id.parse().map_err(|_| code(Error::InvalidMessage))
}

/// Une discussion inconnue n'est celle d'aucun ami.
fn conversation(id: &str) -> Result<ConversationId, JsValue> {
    id.parse().map_err(|_| code(Error::NotFriends))
}

fn code(error: Error) -> JsValue {
    error.code().into()
}
