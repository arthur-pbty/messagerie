//! Ce que chaque app fournit pour garder des données sur l'appareil.

use async_trait::async_trait;
use zeroize::Zeroizing;

use crate::transport::Shared;

/// Une donnée à enregistrer, ou à effacer si `value` vaut `None`.
pub struct Record {
    pub key: String,
    pub value: Option<Zeroizing<Vec<u8>>>,
}

/// Le disque est plein ou en panne.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageError;

/// Ces données contiennent des clés : l'app doit les enregistrer chiffrées.
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
pub trait Storage: Shared {
    /// `None` si rien n'est enregistré, ou si c'est abîmé. Une panne n'est pas
    /// un oubli : elle donne une erreur.
    async fn read(&self, key: &str) -> Result<Option<Zeroizing<Vec<u8>>>, StorageError>;

    /// Fait tout, ou rien. Rend la main une fois les données vraiment écrites.
    async fn write(&self, records: Vec<Record>) -> Result<(), StorageError>;

    /// Comme `write`, en effaçant d'abord tout le reste.
    async fn replace(&self, records: Vec<Record>) -> Result<(), StorageError>;
}
