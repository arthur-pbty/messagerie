//! Un formulaire : ses champs, son bouton, et ce qui n'allait pas.

use std::{pin::Pin, rc::Rc};

use adw::prelude::*;
use gtk::glib;

use super::parts::{Shared, button, column, problem, say, text};
use crate::{
    form::{Entry, Form},
    words,
};

#[derive(Clone, glib::Downgrade)]
pub struct Field {
    pub widget: gtk::Box,
    pub input: gtk::Entry,
    line: gtk::Box,
    trouble: gtk::Label,
}

impl Field {
    pub fn new(name: &str, hint: &str) -> Self {
        let widget = column(0);
        widget.set_margin_top(12);
        widget.set_margin_bottom(12);
        let input = gtk::Entry::builder().hexpand(true).has_frame(false).build();
        // Le champ porte déjà son nom.
        for (said, look) in [(name, "strong"), (hint, "soft")] {
            if !said.is_empty() {
                let label = text(said, look);
                label.set_accessible_role(gtk::AccessibleRole::Presentation);
                widget.append(&label);
            }
        }
        input.update_property(&[
            gtk::accessible::Property::Label(name),
            gtk::accessible::Property::Description(hint),
        ]);
        let line = gtk::Box::builder().css_classes(["field"]).margin_top(6).build();
        line.append(&input);
        widget.append(&line);
        let trouble = problem();
        trouble.set_margin_top(6);
        widget.append(&trouble);
        Self { widget, input, line, trouble }
    }

    /// Un mot de passe : caché, avec un bouton pour le relire.
    pub fn secret(self) -> Self {
        self.input.set_visibility(false);
        self.input.set_input_purpose(gtk::InputPurpose::Password);
        let eye = gtk::Button::builder().css_classes(["bare"]).build();
        let look = |eye: &gtk::Button, shown: bool| {
            let (said, name) = if shown {
                (words::PASSWORD_HIDE, words::PASSWORD_HIDE_NAME)
            } else {
                (words::PASSWORD_SHOW, words::PASSWORD_SHOW_NAME)
            };
            eye.set_label(said);
            eye.update_property(&[gtk::accessible::Property::Label(name)]);
        };
        look(&eye, false);
        let input = self.input.downgrade();
        eye.connect_clicked(move |eye| {
            let Some(input) = input.upgrade() else { return };
            let shown = !input.property::<bool>("visibility");
            input.set_visibility(shown);
            look(eye, shown);
        });
        self.line.append(&eye);
        self
    }

    /// Un ID ou un code : montré en majuscules, le moteur accepte les deux, et rien n'est proposé.
    pub fn capitals(self) -> Self {
        self.input.set_input_hints(gtk::InputHints::NO_SPELLCHECK | gtk::InputHints::NO_EMOJI);
        self.line.add_css_class("capitals");
        self
    }

    pub fn fixed(&self, value: &str) {
        self.input.set_text(value);
        self.input.set_editable(false);
        self.line.add_css_class("fixed");
    }

    /// Ce qui n'allait pas. Le clavier revient ici.
    pub fn blame(&self, told: Option<&str>) {
        say(&self.trouble, told.unwrap_or_default());
        if told.is_some() {
            self.line.add_css_class("wrong");
            self.input.grab_focus();
        } else {
            self.line.remove_css_class("wrong");
        }
    }
}

/// Ce que fait le formulaire, avec le texte de chaque champ dans l'ordre.
type Send = Rc<dyn Fn(Vec<String>) -> Pin<Box<dyn Future<Output = ()>>>>;

/// Les champs d'un formulaire, puis son bouton. Entrée l'envoie depuis n'importe quel champ.
pub fn fill<F>(
    session: &Shared,
    form: &Rc<Form>,
    fields: Vec<(Entry, Field)>,
    (said, waiting, look): (&'static str, &'static str, &str),
    send: impl Fn(Vec<String>) -> F + 'static,
) -> gtk::Box
where
    F: Future<Output = ()> + 'static,
{
    let all = column(0);
    let inputs: Vec<_> = fields.iter().map(|(_, field)| field.input.downgrade()).collect();
    let send: Send = Rc::new(move |texts| Box::pin(send(texts)));
    let running = session.clone();
    let sent = move || {
        let texts = inputs.iter().filter_map(glib::WeakRef::upgrade);
        let texts = texts.map(|input| input.text().to_string()).collect();
        // Fermer l'app attend la réponse.
        let sending = send(texts);
        running.run(async move |_| sending.await);
    };
    for (_, field) in &fields {
        all.append(&field.widget);
        let sent = sent.clone();
        field.input.connect_activate(move |_| sent());
    }
    let whole = problem();
    whole.set_margin_top(4);
    whole.set_margin_bottom(12);
    all.append(&whole);
    let submit = button(said, look, sent);
    submit.set_margin_top(8);
    all.append(&submit);
    session.busy.show(&submit, move |submit, busy| {
        if let Some(label) = submit.child().and_downcast::<gtk::Label>() {
            label.set_label(if busy { waiting } else { said });
        }
    });
    // Tenus, les champs garderaient ce formulaire, et leurs mots de passe, après l'écran.
    let fields: Vec<_> =
        fields.iter().map(|(of, field)| (*of, glib::clone::Downgrade::downgrade(field))).collect();
    // Une erreur sans champ à elle se dit au-dessus du bouton.
    form.error.watch(&all, move |_, error| {
        let mut left = error;
        for (entry, field) in &fields {
            let here = left.take_if(|(of, _)| of == entry);
            if let Some(field) = glib::clone::Upgrade::upgrade(field) {
                field.blame(here.map(|(_, told)| told));
            }
        }
        say(&whole, left.map(|(_, told)| told).unwrap_or_default());
    });
    all
}
