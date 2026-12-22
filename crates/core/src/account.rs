//! Parcours d'un compte.

use messagerie_proto::{
    AccountId, Bytes, Fixed,
    api::{DeviceAdded, NewDevice, RegisterFinish, RegisterStart, RegisterStarted},
};

use crate::{
    DeviceKeys, DeviceState, Error, RecoveryCode, Transport, Vault, name,
    password::{self, Registering},
    sealed::seal_text,
    transport::post,
};

const PROFILE: &str = "messagerie/v1/account/profile";

/// Crée un compte et y connecte cet appareil.
pub async fn register(
    transport: &dyn Transport,
    name: &str,
    password: &str,
    device_name: &str,
) -> Result<DeviceState, Error> {
    let name = name::check(name)?;
    password::check(password, name)?;

    let (registering, request) = Registering::start(password)?;
    let request = RegisterStart { opaque: Bytes(request) };
    let started: RegisterStarted = post(transport, "/v1/register/start", &request).await?;
    let account_id = started.account_id;
    let (upload, export_key) = registering.finish(&account_id, &started.opaque.0)?;

    let (vault, code) = (Vault::generate(), RecoveryCode::generate());
    let (device, new_device) = new_device(&vault, &account_id, device_name);
    let request = RegisterFinish {
        account_id,
        opaque: Bytes(upload),
        identity_key: Fixed(vault.identity_key()),
        vault: vault.seal(&account_id, &export_key, &code),
        recovery_proof: Fixed(code.proof()),
        profile: Bytes(seal_text(vault.account_key(), PROFILE, &account_id, name)),
        device: new_device,
    };
    let DeviceAdded { token } = post(transport, "/v1/register/finish", &request).await?;
    Ok(DeviceState {
        account_id,
        name: name.to_owned(),
        identity_key: vault.identity_key(),
        unconfirmed_code: Some(code),
        device,
        account_keys: vault.account_keys().to_vec(),
        token,
    })
}

fn new_device(vault: &Vault, account: &AccountId, name: &str) -> (DeviceKeys, NewDevice) {
    let device = DeviceKeys::generate();
    let name = seal_text(vault.account_key(), &device_name_context(&device), account, name);
    let new_device = NewDevice { certificate: vault.certify(account, &device), name: Bytes(name) };
    (device, new_device)
}

/// Le nom est lié à son appareil : le serveur ne peut pas échanger deux noms
/// pour faire déconnecter le mauvais.
fn device_name_context(device: &DeviceKeys) -> String {
    format!("messagerie/v1/account/device-name/{}", device.id)
}
