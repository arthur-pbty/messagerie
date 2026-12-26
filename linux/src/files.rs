//! Ce que sont les fichiers, leur place à l'écran, et leur copie hors de l'app.

use std::{
    fs,
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

use messagerie_app::{Contents, Failure};

use crate::{names, words};

const WIDEST: f64 = 300.;
const TALLEST: f64 = 340.;
const NARROWEST: f64 = 112.;
const PIECE: i32 = 256 * 1024;

/// À alléger avant l'envoi. Un dessin SVG n'a pas de lieu, et peut contenir du code.
pub const PICTURES: [&str; 13] = [
    "jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "avif", "bmp", "tif", "tiff", "dng", "jxl",
];

pub const FILMS: [&str; 10] =
    ["mp4", "m4v", "mov", "webm", "mkv", "avi", "wmv", "3gp", "mpg", "mpeg"];

pub fn is_picture(name: &str) -> bool {
    ends_like(name, &PICTURES)
}

pub fn is_film(name: &str) -> bool {
    ends_like(name, &FILMS)
}

/// Prise sans être développée : ce qui s'y lit n'est souvent qu'une vignette.
pub fn is_raw(name: &str) -> bool {
    ends_like(name, &["dng"])
}

fn ends_like(name: &str, endings: &[&str]) -> bool {
    let ending = Path::new(name).extension();
    ending.is_some_and(|ending| endings.iter().any(|one| ending.eq_ignore_ascii_case(one)))
}

/// La taille d'une image dans la discussion, avant même qu'elle soit là. `wide` et `high` :
/// ce qu'en dit l'ami. `room` : la largeur de la bulle.
pub fn place(wide: u32, high: u32, room: f64) -> (f64, f64) {
    let (wide, high) = (f64::from(wide.max(1)), f64::from(high.max(1)));
    // Un trait de 2 000 sur 20 reste assez haut pour être touché.
    let ratio = (wide / high).clamp(0.5, 2.5);
    let width = room.min(WIDEST).min(TALLEST * ratio).min(wide).max(NARROWEST);
    (width, width / ratio)
}

/// Copie ce fichier dans ce dossier, à côté des autres. `name` : le nom donné par l'ami.
/// L'erreur est la phrase à montrer.
pub fn save(contents: &Contents, folder: &Path, name: &str) -> Result<PathBuf, String> {
    let full = |_| words::SAVE_FAILED.to_owned();
    let (path, mut made) = create(folder, &names::safe(name)).map_err(full)?;
    let copied = copy(contents, &mut made, full);
    if copied.is_err() {
        // Un morceau de fichier passerait pour le fichier entier.
        let _ = fs::remove_file(&path);
    }
    copied.map(|()| path)
}

fn copy(
    contents: &Contents,
    to: &mut fs::File,
    full: impl Fn(io::Error) -> String,
) -> Result<(), String> {
    let mut at = 0;
    while at < contents.size() {
        let piece = contents
            .read(at, PIECE)
            .map_err(|Failure::Refused { code }| words::not_received(&code).to_owned())?;
        if piece.is_empty() {
            break;
        }
        to.write_all(&piece).map_err(&full)?;
        at += piece.len() as i64;
    }
    Ok(())
}

/// « photo.jpg », puis « photo (1).jpg » : rien n'est remplacé, et aucun raccourci suivi.
fn create(folder: &Path, name: &str) -> io::Result<(PathBuf, fs::File)> {
    let (stem, ending) = match name.rsplit_once('.') {
        Some((stem, ending)) => (stem, format!(".{ending}")),
        None => (name, String::new()),
    };
    let mut tries = 0;
    loop {
        let other = if tries == 0 { name.to_owned() } else { format!("{stem} ({tries}){ending}") };
        let path = folder.join(other);
        match fs::File::create_new(&path) {
            Ok(made) => return Ok((path, made)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => tries += 1,
            Err(error) => return Err(error),
        }
    }
}
