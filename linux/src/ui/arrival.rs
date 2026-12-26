//! Cet ordinateur n'a pas de compte : il montre un QR code à un téléphone qui en a un.

use std::{
    cell::{OnceCell, RefCell},
    rc::{Rc, Weak},
    sync::Arc,
    time::Duration,
};

use adw::prelude::*;
use gtk::glib;
use messagerie_app::Arrival;

use super::{
    drawing::qr,
    lasting::Lasting,
    parts::{Shared, Sheet, View, spaced, text},
};
use crate::words;

/// Entre deux questions au serveur : un téléphone nous a-t-il fait entrer ?
const PAUSE: Duration = Duration::from_secs(2);

struct Arriving {
    session: Shared,
    code: OnceCell<Rc<Lasting>>,
    shown: RefCell<Option<Arc<Arrival>>>,
}

pub fn arrival(session: &Shared) -> View {
    let sheet = Sheet::back(words::ARRIVAL_TITLE, session);
    let arriving = Rc::new(Arriving {
        session: session.clone(),
        code: OnceCell::new(),
        shown: RefCell::default(),
    });
    let again = Rc::downgrade(&arriving);
    let code = arriving.code.get_or_init(|| {
        Lasting::new(words::ARRIVAL_BUSY, words::ARRIVAL_EXPIRED, words::ARRIVAL_AGAIN, move || {
            if let Some(arriving) = again.upgrade() {
                arriving.make();
            }
        })
    });
    sheet.inside.append(&code.widget);
    arriving.make();
    glib::spawn_future_local(collect(Rc::downgrade(&arriving)));
    sheet.view().keeping(arriving)
}

impl Arriving {
    fn make(self: &Rc<Self>) {
        self.shown.take();
        let (this, session) = (Rc::downgrade(self), self.session.clone());
        glib::spawn_future_local(async move {
            let made = session.attempt(async |engine| engine.arrive().await).await;
            let Some(this) = this.upgrade() else { return };
            let Some(code) = this.code.get() else { return };
            match made {
                Ok(arrival) => {
                    code.renewed(arrival.expires_in());
                    for step in [words::ARRIVAL_FIRST, words::ARRIVAL_SECOND, words::ARRIVAL_THIRD]
                    {
                        code.ready.append(&spaced(text(step, ""), 0, 8));
                    }
                    let squares = qr(words::ARRIVAL_QR, arrival.code());
                    code.ready.append(&spaced(squares, 16, 12));
                    code.ready.append(&code.left);
                    this.shown.replace(Some(arrival));
                }
                Err(error) => code.fail(&error),
            }
        });
    }
}

/// Une fois entré, la session ouvre le compte d'elle-même.
async fn collect(arriving: Weak<Arriving>) {
    loop {
        glib::timeout_future(PAUSE).await;
        let Some(this) = arriving.upgrade() else { return };
        let (session, shown) = (this.session.clone(), this.shown.borrow().clone());
        let is_good = this.code.get().is_some_and(|code| code.is_good());
        // Fermé pendant la question, l'écran ne doit pas rester en mémoire.
        drop(this);
        let Some(shown) = shown.filter(|_| is_good) else { continue };
        let asked = shown.clone();
        let done = session.attempt(async move |engine| engine.collect(asked).await).await;
        let Some(this) = arriving.upgrade() else { return };
        let is_same = this.shown.borrow().as_ref().is_some_and(|one| Arc::ptr_eq(one, &shown));
        match (done, this.code.get()) {
            // Sans réseau, le code affiché reste bon : la question suivante le dira.
            (Err(error), Some(code)) if error != "network" && is_same => code.fail(&error),
            _ => {}
        }
    }
}
