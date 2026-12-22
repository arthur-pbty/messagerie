//! Étapes commencées, qui ne servent qu'une fois et pas longtemps.

use std::{
    collections::HashMap,
    hash::Hash,
    sync::{Mutex, PoisonError},
};

pub struct Expiring<K, V> {
    seconds: i64,
    entries: Mutex<HashMap<K, Entry<V>>>,
}

struct Entry<V> {
    value: V,
    expires_at: i64,
}

impl<K: Eq + Hash, V> Expiring<K, V> {
    pub fn new(seconds: i64) -> Self {
        Self { seconds, entries: Mutex::default() }
    }

    pub fn insert(&self, key: K, value: V, now: i64) {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|_, entry| entry.expires_at > now);
        entries.insert(key, Entry { value, expires_at: now + self.seconds });
    }

    /// Rend la valeur et l'oublie : une étape ne peut pas être rejouée.
    pub fn take(&self, key: &K, now: i64) -> Option<V> {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.remove(key).filter(|entry| entry.expires_at > now).map(|entry| entry.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_works_once_and_not_too_late() {
        let steps = Expiring::new(300);
        steps.insert("vite", 1, 0);
        assert_eq!(steps.take(&"vite", 299), Some(1));
        assert_eq!(steps.take(&"vite", 299), None);

        steps.insert("tard", 2, 0);
        assert_eq!(steps.take(&"tard", 300), None);
        assert_eq!(steps.take(&"inconnu", 0), None);
    }

    #[test]
    fn forgotten_steps_do_not_pile_up() {
        let steps = Expiring::new(300);
        for abandoned in 0..100 {
            steps.insert(abandoned, (), 0);
        }
        steps.insert(100, (), 300);
        assert_eq!(steps.entries.lock().unwrap().len(), 1);
    }
}
