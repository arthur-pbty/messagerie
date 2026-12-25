//! Entrer dans un compte en montrant un QR code à un appareil déjà connecté.

use std::sync::Arc;

use messagerie_core::{Arriving, Error};
use rqrr::PreparedImage;
use zeroize::Zeroizing;

use crate::{Account, Engine, Failure, engine::finish};

/// Cet appareil, qui attend d'être accueilli pendant cinq minutes.
#[derive(uniffi::Object)]
pub struct Arrival(messagerie_core::Arrival);

#[uniffi::export]
impl Arrival {
    /// Le QR code à montrer, comme `qr`.
    pub fn code(&self) -> Vec<Vec<bool>> {
        messagerie_core::qr(&self.0.text())
    }

    /// En secondes, à partir de `arrive`.
    pub fn expires_in(&self) -> i64 {
        messagerie_core::ARRIVAL_SECONDS
    }
}

#[uniffi::export]
impl Engine {
    pub async fn arrive(&self) -> Result<Arc<Arrival>, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let arrival = repeat!(&inside, core => core.arrive(&inside.device_name))?;
            Ok(Arc::new(Arrival(arrival)))
        })
        .await
    }

    /// `None` tant que personne ne nous a accueilli.
    pub async fn collect(&self, arrival: Arc<Arrival>) -> Result<Option<Account>, Failure> {
        let inside = self.0.clone();
        finish(async move {
            if repeat!(&inside, core => core.collect(&arrival.0))? {
                inside.connected().await.map(Some)
            } else {
                Ok(None)
            }
        })
        .await
    }

    /// Fait entrer dans ce compte l'appareil dont `scan` a lu le code.
    pub async fn welcome(&self, code: String, password: String) -> Result<(), Failure> {
        let (inside, password) = (self.0.clone(), Zeroizing::new(password));
        finish(async move {
            let arriving = Arriving::read(&code).ok_or(Error::Expired)?;
            once!(&inside, core => core.welcome(&arriving, &password))
        })
        .await
    }
}

/// Le nom que se donne le nouvel appareil dont voici le code. `None` si c'est le code
/// d'autre chose.
#[uniffi::export]
pub fn new_device_name(code: String) -> Option<String> {
    Arriving::read(&code).map(|arriving| arriving.name().to_owned())
}

/// Le texte d'un QR code vu par la caméra. `luma` donne la clarté de chaque point, ligne
/// par ligne, et chaque ligne occupe `stride` octets.
#[uniffi::export]
pub fn scan(luma: Vec<u8>, width: u32, height: u32, stride: u32) -> Option<String> {
    let [width, height, stride] = [width, height, stride].map(|size| size as usize);
    let whole = stride.checked_mul(height).is_some_and(|size| size <= luma.len());
    if width == 0 || height == 0 || width > stride || !whole {
        return None;
    }
    let mut picture =
        PreparedImage::prepare_from_greyscale(width, height, |x, y| luma[y * stride + x]);
    let codes = picture.detect_grids();
    codes.iter().find_map(|code| code.decode().ok()).map(|(_, text)| text)
}
