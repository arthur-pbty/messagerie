//! Réveiller une app fermée, par le service de notification de son navigateur.

use serde::{Deserialize, Serialize};

/// Ce que le navigateur demande pour s'abonner.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushKey {
    /// Une clé publique P-256, en base64url. Absente si ce serveur ne prévient pas.
    pub key: Option<String>,
}

/// Un appareil à réveiller.
#[derive(Serialize, Deserialize)]
pub struct Subscription {
    /// Une adresse chez Google, Mozilla, Apple ou Microsoft.
    pub endpoint: String,
    /// Le secret `auth` de l'abonnement, en base64url. Le navigateur ne le donne pas au
    /// service de notification, qui ne peut donc pas demander pourquoi il réveille.
    pub auth: String,
    /// L'appareil sait se réveiller sans rien montrer : on lui dit aussi qu'un message a
    /// été lu ailleurs, modifié ou effacé. Un navigateur ne sait pas.
    #[serde(default)]
    pub silent: bool,
}

/// Pourquoi l'appareil a été réveillé. Le service de notification ne le sait pas.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Woken {
    /// Un ami appelle. Sinon, c'est un message.
    pub call: bool,
}
