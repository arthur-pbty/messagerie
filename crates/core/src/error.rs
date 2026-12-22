//! Ce qui peut mal se passer, dit de façon utile à une interface.

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("code de secours mal formé")]
    InvalidRecoveryCode,
    /// Le serveur est en panne, ou ce qu'il a renvoyé est incohérent.
    #[error("réponse du serveur inutilisable")]
    Server,
}
