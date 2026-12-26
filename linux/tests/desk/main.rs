//! Le vrai programme, dans un bureau à part. Voir `linux/run.sh`.
#![allow(clippy::unwrap_used, reason = "un essai qui échoue ici doit le dire")]

mod account;
mod actions;
mod alerts;
mod arrival;
mod comfort;
mod desk;
mod files;
mod friends;
mod install;
mod messages;
mod opening;
#[path = "../pictures/mod.rs"]
mod pictures;
#[path = "../../../crates/app/tests/support/mod.rs"]
mod support;

use std::{
    sync::LazyLock,
    thread,
    time::{Duration, Instant},
};

use messagerie_app::Message;
use messagerie_linux::words;
use support::{Phone, Server};
use tempfile::TempDir;
use tokio::runtime::Runtime;

static SERVERS: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().unwrap());

/// Un serveur neuf, et un ordinateur neuf devant.
fn alone() -> (Server, desk::Desk) {
    let server = SERVERS.block_on(Server::start());
    let desk = desk::Desk::with(TempDir::new().unwrap(), &server.url());
    (server, desk)
}

/// Attend que ce soit vrai, ailleurs que sur cet écran.
fn eventually(what: &str, is_so: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !is_so() {
        assert!(Instant::now() < end, "jamais vrai : {what}");
        thread::sleep(Duration::from_millis(100));
    }
}

/// Léa devant l'app, dans sa discussion avec Paul, joué par un autre moteur.
struct Talk {
    server: Server,
    desk: desk::Desk,
    paul: Phone,
    id: String,
    _dir: TempDir,
}

impl Talk {
    fn with(name: &str, settings: &[&str]) -> Self {
        let server = SERVERS.block_on(Server::start());
        let mut desk = desk::Desk::set(TempDir::new().unwrap(), &server.url(), settings);
        desk.sign_up("Léa");
        let (paul, dir) = SERVERS.block_on(server.person(name));
        let link = SERVERS.block_on(paul.engine.invite()).unwrap().secret;
        desk.click(words::ADD);
        desk.write(words::RECEIVED, &format!("{}/#ami/{link}", server.url()));
        desk.press("Return");
        desk.click(words::INVITED_ACCEPT);
        desk.see(words::CONVERSATION_EMPTY);
        let news = SERVERS.block_on(paul.until(|news| !news.conversations.is_empty()));
        let id = news.conversations[0].id.clone();
        Self { server, desk, paul, id, _dir: dir }
    }

    fn new() -> Self {
        Self::with("Paul", &[])
    }

    /// Paul écrit.
    fn says(&self, text: &str) -> Message {
        SERVERS.block_on(self.paul.write(&self.id, text))
    }

    /// Attend un message comme celui-ci dans les derniers de la discussion, chez Paul.
    fn paul_sees(&self, what: &str, is_it: impl Fn(&Message) -> bool) -> Message {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let page = self.paul.engine.messages(self.id.clone(), None);
            let all = SERVERS.block_on(page).map(|page| page.messages).unwrap_or_default();
            if let Some(one) = all.iter().find(|one| is_it(one)) {
                return one.clone();
            }
            assert!(Instant::now() < end, "Paul n'a jamais vu : {what}. À la place : {all:#?}");
            thread::sleep(Duration::from_millis(100));
        }
    }

    /// Attend que Léa ait lu ce message de Paul.
    fn is_read(&self, message: &str) {
        let text = message.to_owned();
        let read = SERVERS.block_on(self.paul.until(move |news| {
            let one = &news.conversations[0];
            let last = one.last.as_ref().filter(|last| last.text == text);
            last.and_then(|last| last.seq).zip(one.friend_read).is_some_and(|(at, read)| read >= at)
        }));
        drop(read);
    }
}
