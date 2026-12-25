//! Parcours d'un compte.

use messagerie_proto::{
    AccountId, Bytes, DeviceCertificate, Fixed,
    api::{
        AcceptArrival, AddDevice, DeleteAccount, DeviceAdded, LoginFinish, LoginFinished,
        LoginStart, LoginStarted, NewDevice, RecoverFinish, RecoverStart, RecoverStarted,
        RegisterFinish, RegisterStart, RegisterStarted, RenewRecovery,
    },
};

use crate::{
    Arriving, DeviceKeys, DeviceState, Error, RecoveryCode, Transport, Vault,
    device::device_name,
    name,
    password::{self, ExportKey, LoggingIn, Registering},
    sealed::{open_text, seal_text},
    transport::{Failed, session, visitor},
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
    let started: RegisterStarted = visitor(transport).post("/v1/register/start", &request).await?;
    let account_id = started.account_id;
    let (upload, export_key) = registering.finish(&account_id, &started.opaque.0)?;

    let (vault, code) = (Vault::generate(), RecoveryCode::generate());
    let (device, new_device) = new_device(&vault, &account_id, device_name);
    let certificate = new_device.certificate.clone();
    let request = RegisterFinish {
        account_id,
        opaque: Bytes(upload),
        identity_key: Fixed(vault.identity_key()),
        vault: vault.seal(&account_id, &export_key, &code),
        recovery_proof: Fixed(code.proof()),
        profile: Bytes(seal_text(vault.account_key(), PROFILE, &account_id, name)),
        device: new_device,
    };
    let added: DeviceAdded = visitor(transport).post("/v1/register/finish", &request).await?;
    let mut state = connected(name.to_owned(), &vault, device, certificate, added);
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
    let account_id = parse_id(account_id)?;
    let Unlocked { ticket, vault, name, .. } = unlock(transport, account_id, password).await?;
    let (device, new_device) = new_device(&vault, &account_id, device_name);
    let certificate = new_device.certificate.clone();
    let request = AddDevice { ticket, device: new_device };
    let added = visitor(transport).post("/v1/devices", &request).await?;
    Ok(connected(name, &vault, device, certificate, added))
}

/// Fait entrer un autre appareil dans ce compte.
pub(crate) async fn welcome(
    transport: &dyn Transport,
    account_id: AccountId,
    arriving: &Arriving,
    password: &str,
) -> Result<(), Error> {
    let Unlocked { ticket, vault, name, .. } = unlock(transport, account_id, password).await?;
    let certificate = vault.certify_key(&account_id, arriving.device_id, arriving.device_key);
    let context = device_name(&arriving.device_id);
    let sealed_name = seal_text(vault.account_key(), &context, &account_id, arriving.name());
    let request = AcceptArrival {
        slot: arriving.slot,
        ticket,
        device: NewDevice { certificate: certificate.clone(), name: Bytes(sealed_name) },
        parcel: Bytes(arriving.seal(&vault, name, certificate)?),
    };
    Ok(visitor(transport).post("/v1/arrivals/accept", &request).await?)
}

/// Efface le compte, pour toujours.
pub(crate) async fn delete(
    transport: &dyn Transport,
    state: &DeviceState,
    password: &str,
) -> Result<(), Error> {
    let Unlocked { ticket, .. } = unlock(transport, state.account_id, password).await?;
    let request = DeleteAccount { ticket };
    Ok(session(transport, state).post("/v1/account/delete", &request).await?)
}

/// Un nouveau code de secours, que le serveur ne connaît pas encore.
pub(crate) struct Renewal {
    pub code: RecoveryCode,
    request: RenewRecovery,
}

impl Renewal {
    pub async fn prepare(
        transport: &dyn Transport,
        state: &DeviceState,
        password: &str,
    ) -> Result<Self, Error> {
        let account_id = state.account_id;
        let unlocked = unlock(transport, account_id, password).await?;
        let code = RecoveryCode::generate();
        let request = RenewRecovery {
            ticket: unlocked.ticket,
            vault: unlocked.vault.seal(&account_id, &unlocked.export_key, &code),
            recovery_proof: Fixed(code.proof()),
        };
        Ok(Self { code, request })
    }

    pub async fn send(&self, transport: &dyn Transport, state: &DeviceState) -> Result<(), Failed> {
        session(transport, state).post("/v1/account/recovery", &self.request).await
    }
}

/// Le mot de passe est bon : le coffre est ouvert, et `ticket` le prouve au
/// serveur, une seule fois.
struct Unlocked {
    ticket: Fixed<32>,
    vault: Vault,
    name: String,
    export_key: ExportKey,
}

async fn unlock(
    transport: &dyn Transport,
    account_id: AccountId,
    password: &str,
) -> Result<Unlocked, Error> {
    let (logging_in, request) = LoggingIn::start(password)?;
    let request = LoginStart { account_id, opaque: Bytes(request) };
    let started: LoginStarted = visitor(transport).post("/v1/login/start", &request).await?;
    let (proof, export_key) = logging_in.finish(&account_id, &started.opaque.0)?;

    let request = LoginFinish { login_id: started.login_id, opaque: Bytes(proof) };
    let finished: LoginFinished = visitor(transport).post("/v1/login/finish", &request).await?;
    let LoginFinished { ticket, vault, key_by_password, profile } = finished;
    let vault = Vault::open_with_password(&account_id, &vault.0, &key_by_password.0, &export_key)?;
    let name = open_text(vault.account_key(), PROFILE, &account_id, &profile.0)?;
    Ok(Unlocked { ticket, vault, name, export_key })
}

/// Choisit un nouveau mot de passe grâce au code de secours, et connecte cet
/// appareil. Le code reste valable, et tous les autres appareils sont déconnectés.
pub async fn recover(
    transport: &dyn Transport,
    account_id: &str,
    code: &str,
    new_password: &str,
    device_name: &str,
) -> Result<DeviceState, Error> {
    let account_id = parse_id(account_id)?;
    let code = RecoveryCode::parse(code)?;
    password::check(new_password, "")?;

    let (registering, request) = Registering::start(new_password)?;
    let request =
        RecoverStart { account_id, recovery_proof: Fixed(code.proof()), opaque: Bytes(request) };
    let started: RecoverStarted = visitor(transport).post("/v1/recover/start", &request).await?;
    let RecoverStarted { ticket, opaque, vault, key_by_recovery, profile } = started;
    let vault = Vault::open_with_recovery(&account_id, &vault.0, &key_by_recovery.0, &code)?;
    let name = open_text(vault.account_key(), PROFILE, &account_id, &profile.0)?;
    password::check(new_password, &name)?;

    let (upload, export_key) = registering.finish(&account_id, &opaque.0)?;
    let (device, new_device) = new_device(&vault, &account_id, device_name);
    let certificate = new_device.certificate.clone();
    let request = RecoverFinish {
        ticket,
        opaque: Bytes(upload),
        vault: vault.seal(&account_id, &export_key, &code),
        device: new_device,
    };
    let added = visitor(transport).post("/v1/recover/finish", &request).await?;
    Ok(connected(name, &vault, device, certificate, added))
}

fn parse_id(text: &str) -> Result<AccountId, Error> {
    text.parse().map_err(|_| Error::InvalidAccountId)
}

/// La clé d'identité n'est pas gardée : seule sa partie publique l'est.
fn connected(
    name: String,
    vault: &Vault,
    device: DeviceKeys,
    certificate: DeviceCertificate,
    DeviceAdded { token }: DeviceAdded,
) -> DeviceState {
    DeviceState {
        account_id: certificate.account_id,
        name,
        identity_key: vault.identity_key(),
        unconfirmed_code: None,
        recovery_in_doubt: false,
        device,
        certificate,
        account_keys: vault.account_keys().to_vec(),
        token,
    }
}

fn new_device(vault: &Vault, account: &AccountId, name: &str) -> (DeviceKeys, NewDevice) {
    let device = DeviceKeys::generate();
    let name = seal_text(vault.account_key(), &device_name(&device.id), account, name);
    let new_device = NewDevice { certificate: vault.certify(account, &device), name: Bytes(name) };
    (device, new_device)
}
