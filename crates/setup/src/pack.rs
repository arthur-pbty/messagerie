//! L'app compressée, à la suite du programme qui l'installe.
//!
//! Dans l'ordre : le programme, les fichiers de l'app compressés par zstd, puis la fin, qui
//! dit ce qu'il y a avant elle. Chaque fichier est son chemin, sa taille et son contenu.

use std::{
    fs::{self, File},
    io::{self, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
};

use ruzstd::decoding::StreamingDecoder;
use sha2::{Digest, Sha256};

const MARK: &[u8; 8] = b"MSGRPACK";
/// La version, la taille compressée, la taille dépliée, l'empreinte, et la marque.
const END: usize = 4 + 8 + 8 + 32 + MARK.len();
/// Le plus long chemin de l'app en est loin.
const LONGEST_PATH: usize = 1024;

#[derive(Debug)]
pub enum Broken {
    /// Un petit programme sans app derrière lui : celui qui désinstalle.
    Empty,
    /// Pas entier, ou modifié.
    Damaged,
    /// La personne a changé d'avis.
    Stopped,
    Disk(io::Error),
}

impl From<io::Error> for Broken {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidData => Self::Damaged,
            _ => Self::Disk(error),
        }
    }
}

/// L'app que porte un installateur.
#[derive(Debug)]
pub struct Pack {
    file: File,
    /// Où finit le programme, et où commence l'app.
    start: u64,
    packed: u64,
    print: [u8; 32],
    pub version: u32,
    /// Ce que l'app prend une fois installée, en octets.
    pub size: u64,
}

impl Pack {
    /// Lit la fin de l'installateur, sans rien déplier.
    pub fn open(path: &Path) -> Result<Self, Broken> {
        let mut file = File::open(path)?;
        let whole = file.metadata()?.len();
        let after = whole.checked_sub(END as u64).ok_or(Broken::Empty)?;
        file.seek(SeekFrom::Start(after))?;
        let mut end = [0; END];
        file.read_exact(&mut end)?;
        let mut end = &end[..];
        let version = u32::from_le_bytes(take(&mut end)?);
        let packed = u64::from_le_bytes(take(&mut end)?);
        let size = u64::from_le_bytes(take(&mut end)?);
        let print = take(&mut end)?;
        if end != MARK {
            return Err(Broken::Empty);
        }
        let start = after.checked_sub(packed).ok_or(Broken::Damaged)?;
        Ok(Self { file, start, packed, print, version, size })
    }

    /// L'app est entière. Sinon, elle a été mal téléchargée.
    pub fn check(&mut self) -> Result<(), Broken> {
        self.file.seek(SeekFrom::Start(self.start))?;
        let mut print = Sha256::new();
        io::copy(&mut (&mut self.file).take(self.packed), &mut print)?;
        if print.finalize()[..] == self.print { Ok(()) } else { Err(Broken::Damaged) }
    }

    /// Déplie l'app dans ce dossier. `told` reçoit ce qui est fait, de 0 à 1, et rend `false`
    /// pour tout arrêter.
    pub fn unfold(&mut self, to: &Path, mut told: impl FnMut(f64) -> bool) -> Result<(), Broken> {
        self.file.seek(SeekFrom::Start(self.start))?;
        let packed = (&mut self.file).take(self.packed);
        let mut packed = StreamingDecoder::new(packed).map_err(|_| Broken::Damaged)?;
        let mut done = 0;
        let mut part = vec![0; 1 << 20];
        while let Some((path, size)) = next(&mut packed)? {
            let path = to.join(path);
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?;
            }
            let mut file = File::create_new(path)?;
            let mut left = size;
            while left > 0 {
                let part = &mut part[..left.min(1 << 20) as usize];
                packed.read_exact(part)?;
                file.write_all(part)?;
                left -= part.len() as u64;
                done += part.len() as u64;
                if !told(done as f64 / self.size.max(1) as f64) {
                    return Err(Broken::Stopped);
                }
            }
            // Une coupure de courant juste après le remplacement ne doit pas la laisser vide.
            file.sync_all()?;
        }
        if done == self.size { Ok(()) } else { Err(Broken::Damaged) }
    }

    /// Le programme sans l'app : c'est lui qui désinstalle.
    pub fn bare(&mut self, to: &Path) -> Result<(), Broken> {
        self.file.seek(SeekFrom::Start(0))?;
        io::copy(&mut (&mut self.file).take(self.start), &mut File::create(to)?)?;
        Ok(())
    }
}

fn take<const N: usize>(from: &mut &[u8]) -> io::Result<[u8; N]> {
    let mut some = [0; N];
    from.read_exact(&mut some)?;
    Ok(some)
}

/// Le chemin et la taille du fichier suivant. `None` : c'était le dernier.
fn next(packed: &mut impl Read) -> Result<Option<(PathBuf, u64)>, Broken> {
    let mut length = [0; 4];
    packed.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length == 0 {
        return Ok(None);
    }
    if length > LONGEST_PATH {
        return Err(Broken::Damaged);
    }
    let mut path = vec![0; length];
    packed.read_exact(&mut path)?;
    let mut size = [0; 8];
    packed.read_exact(&mut size)?;
    let path = PathBuf::from(String::from_utf8(path).map_err(|_| Broken::Damaged)?);
    // Jamais ailleurs que dans le dossier de l'app.
    if !path.components().all(|part| matches!(part, Component::Normal(_))) {
        return Err(Broken::Damaged);
    }
    Ok(Some((path, u64::from_le_bytes(size))))
}

/// Met l'app de ce dossier à la suite du programme. `squeeze` la compresse, en zstd.
pub fn wrap(
    program: &Path,
    dir: &Path,
    version: u32,
    to: &Path,
    squeeze: impl FnOnce(Vec<u8>) -> io::Result<Vec<u8>>,
) -> io::Result<()> {
    let (mut plain, mut size) = (Vec::new(), 0);
    for path in files(dir)? {
        let inside = path.strip_prefix(dir).map_err(io::Error::other)?;
        let name = inside.to_str().ok_or(io::ErrorKind::InvalidFilename)?.replace('\\', "/");
        let content = fs::read(&path)?;
        plain.extend((name.len() as u32).to_le_bytes());
        plain.extend(name.as_bytes());
        plain.extend((content.len() as u64).to_le_bytes());
        size += content.len() as u64;
        plain.extend(content);
    }
    plain.extend(0_u32.to_le_bytes());
    let packed = squeeze(plain)?;
    let mut file = BufWriter::new(File::create(to)?);
    file.write_all(&fs::read(program)?)?;
    file.write_all(&packed)?;
    file.write_all(&version.to_le_bytes())?;
    file.write_all(&(packed.len() as u64).to_le_bytes())?;
    file.write_all(&size.to_le_bytes())?;
    file.write_all(&Sha256::digest(&packed))?;
    file.write_all(MARK)?;
    file.flush()
}

/// Toujours dans le même ordre : la même app donne le même installateur.
fn files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut all = Vec::new();
    for one in fs::read_dir(dir)? {
        let path = one?.path();
        if path.is_dir() { all.extend(files(&path)?) } else { all.push(path) }
    }
    all.sort();
    Ok(all)
}
