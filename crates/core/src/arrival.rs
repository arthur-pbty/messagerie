//! Un nouvel appareil qu'un téléphone déjà connecté fait entrer dans son compte.
//!
//! Le nouvel appareil montre un QR code. Le téléphone y lit une clé que le serveur ne
//! connaît pas, et scelle pour elle ce qu'il faut pour entrer. Le secret qui permet de
//! retirer ce colis n'est pas dans le code : le photographier ne donne rien.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hpke_rs::{
    Hpke, HpkeKeyPair, HpkePublicKey, Mode,
    hpke_types::{AeadAlgorithm, KdfAlgorithm, KemAlgorithm},
};
use hpke_rs_rust_crypto::HpkeRustCrypto;
use messagerie_proto::{
    Bytes, DeviceCertificate, DeviceId, Fixed,
    api::{CollectArrival, OpenArrival, Welcomed, arrival_slot},
};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::{
    DeviceKeys, DeviceState, Error, Transport, Vault, key::Key, name, sealed::encode,
    transport::visitor,
};

/// Pas un lien : seul le lecteur de l'app doit comprendre ce code. Quelqu'un qui
/// l'enverrait par message ne ferait entrer personne d'un simple appui.
const PREFIX: &str = "messagerie-appareil-1 ";
const PARCEL: &[u8] = b"messagerie/v1/arrival/parcel";
/// Longueur de la clé éphémère, placée au début du colis.
const EPHEMERAL_LENGTH: usize = 32;
/// Assez pour le nom le plus long et une dizaine de clés : la taille ne dit rien.
const LENGTH: usize = 1024;
const LONGEST_NAME: usize = 40;

/// Cet appareil, qui attend d'être accueilli.
pub struct Arrival {
    device: DeviceKeys,
    keys: HpkeKeyPair,
    secret: Key,
    name: String,
}

impl Arrival {
    pub(crate) fn new(device_name: &str) -> Self {
        let keys = hpke().derive_key_pair(Key::random().as_bytes());
        Self {
            device: DeviceKeys::generate(),
            keys: keys.expect("32 octets donnent toujours une clé"),
            secret: Key::random(),
            name: device_name.chars().take(LONGEST_NAME).collect(),
        }
    }

    /// Ce que le QR code contient.
    pub fn text(&self) -> String {
        let Arriving { slot, device_id, device_key, reader, name } = self.shown();
        let bytes =
            [&slot.0[..], device_id.as_bytes(), &device_key, &reader, name.as_bytes()].concat();
        format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes))
    }

    pub(crate) async fn open(&self, transport: &dyn Transport) -> Result<(), Error> {
        let request = OpenArrival { slot: self.slot() };
        Ok(visitor(transport).post("/v1/arrivals", &request).await?)
    }

    pub(crate) fn is_from(&self, device: &DeviceKeys) -> bool {
        self.device.id == device.id
    }

    /// `None` tant que personne ne nous a accueilli.
    pub(crate) async fn collect(
        &self,
        transport: &dyn Transport,
    ) -> Result<Option<DeviceState>, Error> {
        let request = CollectArrival { secret: Fixed(*self.secret.as_bytes()) };
        let welcomed = visitor(transport).post("/v1/arrivals/collect", &request).await?;
        let Some(Welcomed { token, parcel }) = welcomed else { return Ok(None) };
        self.enter(token, &parcel).map(Some).ok_or(Error::Server)
    }

    /// `None` si le colis n'est pas pour cet appareil, ou n'atteste pas qu'il est du compte.
    fn enter(&self, token: String, Bytes(parcel): &Bytes) -> Option<DeviceState> {
        let (ephemeral, sealed) = parcel.split_at_checked(EPHEMERAL_LENGTH)?;
        let (to, label) = (self.keys.private_key(), self.shown().label());
        let opened = hpke().open(ephemeral, to, PARCEL, &label, sealed, None, None, None);
        let opened = opened.map(Zeroizing::new).ok()?;
        let parcel: Parcel = ciborium::from_reader(opened.as_slice()).ok()?;
        let certificate = &parcel.certificate;
        let is_ours = certificate.device_id == self.device.id
            && certificate.device_key.0 == self.device.public_key()
            && certificate.verify(&parcel.identity_key);
        (is_ours && !parcel.account_keys.is_empty()).then(|| DeviceState {
            account_id: certificate.account_id,
            name: parcel.name.clone(),
            identity_key: parcel.identity_key,
            unconfirmed_code: None,
            recovery_in_doubt: false,
            device: self.device.clone(),
            certificate: certificate.clone(),
            account_keys: parcel.account_keys.clone(),
            token,
        })
    }

    fn slot(&self) -> Fixed<16> {
        arrival_slot(&Fixed(*self.secret.as_bytes()))
    }

    fn shown(&self) -> Arriving {
        let reader = self.keys.public_key().as_slice();
        Arriving {
            slot: self.slot(),
            device_id: self.device.id,
            device_key: self.device.public_key(),
            reader: reader.try_into().expect("une clé X25519 fait 32 octets"),
            name: self.name.clone(),
        }
    }
}

/// Un nouvel appareil, tel qu'un téléphone le lit dans son QR code.
#[derive(Clone)]
pub struct Arriving {
    pub(crate) slot: Fixed<16>,
    pub(crate) device_id: DeviceId,
    pub(crate) device_key: [u8; 32],
    /// La clé pour laquelle sceller le colis.
    reader: [u8; 32],
    name: String,
}

impl Arriving {
    /// `None` si ce n'est pas le code d'un nouvel appareil.
    pub fn read(code: &str) -> Option<Self> {
        let bytes = URL_SAFE_NO_PAD.decode(code.strip_prefix(PREFIX)?).ok()?;
        let (slot, rest) = bytes.split_first_chunk()?;
        let (device_id, rest) = rest.split_first_chunk()?;
        let (device_key, rest) = rest.split_first_chunk()?;
        let (reader, name) = rest.split_first_chunk()?;
        let read = Self {
            slot: Fixed(*slot),
            device_id: DeviceId::from_bytes(*device_id),
            device_key: *device_key,
            reader: *reader,
            name: name::check(std::str::from_utf8(name).ok()?).ok()?.to_owned(),
        };
        // Un code trafiqué peut porter une clé avec laquelle rien ne se scelle.
        read.seal_bytes(b"").is_some().then_some(read)
    }

    /// Le nom que l'appareil se donne. Rien ne prouve qu'il dit vrai.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn seal(
        &self,
        vault: &Vault,
        name: String,
        certificate: DeviceCertificate,
    ) -> Result<Vec<u8>, Error> {
        let parcel = Parcel {
            name,
            identity_key: vault.identity_key(),
            account_keys: vault.account_keys().to_vec(),
            certificate,
        };
        let mut content = encode(&parcel);
        let length = LENGTH.max(content.len());
        content.resize(length, 0);
        self.seal_bytes(&content).ok_or(Error::Server)
    }

    fn seal_bytes(&self, content: &[u8]) -> Option<Vec<u8>> {
        let to = HpkePublicKey::from(&self.reader[..]);
        let sealed = hpke().seal(&to, PARCEL, &self.label(), content, None, None, None);
        let (ephemeral, sealed) = sealed.ok()?;
        Some([ephemeral, sealed].concat())
    }

    /// Lie le colis à cet appareil : il ne s'ouvre pas pour un autre.
    fn label(&self) -> Vec<u8> {
        [&self.slot.0[..], self.device_id.as_bytes(), &self.device_key].concat()
    }
}

/// Ce qu'il faut pour entrer. La clé d'identité elle-même reste dans le coffre.
#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
struct Parcel {
    name: String,
    identity_key: [u8; 32],
    account_keys: Vec<Key>,
    #[zeroize(skip)]
    certificate: DeviceCertificate,
}

fn hpke() -> Hpke<HpkeRustCrypto> {
    Hpke::new(
        Mode::Base,
        KemAlgorithm::DhKem25519,
        KdfAlgorithm::HkdfSha256,
        AeadAlgorithm::ChaCha20Poly1305,
    )
}

#[cfg(test)]
mod tests {
    use messagerie_proto::AccountId;

    use super::*;

    fn account() -> AccountId {
        "K7Q4-9MTX".parse().unwrap()
    }

    fn parcel_for(arrival: &Arrival, vault: &Vault, device: &DeviceKeys) -> Bytes {
        let arriving = Arriving::read(&arrival.text()).unwrap();
        let certificate = vault.certify(&account(), device);
        Bytes(arriving.seal(vault, "Léa".to_owned(), certificate).unwrap())
    }

    #[test]
    fn a_parcel_opens_only_for_its_device() {
        let (vault, arrival) = (Vault::generate(), Arrival::new("Firefox sur Linux"));
        let parcel = parcel_for(&arrival, &vault, &arrival.device);
        let state = arrival.enter("jeton".to_owned(), &parcel).unwrap();
        assert_eq!((state.account_id, state.name.as_str()), (account(), "Léa"));
        assert_eq!((state.identity_key, state.token.as_str()), (vault.identity_key(), "jeton"));
        assert!(Arrival::new("Autre").enter(String::new(), &parcel).is_none());
        assert!(arrival.enter(String::new(), &Bytes(Vec::new())).is_none());
    }

    #[test]
    fn a_certificate_for_another_device_is_refused() {
        let (vault, arrival) = (Vault::generate(), Arrival::new("Firefox sur Linux"));
        let parcel = parcel_for(&arrival, &vault, &DeviceKeys::generate());
        assert!(arrival.enter(String::new(), &parcel).is_none());
    }

    #[test]
    fn a_certificate_signed_by_another_account_is_refused() {
        let (vault, arrival) = (Vault::generate(), Arrival::new("Firefox sur Linux"));
        let arriving = Arriving::read(&arrival.text()).unwrap();
        let forged = Vault::generate().certify(&account(), &arrival.device);
        let parcel = arriving.seal(&vault, "Léa".to_owned(), forged).unwrap();
        assert!(arrival.enter(String::new(), &Bytes(parcel)).is_none());
    }

    #[test]
    fn a_parcel_does_not_tell_how_long_the_name_is() {
        let (vault, arrival) = (Vault::generate(), Arrival::new("Firefox sur Linux"));
        let arriving = Arriving::read(&arrival.text()).unwrap();
        let sizes = ["Zo", &"🌻".repeat(40)].map(|name| {
            let certificate = vault.certify(&account(), &arrival.device);
            arriving.seal(&vault, name.to_owned(), certificate).unwrap().len()
        });
        assert_eq!(sizes[0], sizes[1]);
    }

    #[test]
    fn a_misleading_name_is_not_read() {
        for name in ["", "Télé\u{202e}phone", "a\nb"] {
            assert!(Arriving::read(&Arrival::new(name).text()).is_none(), "{name:?}");
        }
        let long = Arrival::new(&"é".repeat(60));
        assert_eq!(Arriving::read(&long.text()).unwrap().name(), "é".repeat(40));
    }

    #[test]
    fn a_useless_key_is_not_read() {
        let mut arriving = Arrival::new("Firefox sur Linux").shown();
        arriving.reader = [0; 32];
        assert!(arriving.seal_bytes(b"").is_none());
    }
}
