//! Une question par-dessus l'écran.

use std::{cell::Cell, pin::Pin, rc::Rc};

use adw::prelude::*;
use gtk::glib;

use super::parts::{Shared, button, column, problem, say, sentence, text, title};

type Work = Box<dyn Fn() -> Pin<Box<dyn Future<Output = Result<(), String>>>>>;

/// Une réponse. Son travail rend le code de l'erreur : la question reste alors.
pub struct Answer {
    name: String,
    look: &'static str,
    work: Work,
}

impl Answer {
    pub fn new<F>(name: &str, look: &'static str, work: impl Fn() -> F + 'static) -> Self
    where
        F: Future<Output = Result<(), String>> + 'static,
    {
        Self { name: name.to_owned(), look, work: Box::new(move || Box::pin(work())) }
    }
}

/// La largeur d'une question, quand la fenêtre a la place.
const WIDE: i32 = 440;

#[derive(Clone)]
pub struct Fit {
    dialog: glib::WeakRef<adw::Dialog>,
    all: glib::WeakRef<gtk::Box>,
}

impl Fit {
    /// La hauteur de ce qui est dedans, une fois les textes sur plusieurs lignes : GTK compte
    /// sinon une ligne par texte, et le dernier bouton est coupé.
    pub fn fit(&self) {
        if let (Some(dialog), Some(all)) = (self.dialog.upgrade(), self.all.upgrade()) {
            let (_, tall, ..) = all.measure(gtk::Orientation::Vertical, WIDE);
            dialog.set_content_height(tall);
        }
    }
}

pub struct Question {
    pub dialog: adw::Dialog,
    /// Ce qu'elle dit ou demande.
    pub inside: gtk::Box,
    pub trouble: gtk::Label,
    pub fit: Fit,
    session: Shared,
    buttons: gtk::Box,
    busy: Rc<Cell<bool>>,
}

impl Question {
    pub fn new(session: &Shared, name: &str) -> Self {
        let dialog = adw::Dialog::builder().title(name).content_width(WIDE).build();
        let all = column(0);
        all.add_css_class("question");
        let (inside, trouble, buttons) = (column(0), problem(), column(12));
        trouble.set_margin_top(12);
        buttons.set_margin_top(24);
        all.append(&title(name));
        all.append(&inside);
        all.append(&trouble);
        all.append(&buttons);
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .child(&all)
            .build();
        dialog.set_child(Some(&scroll));
        let fit = Fit { dialog: dialog.downgrade(), all: all.downgrade() };
        Self {
            dialog,
            inside,
            trouble,
            fit,
            session: session.clone(),
            buttons,
            busy: Rc::default(),
        }
    }

    /// Ferme la question sans rien faire.
    pub fn leaves(&self, name: &str, look: &str) -> gtk::Button {
        let dialog = self.dialog.downgrade();
        let no = button(name, look, move || {
            if let Some(dialog) = dialog.upgrade() {
                dialog.close();
            }
        });
        self.buttons.append(&no);
        no
    }

    pub fn answer(&self, answer: Answer) -> gtk::Button {
        let (asked, trouble, busy) =
            (self.dialog.downgrade(), self.trouble.clone(), self.busy.clone());
        let (work, session, fit) = (answer.work, self.session.clone(), self.fit.clone());
        let one = button(&answer.name, answer.look, move || {
            let Some(dialog) = asked.upgrade() else { return };
            if busy.replace(true) {
                return;
            }
            say(&trouble, "");
            dialog.set_can_close(false);
            let (trouble, busy, fit) = (trouble.clone(), busy.clone(), fit.clone());
            let work = work();
            // Fermer l'app attend la réponse.
            session.run(async move |_| {
                let done = work.await;
                busy.set(false);
                dialog.set_can_close(true);
                match done {
                    Ok(()) => drop(dialog.close()),
                    Err(code) => {
                        say(&trouble, &sentence(&code));
                        fit.fit();
                    }
                }
            });
        });
        self.buttons.append(&one);
        one
    }

    /// `first` a le clavier.
    pub fn present(&self, from: &impl IsA<gtk::Widget>, first: &impl IsA<gtk::Widget>) {
        self.dialog.set_focus(Some(first));
        self.dialog.present(Some(from));
        self.fit.fit();
    }
}

/// Demande avant d'agir. `cancel` est le premier, et il a le clavier : Entrée ne supprime rien.
pub fn ask(
    session: &Shared,
    from: &impl IsA<gtk::Widget>,
    name: &str,
    said: &str,
    cancel: &str,
    answers: impl IntoIterator<Item = Answer>,
) -> adw::Dialog {
    let question = Question::new(session, name);
    question.inside.append(&text(said, ""));
    let no = question.leaves(cancel, "primary");
    for answer in answers {
        question.answer(answer);
    }
    question.present(from, &no);
    question.dialog
}
