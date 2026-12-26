//! Une question par-dessus l'écran.

use std::{cell::Cell, pin::Pin, rc::Rc};

use adw::prelude::*;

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

/// Demande avant d'agir. `cancel` est le premier, et il a le clavier : Entrée ne supprime rien.
pub fn ask(
    session: &Shared,
    from: &impl IsA<gtk::Widget>,
    name: &str,
    said: &str,
    cancel: &str,
    answers: impl IntoIterator<Item = Answer>,
) {
    let dialog = adw::Dialog::builder().title(name).content_width(440).build();
    let all = column(0);
    all.add_css_class("question");
    all.append(&title(name));
    all.append(&text(said, ""));
    let trouble = problem();
    trouble.set_margin_top(12);
    all.append(&trouble);
    let buttons = column(12);
    buttons.set_margin_top(24);
    all.append(&buttons);

    let leaves = dialog.downgrade();
    let no = button(cancel, "primary", move || {
        if let Some(dialog) = leaves.upgrade() {
            dialog.close();
        }
    });
    buttons.append(&no);
    let busy = Rc::new(Cell::new(false));
    for answer in answers {
        let (asked, trouble, busy) = (dialog.downgrade(), trouble.clone(), busy.clone());
        let (work, session) = (answer.work, session.clone());
        let one = button(&answer.name, answer.look, move || {
            let Some(dialog) = asked.upgrade() else { return };
            if busy.replace(true) {
                return;
            }
            say(&trouble, "");
            dialog.set_can_close(false);
            let (trouble, busy, work) = (trouble.clone(), busy.clone(), work());
            // Fermer l'app attend la réponse.
            session.run(async move |_| {
                let done = work.await;
                busy.set(false);
                dialog.set_can_close(true);
                match done {
                    Ok(()) => drop(dialog.close()),
                    Err(code) => say(&trouble, &sentence(&code)),
                }
            });
        });
        buttons.append(&one);
    }
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .child(&all)
        .build();
    dialog.set_child(Some(&scroll));
    dialog.set_focus(Some(&no));
    dialog.present(Some(from));
}
