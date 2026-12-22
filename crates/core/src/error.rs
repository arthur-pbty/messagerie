//! Ce qui peut mal se passer, dit de façon utile à une interface.

use crate::WeakPassword;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("nom vide, trop long ou illisible")]
    InvalidName,
    #[error(transparent)]
    WeakPassword(#[from] WeakPassword),
    #[error("ID mal formé")]
    InvalidAccountId,
    #[error("code de secours mal formé")]
    InvalidRecoveryCode,
    /// Mauvais mot de passe, mauvais code ou compte inconnu : on ne dit pas lequel.
    #[error("identifiants incorrects")]
    InvalidCredentials,
    /// Cet appareil a été déconnecté depuis un autre.
    #[error("appareil déconnecté")]
    SessionRevoked,
    #[error("étape trop ancienne ou déjà faite")]
    Expired,
    #[error("trop d'essais")]
    RateLimited,
    #[error("serveur injoignable")]
    Network,
    /// Le serveur est en panne, ou ce qu'il a renvoyé est incohérent.
    #[error("réponse du serveur inutilisable")]
    Server,
}

impl Error {
    /// Nom stable, que les interfaces traduisent en phrase.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidName => "invalid_name",
            Self::WeakPassword(WeakPassword::TooShort) => "password_too_short",
            Self::WeakPassword(WeakPassword::TooLong) => "password_too_long",
            Self::WeakPassword(WeakPassword::TooCommon) => "password_too_common",
            Self::WeakPassword(WeakPassword::OnlyName) => "password_only_name",
            Self::InvalidAccountId => "invalid_account_id",
            Self::InvalidRecoveryCode => "invalid_recovery_code",
            Self::InvalidCredentials => "invalid_credentials",
            Self::SessionRevoked => "session_revoked",
            Self::Expired => "expired",
            Self::RateLimited => "rate_limited",
            Self::Network => "network",
            Self::Server => "server",
        }
    }
}
