//! La clé qui chiffre les données de l'app. Le trousseau du système la garde : copier les
//! fichiers de l'app sur un autre ordinateur ne sert à rien.

use std::{
    collections::HashMap,
    fs::{self, DirBuilder, OpenOptions},
    io::{self, ErrorKind, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::PathBuf,
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use gtk::glib;
use libsecret::{
    COLLECTION_DEFAULT, Schema, SchemaAttributeType, SchemaFlags, SearchFlags,
    password_clear_future, password_lookup_future, password_search_future, password_store_future,
};
use rand::{RngCore, rngs::OsRng};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

const KEY_LENGTH: usize = 32;
/// Le nom de la base du moteur, et le début de celui de ses fichiers voisins.
const DATA: &str = "messagerie.db";
const KEY: &str = "key";
/// L'empreinte de la clé de ces données. Elle ne dit rien de la clé.
const PRINT: &str = "key-print";
/// Ce qui distingue notre clé dans le trousseau.
const ATTRIBUTE: &str = "app";
/// Ce que montrent les outils du système qui listent le trousseau.
const LABEL: &str = "Clé de Messagerie";

type Key = Zeroizing<Vec<u8>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Des données sont là, mais pas leur clé.
    Unreadable,
    /// Le trousseau est fermé, ou le disque ne répond pas.
    Closed,
}

pub struct Vault {
    dir: PathBuf,
    /// Le nom de l'app dans le trousseau. Absent : la clé est un fichier.
    keyring: Option<&'static str>,
}

impl Vault {
    pub fn new(dir: PathBuf, keyring: Option<&'static str>) -> Self {
        Self { dir, keyring }
    }

    /// Rend la clé, ou en fait une s'il n'y a rien à perdre. Une clé introuvable alors que des
    /// données existent, c'est peut-être passager : en faire une autre perdrait tout.
    pub async fn key(&self) -> Result<Key, Refusal> {
        let is_empty = match fs::symlink_metadata(self.dir.join(DATA)) {
            Ok(_) => false,
            Err(error) if error.kind() == ErrorKind::NotFound => true,
            Err(_) => return Err(Refusal::Closed),
        };
        if is_empty {
            return self.begin().await;
        }
        let kept = match self.in_file() {
            Ok(None) => self.in_keyring().await,
            // Le trousseau de cet ordinateur n'en voulait pas.
            kept => kept,
        };
        match kept {
            Ok(Some(key)) if self.opens(&key) => Ok(key),
            Ok(_) => Err(Refusal::Unreadable),
            Err(_) => Err(Refusal::Closed),
        }
    }

    /// Aucune donnée ici. Leur disque n'est peut-être pas branché : une clé déjà dans le
    /// trousseau est peut-être la leur, et resservira.
    async fn begin(&self) -> Result<Key, Refusal> {
        match self.in_keyring().await {
            Ok(Some(key)) if key.len() == KEY_LENGTH => {
                self.prepare(&key).map_err(|_| Refusal::Closed)?;
                Ok(key)
            }
            Ok(_) => self.renew(true).await.map_err(|_| Refusal::Closed),
            Err(Shut::Closed) => Err(Refusal::Closed),
            // Muet : on n'y range rien, pour ne rien y remplacer.
            Err(Shut::Silent) => self.renew(false).await.map_err(|_| Refusal::Closed),
        }
    }

    /// Efface les données de l'app et leur clé.
    pub async fn forget(&self) -> io::Result<()> {
        for one in fs::read_dir(&self.dir)? {
            let one = one?;
            if one.file_name().to_string_lossy().starts_with(DATA) {
                fs::remove_file(one.path())?;
            }
        }
        absent_or(fs::remove_file(self.dir.join(KEY)))?;
        if let Some(name) = self.keyring {
            // Restée là, elle resservira.
            let _ = password_clear_future(Some(&schema()), attributes(name)).await;
        }
        Ok(())
    }

    fn in_file(&self) -> Result<Option<Key>, Shut> {
        match fs::read(self.dir.join(KEY)) {
            Ok(key) => Ok(Some(key.into())),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(_) => Err(Shut::Silent),
        }
    }

    /// `false` : c'est la clé d'autres données. Le moteur les croirait vides, et les
    /// remplacerait.
    fn opens(&self, key: &Key) -> bool {
        fs::read(self.dir.join(PRINT)).is_ok_and(|kept| kept == *Sha256::digest(key))
    }

    /// Fermé, le trousseau demande lui-même son mot de passe.
    async fn in_keyring(&self) -> Result<Option<Key>, Shut> {
        let Some(name) = self.keyring else { return Ok(None) };
        let schema = schema();
        if let Some(key) = password_lookup_future(Some(&schema), attributes(name)).await? {
            return Ok(Some(URL_SAFE_NO_PAD.decode(key.as_bytes()).unwrap_or_default().into()));
        }
        let all = password_search_future(Some(&schema), attributes(name), SearchFlags::ALL);
        // La personne n'a pas voulu l'ouvrir.
        if all.await?.is_empty() { Ok(None) } else { Err(Shut::Closed) }
    }

    /// Le dossier prêt pour des données chiffrées avec cette clé.
    fn prepare(&self, key: &Key) -> io::Result<()> {
        DirBuilder::new().recursive(true).mode(0o700).create(&self.dir)?;
        self.write(PRINT, &Sha256::digest(key))?;
        absent_or(fs::remove_file(self.dir.join(KEY)))
    }

    async fn renew(&self, entrusted: bool) -> io::Result<Key> {
        let mut key = Zeroizing::new(vec![0; KEY_LENGTH]);
        OsRng.fill_bytes(&mut key);
        self.prepare(&key)?;
        if !(entrusted && self.entrust(&key).await) {
            self.write(KEY, &key)?;
        }
        Ok(key)
    }

    /// `false` si le trousseau n'en veut pas, ou ne la rend pas.
    async fn entrust(&self, key: &Key) -> bool {
        let Some(name) = self.keyring else { return false };
        let text = Zeroizing::new(URL_SAFE_NO_PAD.encode(key));
        let (schema, collection) = (schema(), Some(COLLECTION_DEFAULT.as_str()));
        let stored =
            password_store_future(Some(&schema), attributes(name), collection, LABEL, &text);
        stored.await.is_ok() && matches!(self.in_keyring().await, Ok(Some(kept)) if kept == *key)
    }

    /// En deux temps : une coupure ne laisse jamais une moitié de clé.
    fn write(&self, name: &str, content: &[u8]) -> io::Result<()> {
        let (file, draft) = (self.dir.join(name), self.dir.join(format!("{name}.new")));
        absent_or(fs::remove_file(&draft))?;
        let mut kept = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&draft)?;
        kept.write_all(content)?;
        kept.sync_all()?;
        fs::rename(&draft, file)?;
        fs::File::open(&self.dir)?.sync_all()
    }
}

enum Shut {
    /// La clé est là, dans un trousseau que la personne n'a pas ouvert.
    Closed,
    /// Le trousseau ne répond pas, ou le disque ne se laisse pas lire.
    Silent,
}

impl From<glib::Error> for Shut {
    fn from(_: glib::Error) -> Self {
        Self::Silent
    }
}

fn schema() -> Schema {
    let attributes = HashMap::from([(ATTRIBUTE, SchemaAttributeType::String)]);
    Schema::new("fr.arthurp.messagerie", SchemaFlags::NONE, attributes)
}

fn attributes(name: &str) -> HashMap<&str, &str> {
    HashMap::from([(ATTRIBUTE, name)])
}

fn absent_or(done: io::Result<()>) -> io::Result<()> {
    done.or_else(|error| if error.kind() == ErrorKind::NotFound { Ok(()) } else { Err(error) })
}
