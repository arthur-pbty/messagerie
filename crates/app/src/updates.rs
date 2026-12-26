//! La mise à jour des apps Windows et Linux, qui ne viennent d'aucun magasin.
//!
//! Le site l'annonce, et l'annonce est signée par la clé d'Arthur, qui n'est pas sur le
//! serveur : quelqu'un qui le piraterait ne pourrait pas remplacer l'app.

use std::{
    fs::{self, File},
    io::Write,
    path::Path,
    sync::Arc,
};

use aws_lc_rs::{
    digest::{Context, SHA256},
    signature::{RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey},
};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use messagerie_core::{Error, Method, Request, Transport};

use crate::{
    Engine, Failure,
    engine::finish,
    http::{Http, LONGEST_REQUEST},
};

/// La même clé signe toutes les apps : ce qui est signé dit pour laquelle.
const TITLE: &str =
    if cfg!(windows) { "Messagerie pour Windows" } else { "Messagerie pour Linux" };
const ANNOUNCE: &str =
    if cfg!(windows) { "/windows/annonce.txt" } else { "/linux/annonce.txt" };
/// Sous Windows, l'installateur. Sous Linux, le programme lui-même.
const APP: &str =
    if cfg!(windows) { "/windows/Messagerie-installer.exe" } else { "/linux/messagerie" };

/// Le nom de son téléchargement pour `Listener::progress`.
const FILE: &str = "mise-a-jour";

/// Une version plus récente, dont Arthur a signé l'empreinte.
#[derive(uniffi::Object)]
pub struct Update {
    version: u32,
    size: u64,
    print: String,
}

#[uniffi::export]
impl Update {
    pub fn version(&self) -> u32 {
        self.version
    }
}

impl Update {
    /// La signature, puis ce qui est signé : le titre, la version, la taille et l'empreinte
    /// du fichier, un par ligne.
    fn read(announced: &[u8], key: &[u8]) -> Option<Self> {
        let (signature, signed) = str::from_utf8(announced).ok()?.split_once('\n')?;
        let signature = BASE64_STANDARD.decode(signature).ok()?;
        UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, key)
            .verify(signed.as_bytes(), &signature)
            .ok()?;
        let lines: Vec<&str> = signed.lines().collect();
        let [TITLE, version, size, print] = lines[..] else { return None };
        Some(Self { version: version.parse().ok()?, size: size.parse().ok()?, print: print.into() })
    }
}

#[uniffi::export]
impl Engine {
    /// Ce que le site propose de plus récent que `installed`. `key` est la clé publique
    /// d'Arthur ; ce qu'une autre a signé ne compte pas.
    pub async fn update(&self, installed: u32, key: Vec<u8>) -> Option<Arc<Update>> {
        let http = self.0.aside(LONGEST_REQUEST);
        let path = ANNOUNCE.to_owned();
        let asked =
            Request { method: Method::Get, path, token: None, body: Vec::new(), binary: false };
        let work = async move { http.send(asked).await.map_err(|_| Error::Network) };
        let answer = finish(work).await.ok().filter(|answer| answer.status == 200)?;
        let update = Update::read(&answer.body, &key)?;
        (update.version > installed).then(|| Arc::new(update))
    }

    /// Télécharge le fichier annoncé. `to` n'existe qu'une fois entier et vérifié. L'avancée se
    /// dit à l'écran sous le nom « mise-a-jour ».
    pub async fn fetch_update(&self, update: Arc<Update>, to: String) -> Result<(), Failure> {
        let (http, listener) = (self.0.aside(LONGEST_REQUEST), self.0.listener.clone());
        let told = move |done| listener.progress(FILE.to_owned(), done);
        finish(async move { fetch(&http, &update, Path::new(&to), told).await }).await
    }
}

async fn fetch(http: &Http, update: &Update, to: &Path, told: impl Fn(f32)) -> Result<(), Error> {
    let dir = to.parent().ok_or(Error::Storage)?;
    fs::create_dir_all(dir).map_err(|_| Error::Storage)?;
    // Effacé tout seul si quoi que ce soit échoue.
    let partial = Partial(to.with_extension("partiel"));
    let mut file = File::create(&partial.0).map_err(|_| Error::Storage)?;
    let (mut print, mut left) = (Context::new(&SHA256), update.size);
    let mut percent = 0;
    told(0.0);
    http.stream(APP, |part| {
        left = left.checked_sub(part.len() as u64).ok_or(Error::InvalidFile)?;
        print.update(part);
        file.write_all(part).map_err(|_| Error::Storage)?;
        let now = (update.size - left) * 100 / update.size;
        if now > percent {
            percent = now;
            told(now as f32 / 100.0);
        }
        Ok(())
    })
    .await?;
    let print: String = print.finish().as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
    if left > 0 || print != update.print {
        return Err(Error::InvalidFile);
    }
    file.sync_all().map_err(|_| Error::Storage)?;
    drop(file);
    fs::rename(&partial.0, to).map_err(|_| Error::Storage)
}

struct Partial(std::path::PathBuf);

impl Drop for Partial {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
