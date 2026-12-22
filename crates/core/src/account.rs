//! Parcours d'un compte.

use messagerie_proto::{
    AccountId, Bytes, Fixed,
    api::{
        AddDevice, DeviceAdded, LoginFinish, LoginFinished, LoginStart, LoginStarted, NewDevice,
        RegisterFinish, RegisterStart, RegisterStarted,
    },
};

use crate::{
    DeviceKeys, DeviceState, Error, RecoveryCode, Transport, Vault, name,
    password::{self, LoggingIn, Registering},
    sealed::{open_text, seal_text},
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
    let added: DeviceAdded = post(transport, "/v1/register/finish", &request).await?;
    let mut state = connected(account_id, name.to_owned(), &vault, device, added);
    state.unconfirmed_code = Some(code);
    Ok(state)
}

/// Connecte cet appareil à un compte existant.
pub async fn login(
    transport: &dyn Transport,
    account_id: &str,
    password: &str,
    device_name: &str,
) -> Result<DeviceState, Error> {
    let account_id: AccountId = account_id.parse().map_err(|_| Error::InvalidAccountId)?;
    let (logging_in, request) = LoggingIn::start(password)?;
    let request = LoginStart { account_id, opaque: Bytes(request) };
    let started: LoginStarted = post(transport, "/v1/login/start", &request).await?;
    let (proof, export_key) = logging_in.finish(&account_id, &started.opaque.0)?;

    let request = LoginFinish { login_id: started.login_id, opaque: Bytes(proof) };
    let finished: LoginFinished = post(transport, "/v1/login/finish", &request).await?;
    let LoginFinished { ticket, vault, key_by_password, profile } = finished;
    let vault = Vault::open_with_password(&account_id, &vault.0, &key_by_password.0, &export_key)?;
    let name = open_text(vault.account_key(), PROFILE, &account_id, &profile.0)?;

    let (device, new_device) = new_device(&vault, &account_id, device_name);
    let request = AddDevice { ticket, device: new_device };
    let added = post(transport, "/v1/devices", &request).await?;
    Ok(connected(account_id, name, &vault, device, added))
}

/// La clé d'identité n'est pas gardée : seule sa partie publique l'est.
fn connected(
    account_id: AccountId,
    name: String,
    vault: &Vault,
    device: DeviceKeys,
    DeviceAdded { token }: DeviceAdded,
) -> DeviceState {
    DeviceState {
        account_id,
        name,
        identity_key: vault.identity_key(),
        unconfirmed_code: None,
        device,
        account_keys: vault.account_keys().to_vec(),
        token,
    }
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
