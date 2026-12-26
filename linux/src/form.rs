//! Un formulaire : ce qu'il demande, et ce qui n'allait pas la dernière fois.

use std::{rc::Rc, sync::Arc};

use messagerie_app::{Engine, Failure};

use crate::{
    live::Live,
    session::Session,
    words::{self, Asked},
};

/// Sous quel champ montrer l'erreur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Name,
    Id,
    Code,
    Password,
    /// Aucun en particulier.
    Whole,
}

pub struct Form {
    session: Rc<Session>,
    asked: Asked,
    pub error: Live<Option<(Entry, &'static str)>>,
}

impl Form {
    pub fn new(session: &Rc<Session>, asked: Asked) -> Self {
        Self { session: session.clone(), asked, error: Live::default() }
    }

    /// `true` si le moteur a accepté.
    pub async fn submit<T>(
        &self,
        work: impl AsyncFnOnce(Arc<Engine>) -> Result<T, Failure>,
    ) -> bool {
        if self.session.busy.get() {
            return false;
        }
        self.error.set(None);
        self.session.notice.set(None);
        self.session.busy.set(true);
        let done = self.session.attempt(work).await;
        self.session.busy.set(false);
        let told = |code: &String| (self.entry(code), words::error(code, self.asked));
        self.error.set(done.as_ref().err().map(told));
        done.is_ok()
    }

    fn entry(&self, code: &str) -> Entry {
        match code {
            "invalid_credentials" if self.asked == Asked::Password => Entry::Password,
            "invalid_name" => Entry::Name,
            "invalid_account_id" => Entry::Id,
            "invalid_recovery_code" => Entry::Code,
            _ if code.starts_with("password_") => Entry::Password,
            _ => Entry::Whole,
        }
    }
}
