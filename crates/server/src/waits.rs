//! Les attentes en cours. Chaque nouveauté les réveille toutes : un appareil ne peut pas
//! en ouvrir des milliers.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Mutex, PoisonError},
};

use messagerie_proto::DeviceId;
use tokio::sync::oneshot;

/// Une app n'en a qu'une. Les autres sont celles que son réseau a perdues.
const PER_DEVICE: usize = 4;

#[derive(Default)]
pub struct Waits(Mutex<HashMap<DeviceId, VecDeque<oneshot::Sender<()>>>>);

impl Waits {
    /// Se termine quand cette attente doit laisser sa place à une plus récente.
    pub fn enter(&self, device: DeviceId) -> oneshot::Receiver<()> {
        let mut waits = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        waits.retain(|_, open| {
            open.retain(|one| !one.is_closed());
            !open.is_empty()
        });
        let (leave, left) = oneshot::channel();
        let open = waits.entry(device).or_default();
        if open.len() == PER_DEVICE {
            open.pop_front();
        }
        open.push_back(leave);
        left
    }
}
