//! Un ordinateur neuf, avec son écran, et l'app dessus.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

use gtk::prelude::FileExt;
use messagerie_linux::words;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::support::PASSWORD;

const APP: &str = env!("CARGO_BIN_EXE_messagerie");
/// Personne n'y répond.
const NOWHERE: &str = "http://127.0.0.1:9";

pub struct Desk {
    screen: Child,
    orders: Option<ChildStdin>,
    answers: BufReader<ChildStdout>,
    pub settings: Vec<String>,
    /// Ce que l'app garde.
    pub dir: TempDir,
}

impl Desk {
    pub fn new() -> Self {
        Self::with(TempDir::new().unwrap(), NOWHERE)
    }

    pub fn with(dir: TempDir, server: &str) -> Self {
        Self::set(dir, server, &[])
    }

    /// `settings` : ce que la personne a choisi pour son bureau.
    pub fn set(dir: TempDir, server: &str, settings: &[&str]) -> Self {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut screen = Command::new(here.join("run.sh"))
            .args(["1000x700", "python3"])
            .arg(here.join("tests/desk/desk.py"))
            .env("MESSAGERIE_SERVER", server)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let orders = screen.stdin.take();
        let answers = BufReader::new(screen.stdout.take().unwrap());
        let settings = settings.iter().map(ToString::to_string).collect();
        let mut desk = Self { screen, orders, answers, settings, dir };
        let command = desk.command();
        desk.ask("launch", &command);
        desk
    }

    fn command(&self) -> Vec<String> {
        let data = format!("XDG_DATA_HOME={}", self.dir.path().display());
        let settings = self.settings.iter().map(String::as_str);
        let all = ["env", &data].into_iter().chain(settings).chain([APP]);
        all.map(str::to_owned).collect()
    }

    /// Là où l'app range ses données.
    pub fn data(dir: &Path) -> PathBuf {
        dir.join("messagerie-essai")
    }

    fn ask(&mut self, act: &str, given: &[impl AsRef<str>]) -> Value {
        let given: Vec<_> = given.iter().map(AsRef::as_ref).collect();
        let orders = self.orders.as_mut().unwrap();
        writeln!(orders, "{}", json!({ "act": act, "given": given })).unwrap();
        let mut line = String::new();
        self.answers.read_line(&mut line).unwrap();
        let answer: Value =
            serde_json::from_str(&line).unwrap_or_else(|_| panic!("{act} : {line}"));
        if let Some(error) = answer.get("error") {
            self.picture("echec");
            panic!("{act} {given:?} : {error}");
        }
        answer["ok"].clone()
    }

    pub fn see(&mut self, text: &str) {
        self.ask("see", &[text]);
    }

    /// Pour un gros fichier, que l'app d'essai prépare lentement.
    pub fn wait(&mut self, text: &str) {
        self.ask("wait", &[text]);
    }

    /// Attend que cette case ou ce choix soit coché.
    pub fn ticked(&mut self, choice: &str) {
        self.ask("ticked", &[choice]);
    }

    /// Gauche, haut, droite et bas de ce texte, dans la fenêtre.
    pub fn place(&mut self, text: &str) -> [i64; 4] {
        let told = self.ask("place", &[text]);
        let [x, y, width, height] = [0, 1, 2, 3].map(|at| told[at].as_i64().unwrap());
        [x, y, x + width, y + height]
    }

    /// Met la souris dessus.
    pub fn over(&mut self, text: &str) {
        self.ask("over", &[text]);
    }

    pub fn right_click(&mut self, text: &str) {
        self.ask("right_click", &[text]);
    }

    pub fn has(&mut self, text: &str) -> bool {
        self.ask("has", &[text]) == true
    }

    pub fn click(&mut self, text: &str) {
        self.ask("click", &[text]);
    }

    pub fn focused(&mut self, text: &str) {
        self.ask("focused", &[text]);
    }

    /// Écrit à la suite de ce qui est déjà dans ce champ.
    pub fn write(&mut self, field: &str, text: &str) {
        self.ask("write", &[field, text]);
    }

    pub fn tick(&mut self, choice: &str) {
        self.ask("tick", &[choice]);
    }

    pub fn held(&mut self) -> String {
        self.ask("held", &[""; 0]).as_str().unwrap_or_default().to_owned()
    }

    /// Y va avec la touche Tab.
    pub fn reach(&mut self, what: &str) {
        self.ask("reach", &[what]);
    }

    /// Le nom d'une touche, comme `Return` ou `Escape`.
    pub fn press(&mut self, key: &str) {
        self.ask("press", &["-k", key]);
    }

    pub fn press_back_tab(&mut self) {
        self.ask("press", &["-M", "shift", "-k", "ISO_Left_Tab", "-m", "shift"]);
    }

    pub fn type_in(&mut self, text: &str) {
        self.ask("press", &[text]);
    }

    /// Passe à la ligne sans envoyer.
    pub fn new_line(&mut self) {
        self.ask("press", &["-M", "shift", "-k", "Return", "-m", "shift"]);
    }

    pub fn select_all(&mut self) {
        self.ask("press", &["-M", "ctrl", "a", "-m", "ctrl"]);
    }

    pub fn gone(&mut self, text: &str) {
        self.ask("gone", &[text]);
    }

    pub fn is_able(&mut self, button: &str) -> bool {
        self.ask("able", &[button]) == true
    }

    pub fn texts(&mut self) -> Vec<String> {
        serde_json::from_value(self.ask("texts", &[""; 0])).unwrap()
    }

    /// Le nom entier de la première ligne qui commence ainsi.
    pub fn begins(&mut self, start: &str) -> String {
        self.ask("begins", &[start]).as_str().unwrap().to_owned()
    }

    /// Ouvre la ligne qui commence ainsi, dans la liste.
    pub fn open_line(&mut self, start: &str) {
        self.ask("open_line", &[start]);
    }

    /// Attend que ce texte soit en entier dans la fenêtre.
    pub fn inside(&mut self, text: &str) {
        self.ask("inside", &[text]);
    }

    /// Attend que ce champ contienne ceci.
    pub fn holds(&mut self, field: &str, text: &str) {
        self.ask("value", &[field, text]);
    }

    /// Attend que ce champ contienne quelque chose.
    pub fn read(&mut self, field: &str) -> String {
        self.ask("read", &[field]).as_str().unwrap().to_owned()
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.ask("resize", &[format!("{width}x{height}")]);
    }

    /// Un autre bureau devant : l'app n'est plus regardée.
    pub fn look_away(&mut self) {
        self.ask("sway", &["workspace 2"]);
    }

    pub fn look_back(&mut self) {
        self.ask("sway", &["workspace 1"]);
    }

    pub fn copied(&mut self) -> String {
        self.ask("copied", &[""; 0]).as_str().unwrap().to_owned()
    }

    /// Ferme la fenêtre, et attend que l'app ait fini.
    pub fn close(&mut self) {
        assert_eq!(self.ask("close", &[""; 0]), 0);
    }

    /// Ferme la fenêtre, sans attendre que l'app ait fini.
    pub fn leave(&mut self) {
        self.ask("leave", &[""; 0]);
    }

    /// Choisit le début de ce texte.
    pub fn choose(&mut self, text: &str, length: usize) {
        self.ask("choose", &[text, &length.to_string()]);
    }

    /// Le morceau de code le plus à droite, et où il s'arrête.
    pub fn widest_of_five(&mut self) -> (String, i64) {
        let parts = self.texts().into_iter().filter(|one| one.len() == 4 || one.len() == 5);
        let parts: Vec<_> = parts
            .filter(|one| one.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()))
            .collect();
        let ends = parts.into_iter().map(|one| {
            let place: [i64; 4] = serde_json::from_value(self.ask("place", &[&one])).unwrap();
            (one, place[0] + place[2])
        });
        ends.max_by_key(|(_, end)| *end).unwrap()
    }

    /// L'ordinateur sort de veille.
    pub fn wake(&mut self) {
        self.ask("wake", &[""; 0]);
    }

    /// Ouvre le menu de ce message.
    pub fn menu(&mut self, message: &str) {
        self.ask("menu", &[message]);
    }

    /// Ouvre le menu de ce message, et y choisit ceci.
    pub fn act(&mut self, message: &str, what: &str) {
        self.menu(message);
        self.answer(what);
    }

    /// Clique sur le dernier bouton de ce nom : celui de la question ou du menu, devant.
    pub fn answer(&mut self, name: &str) {
        self.ask("answer", &[name]);
    }

    pub fn press_shift_f10(&mut self) {
        self.ask("press", &["-M", "shift", "-k", "F10", "-m", "shift"]);
    }

    /// Le temps qu'un mouvement que rien n'annonce soit fini.
    pub fn pause(&mut self, milliseconds: u64) {
        std::thread::sleep(std::time::Duration::from_millis(milliseconds));
    }

    /// Joint ce fichier, choisi dans la fenêtre du système. `what` : l'entrée du menu.
    pub fn attach(&mut self, what: &str, file: &Path) {
        self.click(words::ATTACH);
        self.answer(what);
        self.ask("pick", &[file.to_str().unwrap()]);
    }

    /// Colle ceci dans le message, copié d'un autre programme.
    pub fn paste(&mut self, kind: &str, what: &[u8]) {
        let copied = self.dir.path().join("copie");
        fs::write(&copied, what).unwrap();
        self.ask("clip", &[kind, copied.to_str().unwrap()]);
        self.paste_again();
    }

    pub fn paste_again(&mut self) {
        self.write(words::WRITE, "");
        self.ask("press", &["-M", "ctrl", "v", "-m", "ctrl"]);
    }

    /// Colle des fichiers copiés dans le gestionnaire de fichiers.
    pub fn paste_files(&mut self, files: &[&Path]) {
        let all: Vec<_> = files.iter().map(|one| gtk::gio::File::for_path(one).uri()).collect();
        self.paste("text/uri-list", (all.join("\r\n") + "\r\n").as_bytes());
    }

    /// Fait glisser ce fichier d'une autre fenêtre. `over` : pendant qu'il est au-dessus.
    pub fn drag(&mut self, file: &Path, over: impl FnOnce(&mut Self)) {
        self.ask("drag", &[file.to_str().unwrap()]);
        over(self);
        self.ask("drop", &[""; 0]);
    }

    /// Attend que ce bouton ou cette image ait cette couleur, à cette place, de 0 à 1.
    pub fn colored(&mut self, name: &str, x: f64, y: f64, wanted: [u8; 4]) {
        let [red, green, blue, _] = wanted.map(|one| one.to_string());
        self.ask("colored", &[name, &x.to_string(), &y.to_string(), &red, &green, &blue]);
    }

    /// Attend cette couleur, en ce point de l'écran.
    pub fn pixel(&mut self, x: i64, y: i64, wanted: [u8; 3]) {
        let told = [x, y].into_iter().chain(wanted.map(i64::from)).map(|one| one.to_string());
        self.ask("pixel", &told.collect::<Vec<_>>());
    }

    /// Attend ce fichier dans les téléchargements. Rend son contenu et ses droits.
    pub fn downloaded(&mut self, name: &str) -> (Vec<u8>, u64) {
        let copy = self.dir.path().join("telecharge");
        let mode = self.ask("downloaded", &[name, copy.to_str().unwrap()]).as_u64().unwrap();
        (fs::read(copy).unwrap(), mode)
    }

    /// Attend ce texte, autant de fois.
    pub fn count(&mut self, text: &str, times: usize) {
        self.ask("count", &[text, &times.to_string()]);
    }

    pub fn copy(&mut self) {
        self.ask("press", &["-M", "ctrl", "c", "-m", "ctrl"]);
    }

    pub fn press_alt_left(&mut self) {
        self.ask("press", &["-M", "alt", "-k", "Left", "-m", "alt"]);
    }

    pub fn kill(&mut self) {
        self.ask("kill", &[""; 0]);
    }

    pub fn open(&mut self) {
        let command = self.command();
        self.ask("launch", &command);
    }

    /// Crée un compte et note son code. Rend son ID.
    pub fn sign_up(&mut self, name: &str) -> String {
        self.click(words::WELCOME_SIGN_UP);
        self.write(words::SIGN_UP_NAME, name);
        self.write(words::PASSWORD, PASSWORD);
        self.press("Return");
        self.see(words::SAVE_CODE_TITLE);
        let texts = self.texts();
        let id = texts.iter().find(|one| one.len() == 9 && one.as_bytes()[4] == b'-').unwrap();
        self.tick(words::SAVE_CODE_CONFIRM);
        self.click(words::NEXT);
        self.see(words::CONVERSATIONS);
        id.clone()
    }

    /// Lance l'app une deuxième fois. Rend la main quand ce programme-là s'arrête.
    pub fn launch_again(&mut self) {
        let command = self.command();
        assert_eq!(self.ask("relaunch", &command), 0);
    }

    /// Lance un autre programme que l'app d'essai, avec ses mots à lui.
    pub fn run(&mut self, program: &Path, with: &[&str]) {
        let command = self.other(program, with);
        self.ask("launch", &command);
    }

    /// Pareil, l'app étant déjà ouverte.
    pub fn again(&mut self, program: &Path, with: &[&str]) {
        let command = self.other(program, with);
        assert_eq!(self.ask("relaunch", &command), 0);
    }

    fn other(&self, program: &Path, with: &[&str]) -> Vec<String> {
        let mut command = self.command();
        command.pop();
        command.push(program.to_str().unwrap().to_owned());
        command.extend(with.iter().map(ToString::to_string));
        command
    }

    /// Comme à l'ouverture de la session.
    pub fn open_hidden(&mut self) {
        let mut command = self.command();
        command.push("--discret".into());
        self.ask("launch", &command);
    }

    pub fn launch_again_hidden(&mut self) {
        let mut command = self.command();
        command.push("--discret".into());
        assert_eq!(self.ask("relaunch", &command), 0);
    }

    /// Demande au bureau ce qu'il montre, ou y touche. Voir `bureau.py`.
    pub fn beside(&mut self, what: &str, which: &str) -> Value {
        self.ask("beside", &[what, which])
    }

    /// Attend ces notifications, et rien d'autre.
    pub fn notified(&mut self, wanted: &[[&str; 2]]) {
        self.ask("notified", &[json!(wanted).to_string()]);
    }

    pub fn stop_beside(&mut self) {
        self.ask("stop_beside", &[""; 0]);
    }

    pub fn start_beside(&mut self) {
        self.ask("start_beside", &[""; 0]);
    }

    /// Ferme la fenêtre : l'app reste ouverte.
    pub fn shut(&mut self) {
        self.ask("shut", &[""; 0]);
    }

    /// Attend que l'app se soit arrêtée d'elle-même, sans erreur.
    pub fn over_with(&mut self) {
        assert_eq!(self.ask("over_with", &[""; 0]), 0);
    }

    /// Le système demande à l'app de s'arrêter, et attend.
    pub fn terminate(&mut self) {
        assert_eq!(self.ask("terminate", &[""; 0]), 0);
    }

    /// Le dossier personnel de ce bureau.
    pub fn home(&mut self) -> String {
        self.ask("home", &[""; 0]).as_str().unwrap().to_owned()
    }

    pub fn windows(&mut self) -> u64 {
        self.ask("windows", &[""; 0]).as_u64().unwrap()
    }

    /// Le QR code à l'écran, comme le voit la caméra d'un téléphone.
    pub fn scan(&mut self) -> String {
        self.picture("scan");
        let seen = Path::new(env!("CARGO_TARGET_TMPDIR")).join("desk/scan.png");
        let seen = image::open(seen).unwrap().into_luma8();
        let (width, height) = seen.dimensions();
        messagerie_app::scan(seen.into_raw(), width, height, width).unwrap()
    }

    /// Une image à regarder, dans `target/tmp/desk`.
    pub fn picture(&mut self, name: &str) {
        let all = Path::new(env!("CARGO_TARGET_TMPDIR")).join("desk");
        fs::create_dir_all(&all).unwrap();
        let name = all.join(format!("{name}.png"));
        self.ask("picture", &[name.to_str().unwrap()]);
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        // Le bureau se ferme avec ses ordres.
        self.orders.take();
        let _ = self.screen.wait();
    }
}
