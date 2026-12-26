//! Là où l'app s'installe : le dossier de la personne, sans mot de passe ni droits
//! d'administrateur.

use std::{
    env,
    fs::{self, File, Permissions},
    io::{self, ErrorKind, Read},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use crate::words;

/// L'app s'ouvre sans se montrer.
pub const HIDDEN: &str = "--discret";
pub const VERSION: &str = "--version";
pub const UNINSTALL: &str = "--desinstaller";
/// L'app marche de là où elle est.
pub const ANYWHERE: &str = "--sans-installer";

/// Pour un programme qui dit sa version. Au-delà, il ne démarre pas.
const LONGEST_START: Duration = Duration::from_secs(10);

const ICON: &str = include_str!("../data/icon.svg");
const NAME: &str = "messagerie";

/// Donnée par `linux/publish.sh`.
pub fn version() -> u32 {
    let told = cfg!(debug_assertions).then(|| env::var("MESSAGERIE_VERSION").ok()).flatten();
    let told = told.as_deref().or(option_env!("MESSAGERIE_VERSION"));
    told.and_then(|one| one.parse().ok()).unwrap_or_default()
}

pub struct Place {
    /// Le nom de l'app, pour le bureau.
    id: &'static str,
    /// Rien que pour l'app.
    dir: PathBuf,
    home: PathBuf,
    entry: PathBuf,
    icon: PathBuf,
    autostart: PathBuf,
}

impl Place {
    /// `folder` : le nom de son dossier. `data` et `config` : ceux que donne le bureau.
    pub fn new(id: &'static str, folder: &str, home: &Path, data: &Path, config: &Path) -> Self {
        Self {
            id,
            dir: home.join(".local/lib").join(folder),
            home: home.to_owned(),
            entry: data.join(format!("applications/{id}.desktop")),
            icon: data.join(format!("icons/hicolor/scalable/apps/{id}.svg")),
            autostart: config.join(format!("autostart/{id}.desktop")),
        }
    }

    pub fn program(&self) -> PathBuf {
        self.dir.join(NAME)
    }

    /// Là où attend une nouvelle version, sur le même disque.
    pub fn newer(&self) -> PathBuf {
        self.dir.join("mise-a-jour").join(NAME)
    }

    /// La version installée, si elle démarre et qu'on la trouve dans le menu.
    pub fn installed(&self) -> Option<u32> {
        self.entry.exists().then(|| says(&self.program())).flatten()
    }

    /// `file` est à la personne, et ailleurs qu'à sa place : ni installé, ni posé par le système.
    pub fn is_downloaded(&self, file: &Path) -> bool {
        // Un essai lancé depuis le dossier du projet n'a pas à s'installer.
        #[cfg(debug_assertions)]
        if file.starts_with(Path::new(env!("CARGO_MANIFEST_DIR")).with_file_name("target")) {
            return false;
        }
        let owner = |path: &Path| fs::metadata(path).map(|about| about.uid()).ok();
        !self.is_installed(file) && owner(file).is_some() && owner(file) == owner(&self.home)
    }

    /// `file` est l'app installée.
    pub fn is_installed(&self, file: &Path) -> bool {
        // Le système donne le vrai chemin : le dossier personnel peut passer par un lien.
        let real = |path: &Path| fs::canonicalize(path).ok();
        let there = self.program();
        file == there || real(file).is_some_and(|file| Some(file) == real(&there))
    }

    /// L'app a pu changer de dossier. Ce que la personne a coupé dans son bureau le reste.
    pub fn keep_with_session(&self, program: &Path) -> io::Result<()> {
        let Ok(kept) = fs::read_to_string(&self.autostart) else { return Ok(()) };
        let mut lines = kept.lines().map(str::trim);
        let is_off = lines.any(|one| {
            one.eq_ignore_ascii_case("Hidden=true")
                || one.eq_ignore_ascii_case("X-GNOME-Autostart-enabled=false")
        });
        let line = format!("Exec={}", command(program, Some(HIDDEN))?);
        if is_off || kept.lines().any(|one| one == line) {
            return Ok(());
        }
        self.open_with_session(program, true)
    }

    /// Copie ce programme à sa place, d'un coup, et le met dans le menu.
    pub fn install(&self, from: &Path) -> io::Result<()> {
        let program = self.program();
        whole(&program, |to| {
            io::copy(&mut File::open(from)?, to)?;
            to.set_permissions(Permissions::from_mode(0o755))
        })?;
        write(&self.icon, ICON)?;
        write(&self.entry, &self.menu(&program)?)?;
        // Elle s'ouvrait avec la session, de là où elle était.
        if self.autostart.exists() {
            self.open_with_session(&program, true)?;
        }
        Ok(())
    }

    /// Met `newer` à la place de l'ancienne, si c'est bien celle-ci et qu'elle démarre.
    pub fn replace(&self, version: u32) -> io::Result<()> {
        let newer = self.newer();
        let done = fs::set_permissions(&newer, Permissions::from_mode(0o755)).and_then(|()| {
            if says(&newer) != Some(version) {
                return Err(ErrorKind::Unsupported.into());
            }
            fs::rename(&newer, self.program())
        });
        self.tidy();
        done
    }

    /// Ce qui reste d'une mise à jour.
    pub fn tidy(&self) {
        if let Some(dir) = self.newer().parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }

    /// Le programme en dernier : arrêté en route, tout peut se recommencer.
    pub fn remove(&self) -> io::Result<()> {
        self.tidy();
        for one in [&self.autostart, &self.entry, &self.icon, &self.program()] {
            absent_or(fs::remove_file(one))?;
        }
        absent_or(fs::remove_dir(&self.dir))
    }

    pub fn open_with_session(&self, program: &Path, on: bool) -> io::Result<()> {
        if !on {
            return absent_or(fs::remove_file(&self.autostart));
        }
        let (name, id, line) = (words::APP_NAME, self.id, command(program, Some(HIDDEN))?);
        write(
            &self.autostart,
            &format!(
                "[Desktop Entry]\nType=Application\nName={name}\nIcon={id}\nExec={line}\nTerminal=false\n"
            ),
        )
    }

    fn menu(&self, program: &Path) -> io::Result<String> {
        let (name, about, id) = (words::APP_NAME, words::APP_ABOUT, self.id);
        let (open, remove) = (command(program, None)?, command(program, Some(UNINSTALL))?);
        let uninstall = words::UNINSTALL_ACTION;
        Ok(format!(
            "[Desktop Entry]\nType=Application\nName={name}\nComment={about}\nExec={open}\n\
             Icon={id}\nTerminal=false\nCategories=Network;InstantMessaging;\n\
             StartupNotify=true\nStartupWMClass={id}\nActions=desinstaller;\n\n\
             [Desktop Action desinstaller]\nName={uninstall}\nExec={remove}\n"
        ))
    }
}

/// La version que dit ce programme. `None` : il ne démarre pas ici.
fn says(program: &Path) -> Option<u32> {
    let mut asked = Command::new(program)
        .arg(VERSION)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    let ended = loop {
        match asked.try_wait() {
            Ok(Some(ended)) => break ended,
            Ok(None) if start.elapsed() < LONGEST_START => thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = asked.kill();
                let _ = asked.wait();
                return None;
            }
        }
    };
    let mut said = [0; 32];
    let length = asked.stdout.take()?.read(&mut said).ok()?;
    ended.success().then(|| str::from_utf8(&said[..length]).ok()?.trim().parse().ok()).flatten()
}

fn write(to: &Path, text: &str) -> io::Result<()> {
    whole(to, |file| io::copy(&mut text.as_bytes(), file).map(drop))
}

/// Écrit ce fichier d'un coup : entier, ou pas du tout.
fn whole(to: &Path, fill: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let folder = to.parent().ok_or(ErrorKind::NotFound)?;
    fs::create_dir_all(folder)?;
    let partial = to.with_extension("partiel");
    let done = File::create(&partial)
        .and_then(|mut file| {
            fill(&mut file)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&partial, to));
    if done.is_err() {
        let _ = fs::remove_file(&partial);
    }
    done
}

fn absent_or(done: io::Result<()>) -> io::Result<()> {
    match done {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Une ligne `Exec`, où certains signes ont un autre sens.
pub fn command(program: &Path, argument: Option<&str>) -> io::Result<String> {
    let program = program.to_str().ok_or(ErrorKind::InvalidData)?;
    if program.contains(char::is_control) {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut line = String::from("\"");
    for one in program.chars() {
        match one {
            // Une fois pour la ligne, une fois pour le fichier.
            '\\' => line.push_str("\\\\\\\\"),
            '"' | '`' | '$' => line.extend(["\\\\", one.encode_utf8(&mut [0; 4])]),
            '%' => line.push_str("%%"),
            _ => line.push(one),
        }
    }
    line.push('"');
    if let Some(argument) = argument {
        line.extend([" ", argument]);
    }
    Ok(line)
}
