//! Une valeur que les écrans suivent.

use std::{cell::RefCell, rc::Rc};

use gtk::glib::clone::{Downgrade, Upgrade};

/// Rend `false` quand l'écran a disparu.
type Watcher<T> = Rc<dyn Fn(T) -> bool>;

/// Sur le fil de l'écran.
pub struct Live<T> {
    value: RefCell<T>,
    watchers: RefCell<Vec<Watcher<T>>>,
}

impl<T: Default + Clone + PartialEq + 'static> Default for Live<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T: Clone + PartialEq + 'static> Live<T> {
    pub fn new(value: T) -> Self {
        Self { value: RefCell::new(value), watchers: RefCell::default() }
    }

    pub fn get(&self) -> T {
        self.value.borrow().clone()
    }

    /// Prévient ceux qui suivent, si quelque chose change.
    pub fn set(&self, value: T) {
        if *self.value.borrow() == value {
            return;
        }
        self.value.replace(value);
        // L'un d'eux peut la changer encore : chacun reçoit la plus récente.
        let watchers = self.watchers.borrow().clone();
        for one in watchers {
            if !one(self.get()) {
                self.watchers.borrow_mut().retain(|other| !Rc::ptr_eq(other, &one));
            }
        }
    }

    /// Appelle `seen` à chaque changement, tant que `owner` existe.
    pub fn watch<O>(&self, owner: &O, seen: impl Fn(&O, T) + 'static)
    where
        O: Downgrade,
        O::Weak: Upgrade<Strong = O> + 'static,
    {
        let owner = owner.downgrade();
        let watcher = move |value| owner.upgrade().map(|owner| seen(&owner, value)).is_some();
        self.watchers.borrow_mut().push(Rc::new(watcher));
    }

    /// Appelle `seen` tout de suite, puis à chaque changement, tant que `owner` existe.
    pub fn show<O>(&self, owner: &O, seen: impl Fn(&O, T) + 'static)
    where
        O: Downgrade,
        O::Weak: Upgrade<Strong = O> + 'static,
    {
        seen(owner, self.get());
        self.watch(owner, seen);
    }
}
