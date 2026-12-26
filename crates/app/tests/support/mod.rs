//! Un vrai serveur sur 127.0.0.1, et des moteurs qui s'en servent.
#![allow(clippy::unwrap_used, reason = "un essai qui échoue ici doit le dire")]
#![allow(dead_code, reason = "chaque fichier d'essais n'en utilise qu'une partie")]

use std::{
    net::SocketAddr,
    path::Path,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use axum::{Router, extract::Request, http::Method, middleware::Next};
use messagerie_app::{
    CallAct, CallNow, Content, Draft, Engine, Failure, File, FileKind, Listener, Message, News,
    Outgoing, Post, Posted, Prepared,
};
use messagerie_server::{Config, Https, Proxy, SystemClock, app};
use tempfile::TempDir;
use tokio::{net::TcpListener, task::JoinHandle, time::sleep};

pub const PASSWORD: &str = "trois petits pois verts";
const LONGEST: Duration = Duration::from_secs(20);

pub struct Server {
    router: Router,
    address: SocketAddr,
    running: Option<JoinHandle<()>>,
    pub requests: Arc<AtomicUsize>,
    /// Ce que chaque réponse attend avant de partir, en millisecondes.
    pub slowness: Arc<AtomicUsize>,
    /// Les pages de messages ne répondent plus.
    pub no_pages: Arc<AtomicBool>,
    data: TempDir,
}

impl Server {
    pub async fn start() -> Self {
        let data = TempDir::new().unwrap();
        std::fs::create_dir(data.path().join("site")).unwrap();
        std::fs::write(data.path().join("site/index.html"), "<!doctype html>").unwrap();
        let config = Config {
            data_dir: data.path().to_owned(),
            listen: ([127, 0, 0, 1], 0).into(),
            web_dir: Some(data.path().join("site")),
            proxy: Proxy::None,
            account_bytes: 1 << 30,
            reserve_bytes: 0,
            relay: None,
            site: None,
        };
        let app = app(&config, Arc::new(SystemClock), Arc::new(Https::default())).unwrap();
        let (requests, slowness) = (Arc::<AtomicUsize>::default(), Arc::<AtomicUsize>::default());
        let (counted, slowed) = (requests.clone(), slowness.clone());
        let no_pages = Arc::<AtomicBool>::default();
        let stuck = no_pages.clone();
        let router =
            app.router.layer(axum::middleware::from_fn(move |request: Request, next: Next| {
                counted.fetch_add(1, Ordering::SeqCst);
                let (slowed, stuck) = (slowed.clone(), stuck.clone());
                async move {
                    let page = request.uri().path().ends_with("/messages")
                        && request.method() == Method::GET;
                    while page && stuck.load(Ordering::SeqCst) {
                        sleep(Duration::from_millis(20)).await;
                    }
                    // L'attente des nouveautés est longue de toute façon.
                    if !request.uri().path().starts_with("/v1/wait") {
                        sleep(Duration::from_millis(slowed.load(Ordering::SeqCst) as u64)).await;
                    }
                    next.run(request).await
                }
            }));
        let mut server = Self {
            router,
            address: ([127, 0, 0, 1], 0).into(),
            running: None,
            requests,
            slowness,
            no_pages,
            data,
        };
        server.come_back().await;
        server
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// Met ce fichier sur le site.
    pub fn publish(&self, name: &str, content: impl AsRef<[u8]>) {
        let file = self.data.path().join("site").join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, content).unwrap();
    }

    /// Plus personne ne répond, et les connexions ouvertes tombent.
    pub async fn go_away(&mut self) {
        let running = self.running.take().unwrap();
        running.abort();
        let _ = running.await;
    }

    pub async fn come_back(&mut self) {
        let listener = TcpListener::bind(self.address).await.unwrap();
        self.address = listener.local_addr().unwrap();
        let service = self.router.clone().into_make_service_with_connect_info::<SocketAddr>();
        self.running = Some(tokio::spawn(async move {
            axum::serve(listener, service).await.unwrap();
        }));
    }

    pub async fn open(&self, dir: &Path) -> Phone {
        Phone::at(self.url(), dir).await
    }

    pub async fn person(&self, name: &str) -> (Phone, TempDir) {
        let dir = TempDir::new().unwrap();
        let phone = self.open(dir.path()).await;
        phone.engine.set_active(true);
        phone.engine.register(name.to_owned(), PASSWORD.to_owned()).await.unwrap();
        phone.engine.confirm_code().await.unwrap();
        (phone, dir)
    }

    /// Deux amis, et l'ID de leur discussion.
    pub async fn friends(&self) -> (Phone, Phone, String, [TempDir; 2]) {
        let ((lea, one), (tom, two)) = tokio::join!(self.person("Léa"), self.person("Tom"));
        let link = lea.engine.invite().await.unwrap();
        tom.engine.open_invitation(link.secret).await.unwrap();
        let id = tom.engine.accept_invitation().await.unwrap();
        let shown = id.clone();
        lea.until(move |news| news.conversations.iter().any(|one| one.id == shown)).await;
        (lea, tom, id, [one, two])
    }
}

pub struct Phone {
    pub engine: Arc<Engine>,
    pub screen: Arc<Screen>,
}

impl Phone {
    pub async fn at(url: String, dir: &Path) -> Self {
        let screen = Arc::new(Screen::default());
        let engine = Engine::open(
            dir.to_str().unwrap().to_owned(),
            vec![7; 32],
            url,
            "Essai".to_owned(),
            screen.clone(),
        );
        Phone { engine: engine.await.unwrap(), screen }
    }

    /// Attend que l'écran montre quelque chose, maintenant ou bientôt.
    pub async fn until(&self, shown: impl Fn(&News) -> bool + Send + 'static) -> News {
        let screen = self.screen.clone();
        tokio::task::spawn_blocking(move || screen.wait(shown)).await.unwrap()
    }

    /// Attend que le moteur l'ait dit, même si autre chose l'a déjà remplacé à l'écran.
    pub async fn once(&self, said: impl Fn(&News) -> bool + Send + 'static) -> News {
        let screen = self.screen.clone();
        let wait = move || {
            screen.wait_all(|all| all.iter().any(&said));
            screen.told.lock().unwrap().iter().find(|news| said(news)).unwrap().clone()
        };
        tokio::task::spawn_blocking(wait).await.unwrap()
    }

    pub async fn write(&self, id: &str, text: &str) -> Message {
        self.engine.send(id.to_owned(), draft(text)).await.unwrap()
    }

    /// Un fichier choisi, prêt à partir.
    pub fn prepare(&self, name: &str, bytes: &[u8]) -> Prepared {
        let storing = self.engine.store().unwrap();
        // Pas la taille des blocs : l'app lit comme elle veut.
        bytes.chunks(300_000).for_each(|part| storing.write(part.to_vec()).unwrap());
        Prepared { stored: storing.finish().unwrap(), name: name.to_owned(), kind: FileKind::Other }
    }

    pub async fn post(&self, id: &str, files: Vec<Prepared>) {
        let posts = files.into_iter().map(|file| Post { file: Some(file), ..post("") });
        self.engine.post(id.to_owned(), posts.collect()).await.unwrap();
    }

    /// Attend que quelque chose soit vrai.
    pub async fn eventually(&self, what: &str, is_so: impl Fn(&Screen) -> bool) {
        let until = Instant::now() + LONGEST;
        while !is_so(&self.screen) {
            assert!(Instant::now() < until, "jamais arrivé : {what}");
            sleep(Duration::from_millis(20)).await;
        }
    }

    /// Le dernier message de la discussion, fichier compris, relu depuis le serveur.
    pub async fn files(&self, id: &str) -> Vec<(Message, File)> {
        let page = self.engine.messages(id.to_owned(), None).await.unwrap();
        let files = page.messages.into_iter().filter_map(|message| {
            let Content::File { file } = message.content.clone() else { return None };
            Some((message, file))
        });
        files.collect()
    }

    /// Tout le contenu d'un fichier déjà là.
    pub fn read(&self, file: &File) -> Option<Vec<u8>> {
        let contents = self.engine.contents(file.clone())?;
        Some(contents.read(0, i32::try_from(contents.size()).unwrap()).unwrap())
    }

    /// Attend ce message, de l'ami ou de nous, une fois parti.
    pub async fn receives(&self, text: &'static str) {
        let screen = self.screen.clone();
        let wait = move || {
            screen.wait_all(|all| {
                // Le premier d'une discussion n'est pas annoncé à part : elle est à relire.
                let last = all.last().into_iter().flat_map(|news| &news.conversations);
                let last = last.filter_map(|one| one.last.as_ref());
                let told = all.iter().flat_map(|news| &news.messages).map(|told| &told.message);
                last.chain(told).any(|one| one.text == text && one.seq.is_some())
            });
        };
        tokio::task::spawn_blocking(wait).await.unwrap();
    }
}

/// Tout ce que le moteur a dit.
#[derive(Default)]
pub struct Screen {
    told: Mutex<Vec<News>>,
    more: Condvar,
    pub leaving: Mutex<Vec<Outgoing>>,
    pub posted: Mutex<Vec<Posted>>,
    pub progress: Mutex<Vec<(String, f32)>>,
    pub call: Mutex<Option<CallNow>>,
    pub acts: Mutex<Vec<CallAct>>,
}

impl Screen {
    /// Ce message est arrivé ici.
    pub fn has(&self, text: &str) -> bool {
        let told = self.told.lock().unwrap();
        told.iter().flat_map(|news| &news.messages).any(|told| told.message.text == text)
    }

    fn wait(&self, shown: impl Fn(&News) -> bool) -> News {
        self.wait_all(|all| all.last().is_some_and(&shown));
        self.told.lock().unwrap().last().unwrap().clone()
    }

    fn wait_all(&self, enough: impl Fn(&[News]) -> bool) {
        let until = Instant::now() + LONGEST;
        let mut told = self.told.lock().unwrap();
        while !enough(&told) {
            let Some(left) = until.checked_duration_since(Instant::now()) else {
                panic!("rien de tel à l'écran, mais : {told:#?}");
            };
            told = self.more.wait_timeout(told, left).unwrap().0;
        }
    }
}

impl Listener for Screen {
    fn news(&self, news: News) {
        self.told.lock().unwrap().push(news);
        self.more.notify_all();
    }

    fn leaving(&self, leaving: Vec<Outgoing>, posted: Option<Posted>) {
        *self.leaving.lock().unwrap() = leaving;
        self.posted.lock().unwrap().extend(posted);
    }

    fn progress(&self, file: String, done: f32) {
        self.progress.lock().unwrap().push((file, done));
    }

    fn call(&self, call: Option<CallNow>) {
        *self.call.lock().unwrap() = call;
    }

    fn act(&self, act: CallAct) {
        self.acts.lock().unwrap().push(act);
    }
}

pub fn code<T>(result: Result<T, Failure>) -> String {
    match result {
        Ok(_) => "aucune erreur".to_owned(),
        Err(Failure::Refused { code }) => code,
    }
}

pub fn draft(text: &str) -> Draft {
    Draft { text: text.to_owned(), file: None, reply_to: None, at: None }
}

pub fn post(text: &str) -> Post {
    Post { text: text.to_owned(), file: None, reply_to: None, at: None }
}

/// De quoi reconnaître un bloc déplacé ou perdu.
pub fn bytes(size: usize, seed: u8) -> Vec<u8> {
    (0..size).map(|at| (at / 1_000) as u8 ^ (at as u8) ^ seed).collect()
}
