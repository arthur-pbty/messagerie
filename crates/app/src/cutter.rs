//! Couper une longue demande quand la personne attend derrière.

use std::sync::{Mutex, MutexGuard, PoisonError};

use tokio_util::sync::CancellationToken;

/// La demande en cours du noyau : il n'en fait qu'une à la fois.
#[derive(Default)]
pub struct Cutter(Mutex<Inside>);

#[derive(Default)]
struct Inside {
    /// Le travail en cours donnera le même résultat s'il est refait.
    cuttable: bool,
    was_cut: bool,
    /// Ceux qui attendent depuis trop longtemps.
    impatient: usize,
    request: CancellationToken,
}

impl Cutter {
    fn inside(&self) -> MutexGuard<'_, Inside> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Avant chaque demande. Le noyau a pu travailler entre deux demandes au moment où
    /// il fallait le couper.
    pub fn request(&self) -> CancellationToken {
        let mut inside = self.inside();
        inside.request = CancellationToken::new();
        inside.cut();
        inside.request.clone()
    }

    pub fn allow(&self) {
        let mut inside = self.inside();
        inside.cuttable = true;
        inside.was_cut = false;
    }

    /// Rend `true` si une demande a été coupée depuis `allow`.
    pub fn forbid(&self) -> bool {
        let mut inside = self.inside();
        inside.cuttable = false;
        inside.was_cut
    }

    /// Coupe ce qui peut l'être, tant que ce qui est rendu existe.
    pub fn hurry(&self) -> Impatience<'_> {
        let mut inside = self.inside();
        inside.impatient += 1;
        inside.cut();
        Impatience(self)
    }
}

impl Inside {
    fn cut(&mut self) {
        if self.cuttable && self.impatient > 0 {
            self.was_cut = true;
            self.request.cancel();
        }
    }
}

pub struct Impatience<'a>(&'a Cutter);

impl Drop for Impatience<'_> {
    fn drop(&mut self) {
        self.0.inside().impatient -= 1;
    }
}
