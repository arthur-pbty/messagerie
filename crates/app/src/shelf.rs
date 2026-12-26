//! Les fichiers sur l'appareil, reçus ou en attente de partir. Aucun n'y est en clair.
//!
//! Un fichier est une suite de blocs, chacun scellé à sa place avec la clé de l'app :
//! on peut en lire le milieu sans ouvrir le reste.

use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use chacha20poly1305::{
    AeadCore, KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, OsRng, Payload},
};
use messagerie_core::{CLEAR_CHUNK, Error};
use zeroize::Zeroizing;

const NONCE: usize = 24;
const SEALED: usize = NONCE + CLEAR_CHUNK + 16;

/// Pourquoi un fichier est là.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Reçu en entier.
    Received,
    /// Reçu en entier, avec un message éphémère : il ne reste pas.
    Brief,
    /// Il en manque la fin.
    Partial,
    /// Choisi ou enregistré ici, pas encore envoyé.
    Leaving,
}

impl Place {
    const ALL: [Self; 4] = [Self::Received, Self::Brief, Self::Partial, Self::Leaving];

    fn extension(self) -> &'static str {
        match self {
            Self::Received => "in",
            Self::Brief => "brief",
            Self::Partial => "part",
            Self::Leaving => "out",
        }
    }
}

#[derive(Clone)]
pub struct Shelf {
    dir: PathBuf,
    cipher: Arc<XChaCha20Poly1305>,
}

impl Shelf {
    pub fn open(dir: PathBuf, key: &[u8; 32]) -> io::Result<Self> {
        fs::create_dir_all(&dir)?;
        Ok(Self { dir, cipher: Arc::new(XChaCha20Poly1305::new(key.into())) })
    }

    /// `id` vient de nous ou du serveur, et a déjà été relu : ni point, ni barre.
    fn path(&self, id: &str, place: Place) -> PathBuf {
        self.dir.join(format!("{id}.{}", place.extension()))
    }

    /// Écrit un nouveau fichier, ou reprend celui-ci après son dernier bloc entier.
    pub fn writer(&self, id: &str, place: Place) -> Result<Writer, Error> {
        let path = self.path(id, place);
        // Pas en ajout seul : Windows refuserait d'en couper la fin.
        let mut options = OpenOptions::new();
        let options = options.create(true).truncate(false).write(true);
        let mut file = options.open(&path).map_err(failed)?;
        let blocks = file.metadata().map_err(failed)?.len() / SEALED as u64;
        file.set_len(blocks * SEALED as u64).map_err(failed)?;
        file.seek(SeekFrom::End(0)).map_err(failed)?;
        let blocks = u32::try_from(blocks).map_err(|_| Error::FileTooLarge)?;
        Ok(Writer { cipher: self.cipher.clone(), id: id.to_owned(), file, blocks })
    }

    /// De quoi lire ce fichier de `size` octets. `None` s'il n'est pas là en entier.
    pub fn reader(&self, id: &str, size: u64) -> Option<Reader> {
        [Place::Received, Place::Brief, Place::Leaving].into_iter().find_map(|place| {
            // En écriture aussi : sinon, Windows refuserait d'en changer la date.
            let file = OpenOptions::new().read(true).write(true).open(self.path(id, place)).ok()?;
            (file.metadata().ok()?.len() == sealed_size(size)).then(|| {
                // Le dernier à avoir servi part en dernier.
                let _ = file.set_modified(SystemTime::now());
                let (cipher, id) = (self.cipher.clone(), id.to_owned());
                Reader { cipher, id, file, size, last: None }
            })
        })
    }

    /// Il est là en entier : il change de place.
    pub fn settle(&self, id: &str, place: Place) -> Result<(), Error> {
        fs::rename(self.path(id, Place::Partial), self.path(id, place)).map_err(failed)
    }

    /// Son message est éphémère : il ne restera pas.
    pub fn shorten(&self, id: &str) {
        let _ = fs::rename(self.path(id, Place::Received), self.path(id, Place::Brief));
    }

    /// Un fichier parti d'ici se relit sous le nom que le serveur lui a donné.
    pub fn adopt(&self, leaving: &str, size: u64, id: &str, place: Place) -> Result<(), Error> {
        let mut reader = self.reader(leaving, size).ok_or(Error::Storage)?;
        self.forget_at(id, Place::Partial);
        let mut writer = self.writer(id, Place::Partial)?;
        for block in 0..blocks(size) {
            writer.write(reader.block(block)?)?;
        }
        writer.finish()?;
        self.settle(id, place)
    }

    pub fn forget(&self, id: &str) {
        Place::ALL.into_iter().for_each(|place| self.forget_at(id, place));
    }

    pub fn forget_at(&self, id: &str, place: Place) {
        let _ = fs::remove_file(self.path(id, place));
    }

    pub fn clear(&self) {
        self.files().for_each(|(path, _)| drop(fs::remove_file(path)));
    }

    /// Oublie ce qui ne servira plus : les éphémères, et ce qui devait partir sans être
    /// dans `leaving`.
    pub fn tidy(&self, leaving: &BTreeSet<String>) {
        for (path, _) in self.files() {
            let awaited =
                path.file_stem().is_some_and(|id| leaving.contains(&*id.to_string_lossy()));
            let is = |place: Place| path.extension().is_some_and(|one| one == place.extension());
            if is(Place::Brief) || (is(Place::Leaving) && !awaited) {
                let _ = fs::remove_file(path);
            }
        }
    }

    pub fn forget_brief(&self) {
        let brief =
            |path: &Path| path.extension().is_some_and(|one| one == Place::Brief.extension());
        self.files()
            .filter(|(path, _)| brief(path))
            .for_each(|(path, _)| drop(fs::remove_file(path)));
    }

    /// Oublie les plus anciens à avoir servi, au-delà de `limit` octets. Ce qui doit
    /// partir reste toujours.
    pub fn shrink(&self, limit: u64) {
        let mut received: Vec<_> = self
            .files()
            .filter(|(path, _)| {
                path.extension().is_some_and(|one| one != Place::Leaving.extension())
            })
            .collect();
        received.sort_by_key(|(_, about)| about.modified().ok());
        let mut total: u64 = received.iter().map(|(_, about)| about.len()).sum();
        for (path, about) in received {
            if total <= limit {
                break;
            }
            if fs::remove_file(path).is_ok() {
                total -= about.len();
            }
        }
    }

    fn files(&self) -> impl Iterator<Item = (PathBuf, fs::Metadata)> {
        let files = fs::read_dir(&self.dir).into_iter().flatten().flatten();
        files.filter_map(|file| Some((file.path(), file.metadata().ok()?)))
    }
}

pub struct Writer {
    cipher: Arc<XChaCha20Poly1305>,
    id: String,
    file: File,
    blocks: u32,
}

impl Writer {
    /// Le nombre de blocs déjà là.
    pub fn blocks(&self) -> u32 {
        self.blocks
    }

    /// Écrit le bloc suivant : `CLEAR_CHUNK` octets, sauf le dernier. Un fichier vide en
    /// a un, vide.
    pub fn write(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
        let payload = Payload { msg: bytes, aad: &associated(&self.id, self.blocks) };
        let sealed = self.cipher.encrypt(&nonce, payload).map_err(|_| Error::Storage)?;
        self.file.write_all(&[nonce.as_slice(), &sealed].concat()).map_err(failed)?;
        self.blocks += 1;
        Ok(())
    }

    pub fn finish(self) -> Result<(), Error> {
        self.file.sync_all().map_err(failed)
    }
}

pub struct Reader {
    cipher: Arc<XChaCha20Poly1305>,
    id: String,
    file: File,
    size: u64,
    /// Un lecteur de vidéo demande quelques octets à la fois.
    last: Option<(u32, Zeroizing<Vec<u8>>)>,
}

impl Reader {
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Ce bloc, déchiffré.
    pub fn block(&mut self, place: u32) -> Result<&[u8], Error> {
        if self.last.as_ref().is_none_or(|(known, _)| *known != place) {
            let start = u64::from(place) * SEALED as u64;
            self.file.seek(SeekFrom::Start(start)).map_err(failed)?;
            let mut sealed = Vec::new();
            (&mut self.file).take(SEALED as u64).read_to_end(&mut sealed).map_err(failed)?;
            let (nonce, sealed) = sealed.split_at_checked(NONCE).ok_or(Error::Storage)?;
            let payload = Payload { msg: sealed, aad: &associated(&self.id, place) };
            let opened = self.cipher.decrypt(XNonce::from_slice(nonce), payload);
            self.last = Some((place, Zeroizing::new(opened.map_err(|_| Error::Storage)?)));
        }
        Ok(self.last.as_ref().map_or(&[], |(_, bytes)| bytes.as_slice()))
    }

    /// Au plus `length` octets, à partir de `at`. Vide à la fin.
    pub fn read(&mut self, at: u64, length: usize) -> Result<Vec<u8>, Error> {
        let end = at.saturating_add(length as u64).min(self.size);
        let mut read = Vec::with_capacity(usize::try_from(end.saturating_sub(at)).unwrap_or(0));
        let mut next = at;
        while next < end {
            let place = u32::try_from(next / CLEAR_CHUNK as u64).map_err(|_| Error::Storage)?;
            let block = self.block(place)?;
            // Tient toujours : c'est le reste d'une division par un `usize`.
            let from = (next % CLEAR_CHUNK as u64) as usize;
            let wanted = usize::try_from(end - next).unwrap_or(usize::MAX);
            let part = block.get(from..).ok_or(Error::Storage)?;
            let part = &part[..part.len().min(wanted)];
            if part.is_empty() {
                return Err(Error::Storage);
            }
            read.extend_from_slice(part);
            next += part.len() as u64;
        }
        Ok(read)
    }
}

/// Le nombre de blocs d'un fichier.
pub fn blocks(size: u64) -> u32 {
    u32::try_from(size.max(1).div_ceil(CLEAR_CHUNK as u64)).unwrap_or(u32::MAX)
}

fn sealed_size(size: u64) -> u64 {
    size + u64::from(blocks(size)) * (SEALED - CLEAR_CHUNK) as u64
}

/// Un bloc déplacé, ou venu d'un autre fichier, ne s'ouvre pas.
fn associated(id: &str, place: u32) -> Vec<u8> {
    format!("messagerie/v1/shelf/{id}/{place}").into_bytes()
}

fn failed(_: io::Error) -> Error {
    Error::Storage
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "un essai qui échoue doit s'arrêter net")]
mod tests {
    use std::time::Duration;

    use tempfile::TempDir;

    use super::*;

    fn shelf() -> (TempDir, Shelf) {
        let dir = TempDir::new().unwrap();
        let shelf = Shelf::open(dir.path().join("files"), &[3; 32]).unwrap();
        (dir, shelf)
    }

    fn content(size: usize) -> Vec<u8> {
        (0..size).map(|at| (at / 7) as u8).collect()
    }

    fn keep(shelf: &Shelf, id: &str, place: Place, bytes: &[u8]) {
        let mut writer = shelf.writer(id, place).unwrap();
        if bytes.is_empty() {
            writer.write(&[]).unwrap();
        }
        bytes.chunks(CLEAR_CHUNK).for_each(|chunk| writer.write(chunk).unwrap());
        writer.finish().unwrap();
    }

    #[test]
    fn a_file_reads_from_anywhere() {
        let (_dir, shelf) = shelf();
        for size in [0, 1, CLEAR_CHUNK - 1, CLEAR_CHUNK, 2 * CLEAR_CHUNK + 10] {
            let bytes = content(size);
            keep(&shelf, "a", Place::Received, &bytes);
            let mut reader = shelf.reader("a", size as u64).unwrap();
            for (at, length) in [(0, size), (size / 2, 100), (CLEAR_CHUNK - 5, 10), (size, 10)] {
                let end = (at + length).min(size);
                let expected = bytes.get(at..end).unwrap_or_default();
                assert!(reader.read(at as u64, length).unwrap() == expected, "{size} {at}");
            }
            shelf.forget("a");
            assert!(shelf.reader("a", size as u64).is_none());
        }
    }

    #[test]
    fn nothing_is_readable_from_outside() {
        let (dir, shelf) = shelf();
        keep(&shelf, "a", Place::Received, &b"le code du portail ".repeat(50));
        let path = dir.path().join("files/a.in");
        let bytes = fs::read(&path).unwrap();
        assert!(!bytes.windows(7).any(|part| part == b"portail"));

        // Un autre nom, une autre place, une fin coupée.
        fs::copy(&path, dir.path().join("files/b.in")).unwrap();
        assert!(shelf.reader("b", 950).unwrap().read(0, 10).is_err());
        assert!(shelf.reader("a", 949).is_none());
        let bytes = content(2 * CLEAR_CHUNK);
        keep(&shelf, "c", Place::Received, &bytes);
        let sealed = fs::read(dir.path().join("files/c.in")).unwrap();
        let swapped = [&sealed[SEALED..], &sealed[..SEALED]].concat();
        fs::write(dir.path().join("files/c.in"), swapped).unwrap();
        assert!(shelf.reader("c", bytes.len() as u64).unwrap().read(0, 10).is_err());
    }

    #[test]
    fn an_interrupted_file_goes_on() {
        let (dir, shelf) = shelf();
        let bytes = content(2 * CLEAR_CHUNK + 5);
        let mut writer = shelf.writer("a", Place::Partial).unwrap();
        writer.write(&bytes[..CLEAR_CHUNK]).unwrap();
        writer.write(&bytes[CLEAR_CHUNK..2 * CLEAR_CHUNK]).unwrap();
        drop(writer);
        // Tuée au milieu d'un bloc.
        let path = dir.path().join("files/a.part");
        let length = fs::metadata(&path).unwrap().len();
        OpenOptions::new().write(true).open(&path).unwrap().set_len(length - 9).unwrap();
        assert!(shelf.reader("a", bytes.len() as u64).is_none());
        let mut writer = shelf.writer("a", Place::Partial).unwrap();
        assert_eq!(writer.blocks(), 1);
        writer.write(&bytes[CLEAR_CHUNK..2 * CLEAR_CHUNK]).unwrap();
        writer.write(&bytes[2 * CLEAR_CHUNK..]).unwrap();
        writer.finish().unwrap();
        shelf.settle("a", Place::Received).unwrap();
        let mut reader = shelf.reader("a", bytes.len() as u64).unwrap();
        assert!(reader.read(0, bytes.len()).unwrap() == bytes);

        keep(&shelf, "mine", Place::Leaving, &bytes);
        shelf.adopt("mine", bytes.len() as u64, "sent", Place::Received).unwrap();
        let mut reader = shelf.reader("sent", bytes.len() as u64).unwrap();
        assert!(reader.read(0, bytes.len()).unwrap() == bytes);
    }

    #[test]
    fn the_oldest_leave_first() {
        let (_dir, shelf) = shelf();
        for (id, place) in [
            // Le premier arrivé, mais le dernier à servir.
            ("used", Place::Received),
            ("old", Place::Received),
            ("leaving", Place::Leaving),
            ("dropped", Place::Leaving),
            ("brief", Place::Brief),
        ] {
            keep(&shelf, id, place, &content(1_000));
            std::thread::sleep(Duration::from_millis(15));
        }
        let left = |shelf: &Shelf| {
            let ids = ["old", "used", "leaving", "dropped", "brief"];
            ids.into_iter().filter(|id| shelf.reader(id, 1_000).is_some()).count()
        };
        assert_eq!(left(&shelf), 5);
        shelf.tidy(&["leaving".to_owned()].into());
        assert!(shelf.reader("dropped", 1_000).is_none() && shelf.reader("brief", 1_000).is_none());
        std::thread::sleep(Duration::from_millis(15));
        drop(shelf.reader("used", 1_000));
        shelf.shrink(1_500);
        assert!(shelf.reader("old", 1_000).is_none() && shelf.reader("used", 1_000).is_some());
        shelf.shrink(0);
        assert!(shelf.reader("used", 1_000).is_none() && shelf.reader("leaving", 1_000).is_some());
        shelf.clear();
        assert_eq!(left(&shelf), 0);
    }
}
