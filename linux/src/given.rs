//! Un fichier que la personne donne : choisi, collé ou déposé.

use std::{
    fs,
    io::{self, Cursor, Read},
    sync::Arc,
};

use gtk::{gdk, gio, glib, prelude::*};
use messagerie_app::{Engine, FileKind};

use crate::{
    files, images,
    writing::{Chosen, Ready},
};

/// Plus lourd, le serveur n'en veut pas.
const HEAVIEST: u64 = 100 * 1024 * 1024;
const UNREADABLE: &str = "file_unreadable";
/// Ce que donne un navigateur : l'adresse d'une page, et non un fichier.
const WEB_PAGE: &str = "text/x-moz-url";

#[derive(Clone)]
enum Source {
    File(gio::File),
    Bytes(Arc<[u8]>),
}

#[derive(Clone)]
pub struct Given {
    pub name: String,
    /// Une photo, d'après son nom ou ce qu'en dit le système.
    is_picture: bool,
    source: Source,
}

/// Ce que contient un lot de fichiers.
#[derive(Default)]
pub struct Lot {
    pub files: Vec<Given>,
    /// Il y avait un dossier, qui ne s'envoie pas.
    pub folder: bool,
    /// L'un d'eux n'est plus là, ou ne se lit pas.
    pub unreadable: bool,
}

/// Des fichiers, ou une image. Copiée avec du texte, l'image n'en est que le dessin.
pub fn holds(given: &gdk::ContentFormats) -> bool {
    holds_files(given) || (given.contains_type(gdk::Texture::static_type()) && !holds_text(given))
}

pub fn holds_files(given: &gdk::ContentFormats) -> bool {
    given.contains_type(gdk::FileList::static_type()) && !given.contain_mime_type(WEB_PAGE)
}

fn holds_text(given: &gdk::ContentFormats) -> bool {
    given.contains_type(glib::Type::STRING)
}

/// Sépare les fichiers du reste. Un tuyau ou un appareil ne finirait jamais.
pub async fn sort(all: Vec<gio::File>) -> Lot {
    let mut lot = Lot::default();
    for file in all {
        let asked = "standard::type,standard::display-name,standard::content-type";
        let flags = gio::FileQueryInfoFlags::NONE;
        let info = file.query_info_future(asked, flags, glib::Priority::DEFAULT).await;
        let Ok(info) = info else {
            lot.unreadable = true;
            continue;
        };
        match info.file_type() {
            gio::FileType::Regular => {
                let name = info.display_name().to_string();
                let is_picture = files::is_picture(&name) || is_picture(&info);
                lot.files.push(Given { name, is_picture, source: Source::File(file) });
            }
            gio::FileType::Directory => lot.folder = true,
            _ => lot.unreadable = true,
        }
    }
    lot
}

/// Sans la bonne fin à son nom, une photo garderait son lieu sans que rien ne le dise.
fn is_picture(info: &gio::FileInfo) -> bool {
    let kind = info.attribute_string(gio::FILE_ATTRIBUTE_STANDARD_CONTENT_TYPE);
    kind.is_some_and(|kind| kind.starts_with("image/") && !kind.starts_with("image/svg"))
}

impl Given {
    /// Une image copiée d'un autre programme.
    pub async fn pasted(image: gdk::Texture) -> Option<Self> {
        let bytes = gio::spawn_blocking(move || image.save_to_png_bytes()).await.ok()?;
        let source = Source::Bytes(bytes.as_ref().into());
        Some(Self { name: "image.png".to_owned(), is_picture: true, source })
    }

    /// Peut attendre longtemps un disque lent : jamais sur le fil de l'écran.
    fn open(&self) -> io::Result<Box<dyn Read + Send>> {
        match &self.source {
            Source::Bytes(bytes) => Ok(Box::new(Cursor::new(bytes.clone()))),
            Source::File(file) => match file.path() {
                Some(path) => Ok(Box::new(fs::File::open(path)?)),
                // Un téléphone branché, ou un autre ordinateur.
                None => {
                    let from = file.read(gio::Cancellable::NONE).map_err(io::Error::other)?;
                    let mut all = Vec::new();
                    from.into_read().take(HEAVIEST + 1).read_to_end(&mut all)?;
                    Ok(Box::new(Cursor::new(all)))
                }
            },
        }
    }

    /// Une photo redessinée. `None` : elle part telle quelle.
    fn light(&self) -> io::Result<Option<images::Light>> {
        if files::is_raw(&self.name) {
            return Ok(None);
        }
        let mut photo = Vec::new();
        self.open()?.take(HEAVIEST + 1).read_to_end(&mut photo)?;
        Ok(images::lighten(&photo))
    }

    /// L'allège s'il le faut, et le confie au moteur. `as_is` : sans l'alléger, ni en retirer le
    /// lieu. L'erreur est un code.
    pub async fn prepare(self, engine: Arc<Engine>, as_is: bool) -> Result<Ready, String> {
        let is_picture = !as_is && self.is_picture;
        let light = if is_picture {
            let one = self.clone();
            // Un fichier abîmé peut perdre la bibliothèque qui le lit : il part tel quel.
            gio::spawn_blocking(move || one.light()).await.unwrap_or(Ok(None))
        } else {
            Ok(None)
        };
        let light = light.map_err(|_| UNREADABLE)?;
        let unreadable = is_picture && light.is_none();
        let (kind, jpeg, thumbnail) = match light {
            Some(light) => (light.kind, light.jpeg, Some(light.thumbnail.into())),
            None => (FileKind::Other, None, None),
        };
        let file = match jpeg {
            Some(jpeg) => Chosen::keep(engine, "photo.jpg", kind, Cursor::new(jpeg)).await?,
            None => {
                let name = self.name.clone();
                let from = gio::spawn_blocking(move || self.open()).await;
                let from = from.ok().and_then(Result::ok).ok_or(UNREADABLE)?;
                Chosen::keep(engine, &name, kind, from).await?
            }
        };
        Ok(Ready { file, thumbnail, unreadable })
    }
}
