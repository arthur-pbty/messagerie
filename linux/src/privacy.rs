//! Les réglages du compte, les mêmes sur tous ses appareils.

use std::{cell::Cell, rc::Rc, sync::Arc};

use messagerie_app::{Engine, Failure, Settings, StorageUse};
use tokio::sync::Mutex;

use crate::{live::Live, session::Session};

const DAY: u32 = 86_400;

/// Combien de temps garder ses messages.
pub const CHOICES: [u32; 3] = [30 * DAY, 7 * DAY, DAY];

pub struct Privacy {
    session: Rc<Session>,
    /// Comme sur le serveur. `None` : il n'a pas encore répondu.
    pub known: Live<Option<Settings>>,
    /// La place prise. Sans importance si elle manque.
    pub storage: Live<Option<StorageUse>>,
    /// La durée cochée, pas encore appliquée si elle n'est pas celle de `known`.
    pub keep: Live<Option<u32>>,
    /// La durée vient d'être appliquée.
    pub saved: Live<bool>,
    /// Le code de l'erreur.
    pub failure: Live<Option<String>>,
    /// La présence demandée, tant que le serveur n'a pas répondu.
    asked: Cell<Option<bool>>,
    /// La présence que garde le serveur.
    confirmed: Cell<bool>,
    /// Le nombre de changements de présence demandés.
    changes: Cell<usize>,
    /// Une demande à la fois : une réponse en retard ne défait pas un choix.
    turn: Mutex<()>,
}

impl Privacy {
    pub fn new(session: &Rc<Session>) -> Rc<Self> {
        Rc::new(Self {
            session: session.clone(),
            known: Live::default(),
            storage: Live::default(),
            keep: Live::default(),
            saved: Live::default(),
            failure: Live::default(),
            asked: Cell::default(),
            confirmed: Cell::default(),
            changes: Cell::default(),
            turn: Mutex::default(),
        })
    }

    /// La personne coche cette durée.
    pub fn choose(&self, keep: Option<u32>) {
        if self.keep.get() != keep {
            self.saved.set(false);
            self.keep.set(keep);
        }
    }

    /// La durée cochée ferait disparaître des messages.
    pub fn shortens(&self) -> bool {
        match (self.known.get(), self.keep.get()) {
            (Some(known), Some(chosen)) => known.keep.is_none_or(|before| chosen < before),
            _ => false,
        }
    }

    /// Demande tout au serveur. Ce qu'on savait reste s'il ne répond pas.
    pub async fn read(&self) {
        let checked = self.check().await;
        self.failure.set(checked.err().filter(|_| self.known.get().is_none()));
        self.weigh().await;
    }

    /// Un autre appareil a pu changer les réglages : à relire avant de se fier à `shortens`.
    /// L'erreur est un code.
    pub async fn check(&self) -> Result<(), String> {
        let found = async |engine: Arc<Engine>| {
            let found = engine.settings().await?;
            self.confirmed.set(found.presence);
            // Un choix en cours reste.
            if self.keep.get() == self.known.get().and_then(|known| known.keep) {
                self.choose(found.keep);
            }
            let presence = self.asked.get().unwrap_or(found.presence);
            self.known.set(Some(Settings { presence, ..found }));
            Ok(())
        };
        self.in_turn(found).await
    }

    /// Se voit tout de suite, et se défait si le serveur refuse.
    pub async fn show(&self, presence: bool) {
        let Some(known) = self.known.get().filter(|known| known.presence != presence) else {
            return;
        };
        let mine = self.changes.get() + 1;
        self.changes.set(mine);
        self.asked.set(Some(presence));
        self.known.set(Some(Settings { presence, ..known }));
        let shown = async |engine: Arc<Engine>| {
            engine.show_presence(presence).await?;
            self.confirmed.set(presence);
            Ok(())
        };
        let shown = self.in_turn(shown).await;
        // Un autre choix a suivi : à lui de répondre.
        if mine != self.changes.get() {
            return;
        }
        self.asked.set(None);
        self.failure.set(shown.err());
        let presence = self.confirmed.get();
        self.known.set(self.known.get().map(|known| Settings { presence, ..known }));
    }

    async fn in_turn(
        &self,
        work: impl AsyncFnOnce(Arc<Engine>) -> Result<(), Failure>,
    ) -> Result<(), String> {
        let _alone = self.turn.lock().await;
        self.session.attempt(work).await
    }

    /// Applique la durée cochée. L'erreur est un code.
    pub async fn apply(&self) -> Result<(), String> {
        let keep = self.keep.get();
        self.in_turn(async |engine| engine.keep_messages(keep).await).await?;
        self.known.set(self.known.get().map(|known| Settings { keep, ..known }));
        self.saved.set(self.keep.get() == keep);
        self.weigh().await;
        Ok(())
    }

    async fn weigh(&self) {
        if let Ok(storage) = self.session.attempt(async |engine| engine.storage_use().await).await {
            self.storage.set(Some(storage));
        }
    }
}
