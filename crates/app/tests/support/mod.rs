//! Un vrai serveur sur 127.0.0.1, et des moteurs qui s'en servent.
#![allow(clippy::unwrap_used, reason = "un essai qui échoue ici doit le dire")]
#![allow(dead_code, reason = "chaque fichier d'essais n'en utilise qu'une partie")]

use std::{
    net::SocketAddr,
    path::Path,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use axum::{Router, extract::Request, middleware::Next};
use messagerie_app::{Engine, Failure, Listener, News};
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
    _data: TempDir,
}

impl Server {
    pub async fn start() -> Self {
        let data = TempDir::new().unwrap();
        let config = Config {
            data_dir: data.path().to_owned(),
            listen: ([127, 0, 0, 1], 0).into(),
            web_dir: None,
            proxy: Proxy::None,
            account_bytes: 1 << 30,
            reserve_bytes: 0,
            relay: None,
            site: None,
        };
        let app = app(&config, Arc::new(SystemClock), Arc::new(Https::default())).unwrap();
        let (requests, slowness) = (Arc::<AtomicUsize>::default(), Arc::<AtomicUsize>::default());
        let (counted, slowed) = (requests.clone(), slowness.clone());
        let router =
            app.router.layer(axum::middleware::from_fn(move |request: Request, next: Next| {
                counted.fetch_add(1, Ordering::SeqCst);
                let slowed = slowed.clone();
                async move {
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
            _data: data,
        };
        server.come_back().await;
        server
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.address)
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
        let screen = Arc::new(Screen::default());
        let engine = Engine::open(
            dir.to_str().unwrap().to_owned(),
            vec![7; 32],
            self.url(),
            "Essai".to_owned(),
            screen.clone(),
        );
        Phone { engine: engine.await.unwrap(), screen }
    }

    /// Un nouveau compte, sur un nouvel appareil.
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
    /// Attend que l'écran montre quelque chose, maintenant ou bientôt.
    pub async fn until(&self, shown: impl Fn(&News) -> bool + Send + 'static) -> News {
        let screen = self.screen.clone();
        tokio::task::spawn_blocking(move || screen.wait(shown)).await.unwrap()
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
}

impl Screen {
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
}

pub fn code<T>(result: Result<T, Failure>) -> String {
    match result {
        Ok(_) => "aucune erreur".to_owned(),
        Err(Failure::Refused { code }) => code,
    }
}
