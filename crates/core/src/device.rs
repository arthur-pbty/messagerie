//! Appareils d'un compte.

use std::{cmp::Reverse, fmt};

use ed25519_dalek::{Signer, SigningKey};
use messagerie_proto::{DeviceId, api::ConnectedDevice};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::{
    DeviceState, Error, Method, Request, Transport,
    key::Key,
    sealed::open_text,
    transport::{accept, read},
};

/// Déconnecté depuis un autre appareil : c'est bien ce qui était demandé.
const ALREADY_GONE: u16 = 404;

/// Appareil connecté au compte.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: DeviceId,
    /// `None` si le nom est illisible.
    pub name: Option<String>,
    /// Secondes depuis 1970, à une minute près.
    pub last_seen_at: i64,
    /// C'est l'appareil qui pose la question.
    pub current: bool,
    /// `false` si rien ne prouve que le compte a lui-même ajouté cet appareil.
    pub verified: bool,
}

/// Les appareils connectés : celui-ci d'abord, puis du plus récent au plus ancien.
pub async fn devices(transport: &dyn Transport, state: &DeviceState) -> Result<Vec<Device>, Error> {
    let request = request(state, Method::Get, "/v1/devices".to_owned());
    let connected: Vec<ConnectedDevice> = read(&accept(transport.send(request).await?)?)?;
    let mut devices: Vec<_> = connected.iter().map(|device| check(state, device)).collect();
    devices.sort_by_key(|device| (!device.current, Reverse(device.last_seen_at)));
    Ok(devices)
}

pub async fn disconnect(
    transport: &dyn Transport,
    state: &DeviceState,
    id: &DeviceId,
) -> Result<(), Error> {
    let request = request(state, Method::Delete, format!("/v1/devices/{id}"));
    let response = transport.send(request).await?;
    if response.status == ALREADY_GONE {
        return Ok(());
    }
    accept(response).map(drop)
}

fn request(state: &DeviceState, method: Method, path: String) -> Request {
    Request { method, path, token: Some(state.token.clone()), body: Vec::new() }
}

/// Ne croit pas le serveur sur parole : il pourrait ajouter un appareil à lui.
fn check(state: &DeviceState, device: &ConnectedDevice) -> Device {
    let ConnectedDevice { certificate, name, last_seen_at } = device;
    let id = certificate.device_id;
    let account = &state.account_id;
    let name = open_text(state.account_key(), &device_name(&id), account, &name.0).ok();
    let certified = certificate.account_id == *account && certificate.verify(&state.identity_key);
    Device {
        id,
        current: id == state.device.id,
        verified: certified && name.is_some(),
        name,
        last_seen_at: *last_seen_at,
    }
}

/// Le nom est lié à son appareil : le serveur ne peut pas échanger deux noms
/// pour faire déconnecter le mauvais.
pub(crate) fn device_name(id: &DeviceId) -> String {
    format!("messagerie/v1/account/device-name/{id}")
}

/// L'identité d'un appareil. La partie privée n'en sort jamais.
#[derive(Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct DeviceKeys {
    #[zeroize(skip)]
    pub id: DeviceId,
    seed: Key,
}

impl DeviceKeys {
    pub fn generate() -> Self {
        Self { id: DeviceId::random(), seed: Key::random() }
    }

    pub fn public_key(&self) -> [u8; 32] {
        self.signing_key().verifying_key().to_bytes()
    }

    pub(crate) fn sign_message(&self, message: &[u8]) -> [u8; 64] {
        self.signing_key().sign(message).to_bytes()
    }

    fn signing_key(&self) -> SigningKey {
        SigningKey::from_bytes(self.seed.as_bytes())
    }
}

impl fmt::Debug for DeviceKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeviceKeys(…)")
    }
}

#[cfg(test)]
mod tests {
    use messagerie_proto::{DeviceId, Fixed};

    use super::*;
    use crate::Vault;

    #[test]
    fn certificate_only_vouches_for_its_own_device() {
        let (vault, account, device) =
            (Vault::generate(), "K7Q4-9MTX".parse().unwrap(), DeviceKeys::generate());
        let identity = vault.identity_key();
        let certificate = vault.certify(&account, &device);
        assert_eq!(certificate.device_id, device.id);
        assert_eq!(certificate.device_key.0, device.public_key());
        assert!(certificate.verify(&identity));

        let mut other_account = certificate.clone();
        other_account.account_id = "2345-6789".parse().unwrap();
        let mut other_device = certificate.clone();
        other_device.device_id = DeviceId::random();
        let mut other_key = certificate.clone();
        other_key.device_key = Fixed(DeviceKeys::generate().public_key());
        for forged in [other_account, other_device, other_key] {
            assert!(!forged.verify(&identity), "{forged:?}");
        }
        assert!(!certificate.verify(&Vault::generate().identity_key()));
    }
}
