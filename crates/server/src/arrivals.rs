//! Les nouveaux appareils qui attendent qu'un téléphone les accueille.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use messagerie_proto::{
    Fixed,
    api::{ARRIVAL_SECONDS, ErrorCode, Welcomed},
};

#[derive(Default)]
pub struct Arrivals(Mutex<HashMap<Fixed<16>, Slot>>);

struct Slot {
    expires_at: i64,
    welcomed: Option<Welcomed>,
}

impl Arrivals {
    /// Une case déjà ouverte reste telle quelle : son nom se lit dans le QR code.
    pub fn open(&self, slot: Fixed<16>, now: i64) {
        let empty = Slot { expires_at: now + ARRIVAL_SECONDS, welcomed: None };
        self.current(now).entry(slot).or_insert(empty);
    }

    /// Dépose dans une case encore vide ce que `prepare` rend. Sinon, ne l'appelle pas.
    /// Le nouvel appareil a de nouveau tout son temps : il est peut-être en veille.
    pub fn fill<E: From<ErrorCode>>(
        &self,
        slot: &Fixed<16>,
        now: i64,
        prepare: impl FnOnce() -> Result<Welcomed, E>,
    ) -> Result<(), E> {
        let mut slots = self.current(now);
        let empty = slots.get_mut(slot).filter(|slot| slot.welcomed.is_none());
        let empty = empty.ok_or(ErrorCode::Expired)?;
        empty.welcomed = Some(prepare()?);
        empty.expires_at = now + ARRIVAL_SECONDS;
        Ok(())
    }

    /// Ce qui a été déposé. Cela y reste jusqu'à l'heure prévue : la réponse a pu se perdre.
    pub fn collect(&self, slot: &Fixed<16>, now: i64) -> Result<Option<Welcomed>, ErrorCode> {
        self.current(now).get(slot).map(|slot| slot.welcomed.clone()).ok_or(ErrorCode::Expired)
    }

    fn current(&self, now: i64) -> MutexGuard<'_, HashMap<Fixed<16>, Slot>> {
        let mut slots = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        slots.retain(|_, slot| slot.expires_at > now);
        slots
    }
}
