//! Un téléphone pour les essais du site : il a un compte, et lit les QR codes qu'on lui
//! montre. `phone <serveur> <nom> <mot de passe>` dit son ID, puis attend sur chaque
//! ligne une image grise : `<largeur> <hauteur> <fichier>`.

use std::{
    error::Error,
    fs,
    io::{BufRead, stdin},
    sync::Arc,
};

use messagerie_app::{
    CallAct, CallNow, Engine, Failure, Listener, News, Outgoing, Posted, new_device_name, scan,
};

struct Screen;

impl Listener for Screen {
    fn news(&self, _: News) {}
    fn leaving(&self, _: Vec<Outgoing>, _: Option<Posted>) {}
    fn progress(&self, _: String, _: f32) {}
    fn call(&self, _: Option<CallNow>) {}
    fn act(&self, _: CallAct) {}
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let mut argument = || arguments.next().ok_or("phone <serveur> <nom> <mot de passe>");
    let (server, name, password) = (argument()?, argument()?, argument()?);
    let dir = tempfile::tempdir()?;
    let path = dir.path().to_string_lossy().into_owned();
    let key = rand::random::<[u8; 32]>().to_vec();
    let phone = Engine::open(path, key, server, "Téléphone".into(), Arc::new(Screen)).await?;
    println!("{}", phone.register(name, password.clone()).await?.id);

    for line in stdin().lock().lines() {
        let line = line?;
        let mut parts = line.splitn(3, ' ');
        let mut part = || parts.next().ok_or("<largeur> <hauteur> <fichier>");
        let (width, height) = (part()?.parse()?, part()?.parse()?);
        let Some(code) = scan(fs::read(part()?)?, width, height, width) else {
            println!("rien");
            continue;
        };
        let shown = new_device_name(code.clone()).unwrap_or_default();
        match phone.welcome(code, password.clone()).await {
            Ok(()) => println!("accueilli : {shown}"),
            Err(Failure::Refused { code }) => println!("refusé : {code}"),
        }
    }
    Ok(())
}
