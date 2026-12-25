//! Être prévenu quand l'app n'est pas à l'écran.

use std::{sync::atomic::Ordering, time::Duration};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::random;
use tokio::time::{Instant, sleep, timeout_at};

use crate::{
    Engine, Failure,
    engine::{Inside, finish},
};

/// Un appel est un signal à part, qui peut arriver juste après les messages.
const RING_WAIT: Duration = Duration::from_millis(2_500);
const GLANCE: Duration = Duration::from_millis(50);

#[uniffi::export]
impl Engine {
    /// La clé avec laquelle s'abonner. `None` si ce serveur ne prévient pas.
    pub async fn push_key(&self) -> Result<Option<String>, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let mut core = inside.soon().await;
            let done = core.push_key().await;
            inside.answer(&core, done)
        })
        .await
    }

    /// Le serveur réveillera cet appareil à cette adresse, à la place de la précédente.
    pub async fn subscribe(&self, endpoint: String) -> Result<(), Failure> {
        let inside = self.0.clone();
        // Le site s'en sert pour demander pourquoi on le réveille. Une app installée
        // regarde elle-même : personne n'a besoin de le connaître.
        let auth = URL_SAFE_NO_PAD.encode(random::<[u8; 16]>());
        finish(async move {
            let mut core = inside.soon().await;
            let done = core.subscribe(endpoint, auth, true).await;
            inside.answer(&core, done)
        })
        .await
    }

    pub async fn unsubscribe(&self) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            let mut core = inside.soon().await;
            let done = core.unsubscribe().await;
            inside.answer(&core, done)
        })
        .await
    }

    /// Quelque chose est arrivé, app fermée. Le reçoit comme si l'app était à l'écran,
    /// puis se rendort. `false` si le serveur n'a pas répondu à temps.
    pub async fn wake(&self, patience_ms: u64) -> bool {
        let inside = self.0.clone();
        let work = async move { Ok(inside.wake(Duration::from_millis(patience_ms)).await) };
        finish(work).await.unwrap_or(false)
    }
}

impl Inside {
    async fn wake(&self, patience: Duration) -> bool {
        let end = Instant::now() + patience;
        let mut ended = self.ended.subscribe();
        self.awake.fetch_add(1, Ordering::SeqCst);
        if !self.active.load(Ordering::SeqCst) {
            // Elles ont dormi avec le téléphone.
            self.pool.renew();
        }
        // Un échange déjà en cours a pu passer avant ce qui nous réveille.
        let before = self.begun.load(Ordering::SeqCst);
        self.hurry();
        let next = ended.wait_for(|ended| *ended > before);
        let done = matches!(timeout_at(end, next).await, Ok(Ok(_)));
        let ring = end.min(Instant::now() + RING_WAIT);
        while done && !self.line.busy() && Instant::now() < ring {
            sleep(GLANCE).await;
        }
        self.awake.fetch_sub(1, Ordering::SeqCst);
        // L'attente en cours n'a plus lieu d'être.
        self.hurry();
        done
    }
}
