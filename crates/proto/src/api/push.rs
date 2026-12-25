//! Réveiller une app fermée, par le service de notification de son navigateur.

use serde::{Deserialize, Serialize};

/// Ce que le navigateur demande pour s'abonner.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushKey {
    /// Une clé publique P-256, en base64url. Absente si ce serveur ne prévient pas.
    pub key: Option<String>,
}

/// L'adresse où réveiller cet appareil, chez Google, Mozilla, Apple ou Microsoft. Qui la
/// connaît peut le réveiller, et rien d'autre.
#[derive(Serialize, Deserialize)]
pub struct Subscription {
    pub endpoint: String,
}

/// Pourquoi l'appareil a été réveillé. Le service de notification ne le sait pas.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Woken {
    /// Un ami appelle. Sinon, c'est un message.
    pub call: bool,
}
