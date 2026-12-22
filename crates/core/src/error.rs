//! Ce qui peut mal se passer, dit de façon utile à une interface.

use crate::WeakPassword;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    WeakPassword(#[from] WeakPassword),
    #[error("code de secours mal formé")]
    InvalidRecoveryCode,
    /// Mauvais mot de passe, mauvais code ou compte inconnu : on ne dit pas lequel.
    #[error("identifiants incorrects")]
    InvalidCredentials,
    /// Le serveur est en panne, ou ce qu'il a renvoyé est incohérent.
    #[error("réponse du serveur inutilisable")]
    Server,
}
