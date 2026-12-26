//! La liste des discussions, et ce qui concerne un ami.

use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    rc::{Rc, Weak},
    time::{Duration, SystemTime},
};

use adw::prelude::*;
use gtk::glib;
use messagerie_app::Conversation;

use super::{
    account::copying,
    alerts::offer,
    drawing::{Drawing, portrait, qr},
    durations::Durations,
    field::{Field, fill},
    parts::{
        Shared, Sheet, View, appear, button, column, minutely, problem, say, selectable, sentence,
        text, title,
    },
    question::{self, Answer},
    screens::ways,
};
use crate::{
    alerts::{Alerts, State},
    dates,
    form::{Entry, Form},
    links,
    live::Live,
    rows::{self, Line},
    session::{self, Received, Screen},
    words::{self, Asked},
};

/// Pour les messages éphémères.
const TIMERS: [u32; 4] = [3_600, 86_400, 7 * 86_400, 30 * 86_400];

struct List {
    session: Shared,
    alerts: Rc<Alerts>,
    /// Être prévenu, une fois qu'il y a de qui.
    offer: adw::Bin,
    lines: gtk::ListBox,
    rows: RefCell<Vec<Row>>,
    add: gtk::Button,
    offline: gtk::Label,
    nobody: gtk::Label,
    searching: gtk::Label,
    /// La dernière ouverte.
    last: RefCell<Option<String>>,
}

/// `beside` : à côté d'une discussion, la liste a un titre plus petit.
pub fn conversations(session: &Shared, alerts: &Rc<Alerts>, beside: &Live<bool>) -> View {
    let head = adw::WrapBox::builder()
        .child_spacing(16)
        .justify(adw::JustifyMode::Spread)
        .justify_last_line(true)
        .build();
    let name = title(words::CONVERSATIONS);
    beside.show(&name, |name, beside| {
        name.set_css_classes(&[if beside { "bar" } else { "title" }]);
    });
    head.append(&name);
    let going = session.clone();
    head.append(&button(words::ACCOUNT, "link", move || going.go(Screen::Account)));

    let lines = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["lines"])
        .build();
    lines.update_property(&[gtk::accessible::Property::Label(words::CONVERSATIONS)]);
    let going = session.clone();
    let add = button(words::ADD, "primary", move || going.go(Screen::AddFriend));
    add.set_margin_top(24);

    let list = Rc::new(List {
        session: session.clone(),
        alerts: alerts.clone(),
        offer: adw::Bin::builder()
            .margin_top(4)
            .margin_bottom(20)
            .margin_start(12)
            .margin_end(12)
            .build(),
        lines,
        rows: RefCell::default(),
        add,
        offline: text(words::OFFLINE, "soft"),
        nobody: text(words::CONVERSATIONS_EMPTY, ""),
        searching: text(words::CONVERSATIONS_LOADING, ""),
        last: RefCell::default(),
    });
    for one in [&list.offline, &list.nobody, &list.searching] {
        one.set_visible(false);
        one.set_margin_top(8);
    }

    let page = column(0);
    page.add_css_class("list");
    page.append(&head);
    page.append(&list.offline);
    page.append(&list.nobody);
    page.append(&list.searching);
    page.append(&list.offer);
    page.append(&list.lines);
    page.append(&list.add);
    let middle = adw::Clamp::builder().maximum_size(472).tightening_threshold(472).child(&page);
    let all = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&middle.build())
        .build();

    let opening = Rc::downgrade(&list);
    list.lines.connect_row_activated(move |_, row| {
        let Some(list) = opening.upgrade() else { return };
        let id = list.rows.borrow().iter().find(|one| one.widget == *row).map(|one| one.id());
        if let Some(id) = id {
            list.session.open_conversation(&id);
        }
    });
    let answered = Rc::downgrade(&list);
    list.offer.set_child(Some(&offer(session, alerts, move || {
        if let Some(list) = answered.upgrade() {
            list.enter();
        }
    })));
    alerts.state.watch(&list, |list, _| list.show());
    session.conversations.watch(&list, |list, _| list.show());
    session.typing.watch(&list, |list, _| list.show());
    session.known.watch(&list, |list, _| list.show());
    session.online.watch(&list, |list, _| list.show());
    session.screens.watch(&list, |list, _| list.mark());
    minutely(&list, |list| list.show());
    list.show();
    let enter = move || list.enter();
    View { widget: all.upcast(), enter: Rc::new(enter) }
}

impl List {
    fn show(&self) {
        let session = &self.session;
        let lines = rows::lines(&session.conversations.get(), &session.typing.get(), dates::now());
        let order = |rows: &[Row]| rows.iter().map(Row::id).collect::<Vec<_>>();
        let mut before = self.rows.take();
        let old = order(&before);
        let rows: Vec<_> = lines
            .into_iter()
            .map(|line| match before.iter().position(|row| row.id() == line.id) {
                Some(at) => {
                    let row = before.swap_remove(at);
                    row.show(line);
                    row
                }
                None => Row::new(line),
            })
            .collect();
        if order(&rows) != old {
            // Une ligne déplacée perdrait le clavier.
            let held = rows.iter().find(|row| row.widget.has_focus()).map(|row| row.widget.clone());
            self.lines.remove_all();
            rows.iter().for_each(|row| self.lines.append(&row.widget));
            if let Some(held) = held {
                held.grab_focus();
            }
        }
        let empty = rows.is_empty();
        self.rows.replace(rows);
        self.lines.set_visible(!empty);
        self.offer.set_visible(!empty && self.alerts.state.get() == State::Offered);
        appear(&self.offline, !session.online.get());
        self.nobody.set_visible(session.known.get() && empty);
        appear(&self.searching, !session.known.get() && empty);
        self.mark();
    }

    /// Montre laquelle est ouverte à côté.
    fn mark(&self) {
        let screens = self.session.screens.get();
        let current = screens.iter().find_map(Screen::conversation);
        if let Some(current) = current {
            self.last.replace(Some(current.to_owned()));
        }
        for row in &*self.rows.borrow() {
            let here = Some(row.id().as_str()) == current;
            if here {
                row.widget.add_css_class("current");
            } else {
                row.widget.remove_css_class("current");
            }
            row.widget.update_state(&[gtk::accessible::State::Selected(Some(here))]);
        }
    }

    /// Le clavier va à la discussion d'où l'on revient, sinon à la première.
    fn enter(&self) {
        let there = {
            let (rows, last) = (self.rows.borrow(), self.last.borrow());
            let back = rows.iter().find(|row| Some(row.id()) == *last);
            back.or(rows.first()).map(|row| row.widget.clone())
        };
        match there {
            Some(row) => row.grab_focus(),
            None => self.add.grab_focus(),
        };
    }
}

/// Une discussion, dans la liste.
struct Row {
    widget: gtk::ListBoxRow,
    line: RefCell<Line>,
    name: gtk::Label,
    same: gtk::Label,
    preview: gtk::Label,
    when: gtk::Label,
    unread: gtk::Label,
}

impl Row {
    fn new(line: Line) -> Self {
        let short = |look| {
            let label = text("", look);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label
        };
        let (name, preview) = (short("section"), short("preview"));
        name.set_lines(2);
        preview.set_wrap(false);
        let same = text("", "soft");
        let who = column(0);
        who.set_hexpand(true);
        who.set_valign(gtk::Align::Center);
        for one in [&name, &same, &preview] {
            who.append(one);
        }
        let side = column(4);
        side.set_valign(gtk::Align::Center);
        let (when, unread) = (text("", "small"), text("", "count"));
        for one in [&when, &unread] {
            one.set_wrap(false);
            one.set_halign(gtk::Align::End);
            side.append(one);
        }
        let all = gtk::Box::builder().spacing(16).build();
        all.append(&portrait(&line.friend));
        all.append(&who);
        all.append(&side);
        let widget = gtk::ListBoxRow::builder().child(&all).build();
        let row = Self { widget, line: RefCell::new(line), name, same, preview, when, unread };
        row.fill();
        row
    }

    fn id(&self) -> String {
        self.line.borrow().id.clone()
    }

    fn show(&self, line: Line) {
        if *self.line.borrow() != line {
            self.line.replace(line);
            self.fill();
        }
    }

    fn fill(&self) {
        let line = self.line.borrow();
        self.name.set_label(&line.name);
        for (place, said) in
            [(&self.same, &line.same), (&self.preview, &line.preview), (&self.when, &line.when)]
        {
            place.set_label(said.as_deref().unwrap_or_default());
            place.set_visible(said.is_some());
        }
        self.unread.set_label(&line.unread.to_string());
        self.unread.set_visible(line.unread > 0);
        self.preview.set_css_classes(&[if line.unread > 0 { "strong" } else { "preview" }]);
        self.widget.update_property(&[gtk::accessible::Property::Label(&line.aloud())]);
    }
}

struct Adding {
    session: Shared,
    making: gtk::Label,
    trouble: gtk::Label,
    expired: gtk::Label,
    again: gtk::Button,
    ready: gtk::Box,
    left: gtk::Label,
    until: Cell<Option<SystemTime>>,
    /// Les amis d'avant ce lien. Avant de les connaître, un ancien passerait pour nouveau.
    known: RefCell<Option<HashSet<String>>>,
}

pub fn add(session: &Shared) -> View {
    let sheet = Sheet::back(words::ADD, session);
    let adding = Rc::new_cyclic(|this: &Weak<Adding>| {
        let this = this.clone();
        Adding {
            session: session.clone(),
            making: text(words::ADD_BUSY, "soft"),
            trouble: problem(),
            expired: text(words::ADD_EXPIRED, ""),
            again: button("", "primary", move || {
                if let Some(this) = this.upgrade() {
                    this.make();
                }
            }),
            ready: column(0),
            left: text("", "soft"),
            until: Cell::default(),
            known: RefCell::default(),
        }
    });
    adding.trouble.set_margin_bottom(16);
    adding.expired.set_margin_bottom(16);
    for one in adding.parts() {
        sheet.inside.append(&one);
    }

    let title = text(words::RECEIVED_TITLE, "section");
    title.set_margin_top(36);
    sheet.inside.append(&title);
    let received = Rc::new(Field::new(words::RECEIVED, ""));
    sheet.inside.append(&received.widget);
    let (opening, from) = (session.clone(), Rc::downgrade(&received));
    let open = move || {
        let Some(from) = from.upgrade() else { return };
        let secret = links::invitation(&from.input.text(), opening.server());
        from.blame(secret.is_none().then_some(words::RECEIVED_WRONG));
        if let Some(secret) = secret {
            opening.open_link(&secret);
        }
    };
    let entered = open.clone();
    received.input.connect_activate(move |_| entered());
    sheet.inside.append(&button(words::RECEIVED_OPEN, "small", open));

    session.conversations.watch(&adding, |adding, all| adding.arrive(&all));
    let counting = Rc::downgrade(&adding);
    glib::timeout_add_local(Duration::from_secs(1), move || match counting.upgrade() {
        Some(adding) => {
            adding.count();
            glib::ControlFlow::Continue
        }
        None => glib::ControlFlow::Break,
    });
    adding.make();
    sheet.view().keeping((adding, received))
}

impl Adding {
    fn parts(&self) -> [gtk::Widget; 5] {
        [
            self.making.clone().upcast(),
            self.trouble.clone().upcast(),
            self.expired.clone().upcast(),
            self.again.clone().upcast(),
            self.ready.clone().upcast(),
        ]
    }

    fn show(&self, shown: &[&gtk::Widget]) {
        for one in self.parts() {
            one.set_visible(shown.contains(&&one));
        }
    }

    fn make(self: &Rc<Self>) {
        self.until.set(None);
        say(&self.trouble, "");
        self.show(&[self.making.upcast_ref()]);
        let (this, session) = (Rc::downgrade(self), self.session.clone());
        glib::spawn_future_local(async move {
            let made = session.attempt(async |engine| engine.invite().await).await;
            let Some(this) = this.upgrade() else { return };
            match made {
                Ok(made) => {
                    let friends = session.conversations.get();
                    this.known.borrow_mut().get_or_insert_with(|| {
                        let friends = friends.iter().filter(|one| rows::are_friends(one));
                        friends.map(|one| one.id.clone()).collect()
                    });
                    let lasts = Duration::from_secs(u64::try_from(made.expires_in).unwrap_or(0));
                    this.until.set(Some(SystemTime::now() + lasts));
                    this.offer(&format!("{}/#ami/{}", session.server(), made.secret));
                }
                Err(code) => {
                    this.again.set_label(words::RETRY);
                    this.show(&[this.trouble.upcast_ref(), this.again.upcast_ref()]);
                    say(&this.trouble, &sentence(&code));
                }
            }
        });
    }

    fn offer(&self, link: &str) {
        while let Some(old) = self.ready.first_child() {
            self.ready.remove(&old);
        }
        self.ready.append(&text(words::ADD_USE, ""));
        let field = Field::new(words::ADD_LINK, "");
        field.fixed(link);
        self.ready.append(&field.widget);
        let line = adw::WrapBox::builder().child_spacing(14).line_spacing(8).build();
        line.append(&copying(words::ADD_COPY, link.to_owned(), false));
        self.left.set_valign(gtk::Align::Center);
        line.append(&self.left);
        self.ready.append(&line);
        let scan = text(words::ADD_SCAN, "");
        scan.set_margin_top(24);
        scan.set_margin_bottom(16);
        self.ready.append(&scan);
        let code: Drawing = qr(words::ADD_QR, messagerie_app::qr(link));
        self.ready.append(&code);
        self.show(&[self.ready.upcast_ref()]);
        self.count();
    }

    fn count(&self) {
        let Some(until) = self.until.get() else { return };
        let left = until.duration_since(SystemTime::now()).unwrap_or_default();
        if !left.is_zero() {
            let left = i64::try_from(left.as_millis().div_ceil(1000)).unwrap_or(0);
            self.left.set_label(&dates::remaining(left));
            return;
        }
        self.until.set(None);
        self.again.set_label(words::ADD_AGAIN);
        self.show(&[self.expired.upcast_ref(), self.again.upcast_ref()]);
    }

    /// Quand le lien sert, un nouvel ami arrive : autant ouvrir sa discussion.
    fn arrive(&self, all: &[Conversation]) {
        let arrived = {
            let known = self.known.borrow();
            let Some(known) = &*known else { return };
            let new = |one: &&Conversation| rows::are_friends(one) && !known.contains(&one.id);
            all.iter().find(new).map(|one| one.id.clone())
        };
        if let Some(id) = arrived {
            self.session.open_conversation(&id);
        }
    }
}

struct Invited {
    session: Shared,
    title: gtk::Label,
    inside: gtk::Box,
    said: gtk::Label,
    who: gtk::Label,
    trouble: gtk::Label,
    ways: gtk::Box,
    answers: gtk::Box,
    yes: gtk::Button,
    no: gtk::Button,
}

pub fn invited(session: &Shared) -> View {
    let sheet = Sheet::new("");
    let accepting = session.clone();
    let yes = button("", "primary", move || match accepting.invitation.get() {
        Some(Received::Failed { secret, .. }) => accepting.open_link(&secret),
        _ => accepting.accept(false),
    });
    let refusing = session.clone();
    let no = button("", "plain", move || refusing.refuse());
    let answers = column(12);
    answers.append(&yes);
    answers.append(&no);
    let page = Rc::new(Invited {
        session: session.clone(),
        title: sheet.title.clone(),
        inside: sheet.inside.clone(),
        said: text("", ""),
        who: text("", "soft"),
        trouble: problem(),
        ways: ways(session),
        answers,
        yes,
        no,
    });
    page.trouble.set_margin_top(12);
    for one in [&page.said, &page.who, &page.trouble] {
        sheet.inside.append(one);
    }
    for one in [&page.ways, &page.answers] {
        one.set_margin_top(32);
        sheet.inside.append(one);
    }
    session.invitation.watch(&page, |page, _| page.show());
    session.accepting.watch(&page, |page, _| page.show());
    session.account.watch(&page, |page, _| page.show());
    page.show();
    sheet.view().keeping(page)
}

impl Invited {
    fn show(&self) {
        // Répondu : l'écran s'en va.
        let Some(received) = self.session.invitation.get() else { return };
        let stranger = self.session.account.get().is_none();
        let (is_open, gone) = match &received {
            Received::Open { .. } => (true, false),
            Received::Failed { error, .. } => (false, session::is_gone(error)),
            Received::Opening => (false, false),
        };
        let (title, said, who, trouble) = match &received {
            Received::Opening => (words::INVITED_OPENING.to_owned(), None, None, None),
            Received::Open { from, error } => (
                words::invited_title(&from.name),
                stranger.then(|| words::INVITED_SIGN_UP_FIRST.to_owned()),
                Some(words::invited_id(&from.name, &from.id)),
                error.as_deref().map(sentence),
            ),
            Received::Failed { error, .. } => {
                (words::INVITED_FAILED.to_owned(), Some(sentence(error)), None, None)
            }
        };
        self.title.set_label(&title);
        for (place, told) in [(&self.said, said), (&self.who, who)] {
            place.set_visible(told.is_some());
            place.set_label(&told.unwrap_or_default());
        }
        say(&self.trouble, &trouble.unwrap_or_default());
        let is_failed = matches!(received, Received::Failed { .. });
        self.ways.set_visible(is_open && stranger);
        self.yes.set_label(match (is_open, self.session.accepting.get()) {
            (false, _) => words::RETRY,
            (true, true) => words::INVITED_ACCEPTING,
            (true, false) => words::INVITED_ACCEPT,
        });
        self.yes.set_visible(!gone);
        self.no.set_label(if is_open { words::INVITED_REFUSE } else { words::NEXT });
        let appeared = is_failed || (is_open && !stranger);
        if appeared && !self.answers.is_visible() {
            self.answers.set_visible(true);
            // L'écran s'est ouvert avant ses boutons.
            self.inside.child_focus(gtk::DirectionType::TabForward);
        }
        self.answers.set_visible(appeared);
    }
}

struct Card {
    session: Shared,
    id: String,
    title: gtk::Label,
    real: gtk::Box,
    name: gtk::Label,
    checked: gtk::Box,
    digits: gtk::Grid,
    digits_use: gtk::Label,
    timer: gtk::Box,
    timer_use: gtk::Label,
    lasts: Rc<Durations>,
    /// Le réglage que garde le serveur. `None` : pas encore lu.
    kept: Cell<Option<Option<u32>>>,
    trouble: gtk::Label,
    apply: gtk::Button,
    remove: gtk::Button,
}

pub fn card(session: &Shared, id: &str) -> Option<View> {
    let all = session.conversations.get();
    let friend = all.iter().find(|one| one.id == id)?;
    let sheet = Sheet::back(rows::name(friend), session);
    let page = sheet.inside.clone();

    let (real, name) = (column(0), text(&friend.name, ""));
    real.append(&text(words::FRIEND_NAME, "strong"));
    real.append(&name);
    real.set_margin_bottom(12);
    page.append(&real);
    page.append(&text(words::FRIEND_ID, "strong"));
    let theirs = text(&friend.friend, "");
    selectable(&theirs);
    theirs.set_margin_bottom(12);
    page.append(&theirs);

    let form = Rc::new(Form::new(session, Asked::Other));
    let nickname = Field::new(words::FRIEND_NICKNAME, words::FRIEND_NICKNAME_HINT);
    nickname.input.set_text(friend.nickname.as_deref().unwrap_or_default());
    let look = (words::FRIEND_SAVE, words::FRIEND_SAVE, "small");
    let (sending, of) = (form.clone(), id.to_owned());
    page.append(&fill(session, &form, vec![(Entry::Name, nickname)], look, move |texts| {
        let (form, id) = (sending.clone(), of.clone());
        async move {
            let wanted = texts.into_iter().next().unwrap_or_default().trim().to_owned();
            let wanted = (!wanted.is_empty()).then_some(wanted);
            form.submit(async |engine| engine.set_nickname(id, wanted).await).await;
        }
    }));

    let checked = column(0);
    checked.set_margin_top(32);
    checked.append(&text(words::FRIEND_CODE, "section"));
    let digits = gtk::Grid::builder().column_spacing(20).row_spacing(4).build();
    digits.set_margin_top(12);
    digits.set_margin_bottom(12);
    checked.append(&digits);
    let digits_use = text("", "soft");
    checked.append(&digits_use);
    page.append(&checked);

    let card = Rc::new_cyclic(|this: &Weak<Card>| {
        let changed = this.clone();
        let lasts = Durations::new(words::NO_TIMER, &TIMERS, move || {
            if let Some(this) = changed.upgrade() {
                this.offer();
            }
        });
        let applied = this.clone();
        let apply = button(words::APPLY, "small", move || {
            if let Some(this) = applied.upgrade() {
                this.apply();
            }
        });
        let this = this.clone();
        let remove = button("", "danger", move || {
            if let Some(this) = this.upgrade() {
                this.leave();
            }
        });
        remove.set_margin_top(32);
        Card {
            session: session.clone(),
            id: id.to_owned(),
            title: sheet.title.clone(),
            real,
            name,
            checked,
            digits,
            digits_use,
            timer: column(0),
            timer_use: text("", "soft"),
            lasts,
            kept: Cell::default(),
            trouble: problem(),
            apply,
            remove,
        }
    });
    card.timer.set_margin_top(32);
    card.timer_use.set_margin_top(6);
    card.timer_use.set_margin_bottom(8);
    card.trouble.set_margin_top(8);
    card.apply.set_margin_top(12);
    card.timer.append(&text(words::TIMER, "section"));
    card.timer.append(&card.timer_use);
    card.timer.append(&card.lasts.widget);
    card.timer.append(&card.trouble);
    card.timer.append(&card.apply);
    page.append(&card.timer);
    page.append(&card.remove);
    session.conversations.watch(&card, |card, _| card.show());
    card.show();
    Some(sheet.reads().keeping(card))
}

impl Card {
    fn now(&self) -> Option<Conversation> {
        self.session.conversations.get().iter().find(|one| one.id == self.id).cloned()
    }

    fn show(&self) {
        // Retiré, l'écran s'en va.
        let Some(now) = self.now() else { return };
        let name = rows::name(&now);
        self.title.set_label(name);
        self.real.set_visible(now.nickname.is_some());
        self.name.set_label(&now.name);
        let friends = rows::are_friends(&now);
        self.checked.set_visible(friends);
        self.timer.set_visible(friends);
        self.timer_use.set_label(&words::timer_hint(name));
        // Changé, ici ou par l'ami.
        if self.kept.replace(Some(now.lasts)) != Some(now.lasts) {
            self.lasts.fill(now.lasts);
        }
        self.offer();
        self.digits_use.set_label(&words::friend_code_use(name));
        while let Some(old) = self.digits.first_child() {
            self.digits.remove(&old);
        }
        for (at, part) in (0..).zip(now.verification_code.split(' ')) {
            self.digits.attach(&text(part, "digits"), at % 3, at / 3, 1, 1);
        }
        let remove = if friends { words::friend_remove(name) } else { words::FRIEND_ERASE.into() };
        self.remove.set_label(&remove);
    }

    fn offer(&self) {
        let changed = self.kept.get().is_some_and(|kept| kept != self.lasts.value());
        // Avant qu'il parte, le clavier va juste à côté : la page ne bouge pas.
        if !changed && self.apply.has_focus() {
            self.lasts.enter();
        }
        self.apply.set_visible(changed);
    }

    fn apply(self: &Rc<Self>) {
        let (card, wanted) = (self.clone(), self.lasts.value());
        self.session.run(async move |session| {
            let id = card.id.clone();
            let set = session.attempt(async |engine| engine.set_timer(id, wanted).await).await;
            say(&card.trouble, &set.err().map(|code| sentence(&code)).unwrap_or_default());
        });
    }

    fn leave(&self) {
        let Some(now) = self.now() else { return };
        let name = rows::name(&now);
        let (title, said, action) = if rows::are_friends(&now) {
            let said = words::friend_remove_text(name);
            (words::friend_remove_title(name), said, words::FRIEND_REMOVE_ACTION)
        } else {
            let said = words::FRIEND_ERASE_TEXT.to_owned();
            (words::friend_erase_title(name), said, words::FRIEND_ERASE_ACTION)
        };
        let (session, id) = (self.session.clone(), self.id.clone());
        let remove = Answer::new(action, "danger", move || {
            let (session, id) = (session.clone(), id.clone());
            async move { session.attempt(async |engine| engine.remove_friend(id).await).await }
        });
        question::ask(&self.session, &self.remove, &title, &said, words::CANCEL, [remove]);
    }
}
