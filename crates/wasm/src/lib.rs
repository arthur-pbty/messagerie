//! Façade du noyau pour le navigateur.
//!
//! Les erreurs sont lancées sous forme de texte : le code de `Error::code`.
#![cfg(target_arch = "wasm32")]

mod fetch;

use messagerie_core::{Client, Error};
use serde_json::json;
use wasm_bindgen::prelude::*;
use zeroize::Zeroizing;

use crate::fetch::Fetch;

#[wasm_bindgen(start)]
fn start() {
    std::panic::set_hook(Box::new(|panic| {
        web_sys::console::error_1(&panic.to_string().into());
    }));
}

/// Une seule méthode à la fois : attendre la fin de chacune avant la suivante.
#[wasm_bindgen]
pub struct Core(Client<Fetch>);

#[wasm_bindgen]
impl Core {
    #[wasm_bindgen(constructor)]
    pub fn new(saved: Option<Vec<u8>>) -> Self {
        let saved = saved.map(Zeroizing::new);
        Self(Client::open(Fetch, saved.as_ref().map(|saved| saved.as_slice())))
    }

    /// Change dès qu'il faut de nouveau enregistrer `saved()`.
    #[wasm_bindgen(getter)]
    pub fn revision(&self) -> u32 {
        self.0.revision()
    }

    pub fn saved(&self) -> Option<Vec<u8>> {
        self.0.saved().map(|saved| saved.to_vec())
    }

    /// Le compte en JSON, ou `null`.
    pub fn account(&self) -> String {
        let account = self.0.account().map(|state| {
            json!({
                "id": state.account_id,
                "name": state.name,
                "unconfirmedCode": state.unconfirmed_code,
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
    pub fn confirm_code(&mut self) {
        self.0.confirm_code();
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

    /// À appeler une fois l'état enregistré après `recover`.
    #[wasm_bindgen(js_name = closeReplaced)]
    pub async fn close_replaced(&mut self) {
        self.0.close_replaced().await;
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
}

fn code(error: Error) -> JsValue {
    error.code().into()
}
