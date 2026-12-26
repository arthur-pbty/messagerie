//! Ce qui peut mal se passer, dit de façon utile à une interface.

use messagerie_proto::ConversationId;

use crate::{StorageError, WeakPassword};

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
    #[error("message vide ou trop long")]
    InvalidMessage,
    /// Inconnu, trop ancien ou déjà utilisé : le serveur ne sait pas lequel.
    #[error("lien d'ami inutilisable")]
    ExpiredInvitation,
    #[error("lien créé par ce compte")]
    OwnInvitation,
    /// Le lien reste valable pour quelqu'un d'autre.
    #[error("déjà amis")]
    AlreadyFriends(ConversationId),
    #[error("plus amis")]
    NotFriends,
    /// Mauvais mot de passe, mauvais code ou compte inconnu : on ne dit pas lequel.
    #[error("identifiants incorrects")]
    InvalidCredentials,
    /// Cet appareil a été déconnecté depuis un autre.
    #[error("appareil déconnecté")]
    SessionRevoked,
    #[error("étape trop ancienne ou déjà faite")]
    Expired,
    /// Supprimé entre-temps, peut-être depuis un autre appareil.
    #[error("message disparu")]
    MessageGone,
    #[error("fichier de plus de 100 Mio")]
    FileTooLarge,
    /// Il a changé pendant l'envoi, ou il est arrivé abîmé.
    #[error("fichier incomplet ou modifié")]
    InvalidFile,
    /// Effacé avec son message, ou envoyé sans message depuis trop longtemps.
    #[error("fichier disparu du serveur")]
    FileGone,
    /// Ce compte a envoyé trop de fichiers.
    #[error("plus de place sur le serveur")]
    StorageFull,
    #[error("trop d'essais")]
    RateLimited,
    #[error("serveur injoignable")]
    Network,
    /// Le serveur est en panne, ou ce qu'il a renvoyé est incohérent.
    #[error("réponse du serveur inutilisable")]
    Server,
    #[error("impossible d'enregistrer sur cet appareil")]
    Storage,
    /// Réessayer n'y changera rien : ce que l'appareil gardait est abîmé.
    #[error("données illisibles")]
    Unreadable,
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
            Self::InvalidMessage => "invalid_message",
            Self::ExpiredInvitation => "expired_invitation",
            Self::OwnInvitation => "own_invitation",
            Self::AlreadyFriends(_) => "already_friends",
            Self::NotFriends => "not_friends",
            Self::InvalidCredentials => "invalid_credentials",
            Self::SessionRevoked => "session_revoked",
            Self::Expired => "expired",
            Self::MessageGone => "message_gone",
            Self::FileTooLarge => "file_too_large",
            Self::InvalidFile => "invalid_file",
            Self::FileGone => "file_gone",
            Self::StorageFull => "storage_full",
            Self::RateLimited => "rate_limited",
            Self::Network => "network",
            Self::Server => "server",
            Self::Storage => "storage",
            Self::Unreadable => "unreadable",
        }
    }
}

impl From<StorageError> for Error {
    fn from(StorageError: StorageError) -> Self {
        Self::Storage
    }
}
