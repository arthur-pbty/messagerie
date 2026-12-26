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
        let asked = "standard::type,standard::display-name";
        let flags = gio::FileQueryInfoFlags::NONE;
        let info = file.query_info_future(asked, flags, glib::Priority::DEFAULT).await;
        match info.map(|info| (info.file_type(), info.display_name())) {
            Ok((gio::FileType::Regular, name)) => {
                lot.files.push(Given { name: name.to_string(), source: Source::File(file) });
            }
            Ok((gio::FileType::Directory, _)) => lot.folder = true,
            _ => lot.unreadable = true,
        }
    }
    lot
}

impl Given {
    /// Une image copiée d'un autre programme.
    pub async fn pasted(image: gdk::Texture) -> Option<Self> {
        let bytes = gio::spawn_blocking(move || image.save_to_png_bytes()).await.ok()?;
        Some(Self { name: "image.png".to_owned(), source: Source::Bytes(bytes.as_ref().into()) })
    }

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
        let mut photo = Vec::new();
        self.open()?.take(HEAVIEST + 1).read_to_end(&mut photo)?;
        Ok(images::lighten(&photo))
    }

    /// L'allège s'il le faut, et le confie au moteur. `as_is` : sans l'alléger, ni en retirer le
    /// lieu. L'erreur est un code.
    pub async fn prepare(self, engine: Arc<Engine>, as_is: bool) -> Result<Ready, String> {
        let is_picture = !as_is && files::is_picture(&self.name);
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
                let from = self.open().map_err(|_| UNREADABLE)?;
                Chosen::keep(engine, &self.name, kind, from).await?
            }
        };
        Ok(Ready { file, thumbnail, unreadable })
    }
}
