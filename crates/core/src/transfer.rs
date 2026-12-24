//! Envoyer et recevoir le contenu d'un fichier, morceau par morceau.
//!
//! Chaque fichier a sa clé, qui voyage dans son message. Un morceau déplacé,
//! manquant ou venu d'un autre fichier ne s'ouvre pas.

use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use messagerie_proto::{
    ConversationId, FileId, Fixed,
    api::{CHUNK_BYTES, FileCreated, LARGEST_FILE, NewFile},
};
use zeroize::Zeroizing;

use crate::{
    Attachment, AttachmentKind, DeviceState, Error, Transport,
    transport::{Connection, left, with_token},
};

/// Tous les morceaux, avant d'être chiffrés, sauf le dernier.
pub const CLEAR_CHUNK: usize = 1024 * 1024;
/// 100 Mio.
pub(crate) const LARGEST: u64 = LARGEST_FILE / CHUNK_BYTES * CLEAR_CHUNK as u64;
/// Un fichier est complété à un multiple de cette taille.
const STEP: u64 = 64 * 1024;

/// Séparé de `Client`, qui reste libre d'écrire et de recevoir pendant un
/// transfert.
pub struct Transfers<T> {
    transport: T,
    token: Zeroizing<String>,
}

impl<T: Transport> Transfers<T> {
    pub(crate) fn new(transport: T, state: &DeviceState) -> Self {
        Self { transport, token: Zeroizing::new(state.token.clone()) }
    }

    fn server(&self) -> Connection<'_> {
        with_token(&self.transport, &self.token)
    }

    /// Réserve la place de ce fichier.
    pub async fn start(&self, id: &ConversationId, size: u64) -> Result<Upload, Error> {
        if size > LARGEST {
            return Err(Error::FileTooLarge);
        }
        let path = format!("/v1/conversations/{id}/files");
        let new = NewFile { size: sealed_size(size) };
        let FileCreated { id } = self.server().post(&path, &new).await.map_err(left)?;
        let sealer = Sealer { id, key: Fixed::random(), size };
        Ok(Upload { sealer, place: 0, unsent: None })
    }

    /// Envoie le morceau suivant : `CLEAR_CHUNK` octets, sauf le dernier. Un fichier
    /// vide en a un, vide.
    pub async fn push(&self, upload: &mut Upload, bytes: &[u8]) -> Result<(), Error> {
        // Chiffrer deux contenus à la même place les livrerait tous les deux.
        if upload.unsent.is_some() {
            return Err(Error::InvalidFile);
        }
        upload.unsent = Some(upload.sealer.seal(upload.place, bytes)?);
        self.resend(upload).await
    }

    /// Après une coupure : renvoie les mêmes octets. Sans effet si tout est arrivé.
    pub async fn resend(&self, upload: &mut Upload) -> Result<(), Error> {
        let Some(sealed) = &upload.unsent else { return Ok(()) };
        let path = format!("/v1/files/{}/{}", upload.sealer.id, upload.place);
        self.server().post_bytes(&path, sealed.clone()).await?;
        upload.unsent = None;
        upload.place += 1;
        Ok(())
    }

    /// Un des `Attachment::chunks` morceaux, déchiffré.
    pub async fn pull(&self, file: &Attachment, place: u32) -> Result<Zeroizing<Vec<u8>>, Error> {
        if file.size > LARGEST {
            return Err(Error::FileTooLarge);
        }
        let sealer = Sealer { id: file.id, key: file.key, size: file.size };
        let sealed = self.server().get_bytes(&format!("/v1/files/{}/{place}", file.id)).await?;
        sealer.open(place, &sealed)
    }
}

/// Un fichier en cours d'envoi.
pub struct Upload {
    sealer: Sealer,
    /// Le prochain morceau.
    place: u32,
    /// Déjà chiffré, mais peut-être pas arrivé.
    unsent: Option<Vec<u8>>,
}

impl Upload {
    /// Tout est arrivé : de quoi le joindre à un message, avant une semaine.
    pub fn finish(self, name: &str, kind: AttachmentKind) -> Result<Attachment, Error> {
        let Sealer { id, key, size } = self.sealer;
        if self.place != chunks(size) {
            return Err(Error::InvalidFile);
        }
        Ok(Attachment { id, key, size, name: name.to_owned(), kind }.cleaned())
    }
}

impl Attachment {
    /// Le nombre de morceaux à demander avec `Transfers::pull`.
    pub fn chunks(&self) -> u32 {
        chunks(self.size)
    }
}

fn padded(size: u64) -> u64 {
    size.max(1).next_multiple_of(STEP)
}

fn chunks(size: u64) -> u32 {
    u32::try_from(padded(size.min(LARGEST)).div_ceil(CLEAR_CHUNK as u64)).unwrap_or(u32::MAX)
}

fn sealed_size(size: u64) -> u64 {
    padded(size) + u64::from(chunks(size)) * (CHUNK_BYTES - CLEAR_CHUNK as u64)
}

struct Sealer {
    id: FileId,
    key: Fixed<32>,
    size: u64,
}

impl Sealer {
    /// Ce qu'il y a à cette place, sur `size` octets.
    fn length(size: u64, place: u32) -> usize {
        let left = size.saturating_sub(u64::from(place) * CLEAR_CHUNK as u64);
        usize::try_from(left).unwrap_or(CLEAR_CHUNK).min(CLEAR_CHUNK)
    }

    fn seal(&self, place: u32, bytes: &[u8]) -> Result<Vec<u8>, Error> {
        if place >= chunks(self.size) || bytes.len() != Self::length(self.size, place) {
            return Err(Error::InvalidFile);
        }
        let mut padded_bytes = Zeroizing::new(Vec::with_capacity(CLEAR_CHUNK));
        padded_bytes.extend_from_slice(bytes);
        padded_bytes.resize(Self::length(padded(self.size), place), 0);
        let payload = Payload { msg: &padded_bytes, aad: &self.associated_data(place) };
        let sealed = self.cipher().encrypt(&nonce(place), payload);
        Ok(sealed.expect("un morceau tient toujours en mémoire"))
    }

    fn open(&self, place: u32, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
        let payload = Payload { msg: sealed, aad: &self.associated_data(place) };
        let bytes =
            self.cipher().decrypt(&nonce(place), payload).map_err(|_| Error::InvalidFile)?;
        let mut bytes = Zeroizing::new(bytes);
        if bytes.len() != Self::length(padded(self.size), place) {
            return Err(Error::InvalidFile);
        }
        bytes.truncate(Self::length(self.size, place));
        Ok(bytes)
    }

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new(&self.key.0.into())
    }

    fn associated_data(&self, place: u32) -> Vec<u8> {
        let (place, chunks) = (place.to_be_bytes(), chunks(self.size).to_be_bytes());
        [b"messagerie/v1/file\0".as_slice(), self.id.as_bytes(), &place, &chunks].concat()
    }
}

/// La clé ne sert qu'à ce fichier, et chaque place n'est chiffrée qu'une fois.
fn nonce(place: u32) -> XNonce {
    let mut nonce = XNonce::default();
    nonce[..4].copy_from_slice(&place.to_be_bytes());
    nonce
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    fn sealer(size: u64) -> Sealer {
        Sealer { id: FileId::random(), key: Fixed::random(), size }
    }

    #[test]
    fn size_is_hidden() {
        assert_eq!(sealed_size(1), sealed_size(60_000));
        assert_eq!(sealed_size(0), sealed_size(1));
        for (size, sealed, count) in [
            (1, 64 * 1024 + 16, 1),
            (MIB - 1, CHUNK_BYTES, 1),
            (MIB, CHUNK_BYTES, 1),
            (MIB + 1, CHUNK_BYTES + 64 * 1024 + 16, 2),
            (LARGEST, LARGEST_FILE, 100),
        ] {
            assert_eq!((sealed_size(size), chunks(size)), (sealed, count), "{size}");
        }
        assert_eq!(LARGEST, 100 * MIB);
    }

    #[test]
    fn damaged_moved_or_missing_chunks_are_refused() {
        let file = sealer(3 * MIB);
        let clear = vec![7; CLEAR_CHUNK];
        let sealed: Vec<_> = (0..3).map(|place| file.seal(place, &clear).unwrap()).collect();
        for (place, sealed) in (0..).zip(&sealed) {
            assert!(*file.open(place, sealed).unwrap() == clear);
        }

        let mut damaged = sealed[0].clone();
        damaged[500] ^= 1;
        assert!(file.open(0, &damaged).is_err());
        assert!(file.open(0, &sealed[1]).is_err(), "déplacé");
        assert!(file.open(0, &sealed[0][..500]).is_err(), "coupé");
        assert!(file.open(0, &[]).is_err());
        let other = Sealer { id: FileId::random(), ..file };
        assert!(other.open(0, &sealed[0]).is_err(), "d'un autre fichier");
        let shorter = Sealer { size: 2 * MIB, id: file.id, key: file.key };
        assert!(shorter.open(0, &sealed[0]).is_err(), "il en manque un");
    }

    #[test]
    fn a_file_that_changed_meanwhile_is_refused() {
        let file = sealer(MIB + 10);
        for (place, length) in [(0, 10), (0, CLEAR_CHUNK + 1), (1, 9), (1, 11), (2, 0), (2, 10)] {
            assert!(file.seal(place, &vec![0; length]) == Err(Error::InvalidFile), "{place}");
        }
    }
}
