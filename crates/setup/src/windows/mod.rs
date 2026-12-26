//! L'installateur, vu par la personne.
//!
//! Sans rien, il installe l'app ou la met à jour, après l'avoir demandé.
//! `--maj` : l'app l'a téléchargé et la personne a déjà dit oui.
//! `--desinstaller` : lancé par « Applications installées ».
//! `--reprendre` : après une coupure en plein remplacement, à l'ouverture de Windows.

mod dialog;
mod system;

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
    thread::sleep,
    time::{Duration, Instant},
};

use messagerie_setup::{Broken, Pack, recover, replace};

use dialog::{Ask, Progress};

const NAME: &str = "Messagerie";
const APP: &str = "Messagerie.exe";
const REMOVER: &str = "desinstaller.exe";
/// L'app finit ses envois avant de se fermer.
const LONGEST_CLOSING: Duration = Duration::from_secs(25);
/// Un antivirus relit parfois ce qui vient d'arriver.
const LONGEST_SWAP: Duration = Duration::from_secs(10);
/// Ce qu'il faut de plus que l'app elle-même.
const ROOM: u64 = 20 << 20;
const YES: i32 = 100;

enum Trouble {
    /// Le nombre de Mo qui manquent.
    NoRoom(u64),
    Damaged,
    StillOpen,
    Held,
    Stopped,
    Other(io::Error),
}

impl From<io::Error> for Trouble {
    fn from(error: io::Error) -> Self {
        // 112 et 39 : le disque est plein. 5, 32 et 33 : un autre programme tient un fichier.
        match error.raw_os_error() {
            Some(112 | 39) => Self::NoRoom(0),
            Some(5 | 32 | 33) => Self::Held,
            _ => Self::Other(error),
        }
    }
}

impl From<Broken> for Trouble {
    fn from(broken: Broken) -> Self {
        match broken {
            Broken::Empty | Broken::Damaged => Self::Damaged,
            Broken::Stopped => Self::Stopped,
            Broken::Disk(error) => error.into(),
        }
    }
}

impl Trouble {
    fn said(&self) -> String {
        match self {
            Self::NoRoom(0) => {
                "Il n'y a pas assez de place sur ton disque. Libères-en, puis réessaie.".into()
            }
            Self::NoRoom(missing) => format!(
                "Il n'y a pas assez de place sur ton disque. Libère {missing} Mo, puis réessaie."
            ),
            Self::Damaged => {
                "Le fichier téléchargé est incomplet. Télécharge-le à nouveau.".into()
            }
            Self::StillOpen => {
                "Messagerie est encore ouverte. Finis ton appel s'il y en a un, quitte-la, puis réessaie."
                    .into()
            }
            Self::Held => {
                "Un autre programme bloque les fichiers de l'app, peut-être ton antivirus. Attends un peu, puis réessaie."
                    .into()
            }
            Self::Stopped => String::new(),
            Self::Other(error) => format!("Windows répond : {error}"),
        }
    }
}

/// Où tout se trouve, pour cette personne seulement.
struct Place {
    /// L'app.
    app: PathBuf,
    /// La nouvelle, pendant qu'elle se déplie.
    new: PathBuf,
    /// L'ancienne, le temps du remplacement.
    old: PathBuf,
    shortcut: PathBuf,
    /// Les messages et les clés, que l'app range elle-même.
    data: PathBuf,
    /// Dedans, l'installateur que l'app a téléchargé.
    update: PathBuf,
}

impl Place {
    fn find() -> io::Result<Self> {
        let programs = system::programs()?;
        let data = system::local()?.join(NAME);
        Ok(Self {
            app: programs.join(NAME),
            new: programs.join("Messagerie.nouveau"),
            old: programs.join("Messagerie.ancien"),
            shortcut: system::start_menu()?.join("Messagerie.lnk"),
            update: data.join("mise-a-jour"),
            data,
        })
    }
}

pub fn run() {
    system::settle();
    let asked = env::args().nth(1).unwrap_or_default();
    let Some(_alone) = system::alone("Messagerie.installateur") else {
        return dialog::tell("L'installation est déjà en cours", "Une autre fenêtre s'en occupe.");
    };
    let (place, own) = match (Place::find(), env::current_exe()) {
        (Ok(place), Ok(own)) => (place, own),
        (Err(error), _) | (_, Err(error)) => return failed(&error.into()),
    };
    match asked.as_str() {
        "--reprendre" => {
            let _ = recover(&place.app, &place.old);
        }
        // Lancé à la main depuis le dossier de l'app, il ne peut vouloir dire que cela.
        "--desinstaller" => remove(&place, &own),
        _ if own.parent() == Some(&place.app) => remove(&place, &own),
        _ => install(&place, &own, asked == "--maj"),
    }
}

fn failed(trouble: &Trouble) {
    dialog::tell("Messagerie n'a pas pu s'installer", &trouble.said());
}

fn install(place: &Place, own: &Path, agreed: bool) {
    let mut pack = match Pack::open(own) {
        Ok(pack) => pack,
        Err(broken) => return failed(&broken.into()),
    };
    let there = system::installed().filter(|_| place.app.join(APP).exists());
    if !agreed && !wanted(&pack, there) {
        return;
    }
    let title = if there.is_some() {
        "Mise à jour de Messagerie…"
    } else {
        "Installation de Messagerie…"
    };
    loop {
        let done = dialog::progress(title, |progress| put(place, own, &mut pack, agreed, progress));
        match done {
            Ok(()) => break,
            Err(Trouble::Stopped) => {
                // L'app vient peut-être de se fermer pour rien.
                if agreed {
                    open(place);
                }
                return;
            }
            Err(trouble @ Trouble::Damaged) => return failed(&trouble),
            Err(trouble) => {
                let ask = Ask {
                    title: "Messagerie n'a pas pu s'installer",
                    text: &trouble.said(),
                    yes: "Réessayer",
                    no: "Fermer",
                    check: None,
                };
                if !ask.ask().0 {
                    // L'app d'avant est toujours là : autant la rouvrir.
                    if agreed {
                        open(place);
                    }
                    return;
                }
            }
        }
    }
    open(place);
}

fn open(place: &Place) {
    system::let_forward();
    let _ = Command::new(place.app.join(APP)).spawn();
}

/// Demande avant de toucher à quoi que ce soit.
fn wanted(pack: &Pack, there: Option<u32>) -> bool {
    let size = format!("Elle prend {} Mo.", pack.size.div_ceil(1 << 20));
    let (title, text, yes) = match there {
        Some(there) if there > pack.version => {
            dialog::tell(
                "Une version plus récente est déjà installée",
                "Il n'y a rien à faire : ouvre Messagerie depuis le menu Démarrer.",
            );
            return false;
        }
        Some(there) if there == pack.version => (
            "Réinstaller Messagerie ?",
            "Cette version est déjà installée. Tes messages ne bougent pas.".to_owned(),
            "Réinstaller",
        ),
        Some(_) => (
            "Mettre à jour Messagerie ?",
            "Tes messages ne bougent pas. Si l'app est ouverte, elle va se fermer, puis se rouvrir."
                .to_owned(),
            "Mettre à jour",
        ),
        None => (
            "Installer Messagerie sur cet ordinateur ?",
            format!("L'app s'installe pour toi seulement, sans mot de passe d'administrateur. {size}"),
            "Installer",
        ),
    };
    Ask { title, text: &text, yes, no: "Annuler", check: None }.ask().0
}

fn put(
    place: &Place,
    own: &Path,
    pack: &mut Pack,
    agreed: bool,
    progress: &Progress,
) -> Result<(), Trouble> {
    pack.check()?;
    recover(&place.app, &place.old)?;
    clear(&place.new)?;
    let programs = place.app.parent().unwrap_or(&place.app);
    fs::create_dir_all(programs)?;
    let missing = (pack.size + ROOM).saturating_sub(system::room(programs)?);
    if missing > 0 {
        return Err(Trouble::NoRoom(missing.div_ceil(1 << 20)));
    }
    let unfolded = pack
        .unfold(&place.new, |done| progress.tell(done))
        .and_then(|()| pack.bare(&place.new.join(REMOVER)))
        .map_err(Trouble::from)
        // L'ancienne reste ouverte jusqu'au dernier moment.
        .and_then(|()| close(place, progress))
        .and_then(|()| swap(place, own));
    if unfolded.is_err() {
        let _ = clear(&place.new);
    }
    unfolded?;
    system::register(&place.app, &place.app.join(APP), &place.app.join(REMOVER), pack)?;
    // Une mise à jour ne remet pas un raccourci que la personne a enlevé.
    if !agreed {
        system::shortcut(&place.shortcut, &place.app.join(APP))?;
    }
    Ok(())
}

fn clear(dir: &Path) -> io::Result<()> {
    if dir.exists() { fs::remove_dir_all(dir) } else { Ok(()) }
}

/// Un fichier reste parfois tenu un instant, par un antivirus ou un programme qui se ferme.
fn soon(work: impl Fn() -> io::Result<()>) -> io::Result<()> {
    let start = Instant::now();
    loop {
        match work() {
            Err(_) if start.elapsed() < LONGEST_SWAP => sleep(Duration::from_millis(200)),
            done => return done,
        }
    }
}

/// Demande à l'app de se fermer, et attend qu'elle ait fini ce qu'elle envoyait.
fn close(place: &Place, progress: &Progress) -> Result<(), Trouble> {
    let start = Instant::now();
    let mut told = false;
    while system::running(&place.app) {
        if !told {
            let _ = Command::new(place.app.join(APP)).arg("--quitter").spawn();
            told = true;
        }
        if start.elapsed() > LONGEST_CLOSING {
            return Err(Trouble::StillOpen);
        }
        if progress.is_stopped() {
            return Err(Trouble::Stopped);
        }
        sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn swap(place: &Place, own: &Path) -> Result<(), Trouble> {
    // Le courant coupé juste là, l'app d'avant reviendrait à l'ouverture de Windows.
    system::once(Some(own))?;
    let swapped = soon(|| replace(&place.new, &place.app, &place.old));
    // Ni l'une ni l'autre n'a pu y revenir : ce sera à l'ouverture de Windows.
    if place.app.exists() {
        system::once(None)?;
    }
    Ok(swapped?)
}

fn remove(place: &Place, own: &Path) {
    // Il ne peut pas effacer le dossier où il se trouve : il continue d'ailleurs.
    if own.starts_with(&place.app) {
        let elsewhere = env::temp_dir().join("messagerie-desinstaller.exe");
        let moved = fs::copy(own, &elsewhere)
            .and_then(|_| Command::new(&elsewhere).arg("--desinstaller").spawn());
        if let Err(error) = moved {
            dialog::tell("Messagerie n'a pas pu être désinstallée", &Trouble::from(error).said());
        }
        return;
    }
    let ask = Ask {
        title: "Désinstaller Messagerie de cet ordinateur ?",
        text: "Ton compte et tes amis restent. Tes messages aussi, si tu la réinstalles un jour.",
        yes: "Désinstaller",
        no: "Annuler",
        check: Some("Effacer aussi mes messages gardés sur cet ordinateur"),
    };
    let (true, erase) = ask.ask() else { return };
    let title = "Désinstallation de Messagerie…";
    match dialog::progress(title, |progress| take_away(place, erase, progress)) {
        Ok(()) => dialog::tell("Messagerie est désinstallée", ""),
        Err(Trouble::Stopped) => {}
        Err(trouble) => {
            dialog::tell("Messagerie n'a pas pu être désinstallée", &trouble.said());
        }
    }
}

/// Dans cet ordre, ce qui échoue peut se recommencer : le désinstallateur part en dernier.
fn take_away(place: &Place, erase: bool, progress: &Progress) -> Result<(), Trouble> {
    close(place, progress)?;
    if !progress.commit() {
        return Err(Trouble::Stopped);
    }
    // Ses notifications, et son ouverture avec Windows.
    if let Ok(mut app) = Command::new(place.app.join(APP)).arg("--oublier").spawn() {
        let start = Instant::now();
        while start.elapsed() < LONGEST_SWAP && matches!(app.try_wait(), Ok(None)) {
            sleep(Duration::from_millis(50));
        }
        let _ = app.kill();
    }
    soon(|| clear(if erase { &place.data } else { &place.update }))?;
    clear(&place.old)?;
    if place.app.exists() {
        soon(|| fs::rename(&place.app, &place.old))?;
    }
    system::unregister();
    let _ = fs::remove_file(&place.shortcut);
    let _ = clear(&place.new);
    let _ = soon(|| clear(&place.old));
    Ok(())
}
