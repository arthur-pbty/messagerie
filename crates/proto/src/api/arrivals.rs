//! Un nouvel appareil qu'un téléphone déjà connecté accueille, grâce à un QR code.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::NewDevice;
use crate::{Bytes, Fixed};

/// Le temps qu'un nouvel appareil peut attendre qu'on l'accueille.
pub const ARRIVAL_SECONDS: i64 = 5 * 60;

const SLOT: &[u8] = b"messagerie/v1/arrival/slot";

/// Le nom de la case qui s'ouvre avec ce secret. Il est dans le QR code, le secret non.
pub fn arrival_slot(secret: &Fixed<32>) -> Fixed<16> {
    let digest = Sha256::new().chain_update(SLOT).chain_update(secret.0).finalize();
    Fixed(std::array::from_fn(|index| digest[index]))
}

/// Le nouvel appareil ouvre une case, pour qu'on y dépose de quoi entrer.
#[derive(Serialize, Deserialize)]
pub struct OpenArrival {
    pub slot: Fixed<16>,
}

/// Le téléphone ajoute l'appareil. `parcel` est scellé pour lui : le serveur ne peut
/// ni le lire ni en fabriquer un autre.
#[derive(Serialize, Deserialize)]
pub struct AcceptArrival {
    pub slot: Fixed<16>,
    pub ticket: Fixed<32>,
    pub device: NewDevice,
    pub parcel: Bytes,
}

/// Le nouvel appareil demande si quelqu'un l'a accueilli.
#[derive(Serialize, Deserialize)]
pub struct CollectArrival {
    pub secret: Fixed<32>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Welcomed {
    pub token: String,
    pub parcel: Bytes,
}
