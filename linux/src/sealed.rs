//! Un fichier que l'app garde chiffré, à lire comme un autre. Rien n'en est écrit en clair.

use std::{
    io::{self, Read, Seek, SeekFrom},
    sync::Arc,
};

use messagerie_app::{Contents, Failure};

pub struct Sealed {
    contents: Arc<Contents>,
    at: u64,
}

impl Sealed {
    pub fn new(contents: Arc<Contents>) -> Self {
        Self { contents, at: 0 }
    }
}

impl Read for Sealed {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let place = i64::try_from(self.at).map_err(io::Error::other)?;
        let wanted = i32::try_from(into.len()).unwrap_or(i32::MAX);
        let read = self.contents.read(place, wanted);
        let read = read.map_err(|Failure::Refused { code }| io::Error::other(code))?;
        into[..read.len()].copy_from_slice(&read);
        self.at += read.len() as u64;
        Ok(read.len())
    }
}

impl Seek for Sealed {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let end = u64::try_from(self.contents.size()).unwrap_or_default();
        let place = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => end.checked_add_signed(by),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
        };
        self.at = place.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}
