//! Un ordinateur neuf, avec son écran, et l'app dessus.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

use serde_json::{Value, json};
use tempfile::TempDir;

const APP: &str = env!("CARGO_BIN_EXE_messagerie");
/// Personne n'y répond.
const NOWHERE: &str = "http://127.0.0.1:9";

pub struct Desk {
    screen: Child,
    orders: Option<ChildStdin>,
    answers: BufReader<ChildStdout>,
    /// Ce que l'app garde.
    pub dir: TempDir,
}

impl Desk {
    pub fn new() -> Self {
        Self::with(TempDir::new().unwrap(), NOWHERE)
    }

    pub fn with(dir: TempDir, server: &str) -> Self {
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
        let mut desk = Self { screen, orders, answers, dir };
        let command = desk.command();
        desk.ask("launch", &command);
        desk
    }

    fn command(&self) -> Vec<String> {
        let data = format!("XDG_DATA_HOME={}", self.dir.path().display());
        ["env", &data, APP].map(str::to_owned).to_vec()
    }

    /// Là où l'app range ses données.
    pub fn data(dir: &Path) -> PathBuf {
        dir.join("messagerie")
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

    pub fn has(&mut self, text: &str) -> bool {
        self.ask("has", &[text]) == true
    }

    pub fn click(&mut self, text: &str) {
        self.ask("click", &[text]);
    }

    pub fn focused(&mut self, text: &str) {
        self.ask("focused", &[text]);
    }

    /// Lance l'app une deuxième fois. Rend la main quand ce programme-là s'arrête.
    pub fn launch_again(&mut self) {
        let command = self.command();
        assert_eq!(self.ask("relaunch", &command), 0);
    }

    pub fn windows(&mut self) -> u64 {
        self.ask("windows", &[""; 0]).as_u64().unwrap()
    }

    /// Une image à regarder, dans `target/desk`.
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
