//! Ce que montre chaque ligne des listes, et ce qu'en dit un lecteur d'écran.

use std::rc::Rc;

use messagerie_app::{Content, Conversation, Device, Friendship, Message, Outgoing, State};

use crate::{dates, shelved::Shelved, words};

/// Deux messages aussi proches n'ont qu'une heure pour deux.
const TOGETHER: i64 = 5 * 60;

/// Un message à montrer.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub message: Message,
    /// Reste la même quand le message part : il garde sa place à l'écran.
    pub key: String,
    /// Pas encore enregistré par le moteur.
    pub unsaved: bool,
    /// Il attend l'envoi d'un fichier.
    pub outgoing: Option<Outgoing>,
}

impl Shown {
    /// Montre ce qui attend l'envoi d'un fichier comme un message de plus.
    pub fn leaving(one: &Outgoing) -> Self {
        let content = one.file.clone().map_or(Content::Text, |file| Content::File { file });
        let message = Message {
            id: one.id.clone(),
            seq: None,
            from_me: true,
            at: None,
            text: one.text.clone(),
            content,
            lasts: None,
            edited: false,
            reply_to: one.reply_to.clone(),
            reactions: Vec::new(),
            state: State::Pending,
        };
        Self { outgoing: Some(one.clone()), ..Self::from(message) }
    }
}

impl From<Message> for Shown {
    fn from(message: Message) -> Self {
        Self { key: message.id.clone(), message, unsaved: false, outgoing: None }
    }
}

/// Le message auquel un autre répond, en deux lignes.
#[derive(Clone, Debug, PartialEq)]
pub struct Quote {
    pub id: String,
    /// Absent : introuvable, ou pas encore trouvé.
    pub author: Option<String>,
    /// Vide : pas encore trouvé.
    pub said: String,
}

/// Un emoji sous un message.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub emoji: String,
    pub count: usize,
    pub mine: bool,
    /// Qui l'a mis.
    pub told: String,
}

/// Ce qu'on peut faire d'un message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Deeds {
    /// Y répondre, et y réagir.
    pub answer: bool,
    pub copy: bool,
    pub edit: bool,
    pub save: bool,
    pub delete: bool,
    pub delete_for_all: bool,
}

/// Pour ces erreurs, le même fichier serait refusé de nouveau.
const HOPELESS: [&str; 3] = ["invalid_file", "file_too_large", "not_friends"];

/// Un message, dans la discussion.
#[derive(Clone, Debug, PartialEq)]
pub struct Balloon {
    pub shown: Shown,
    /// Le nom de l'ami.
    pub friend: String,
    /// Le jour, au-dessus du premier message de ce jour.
    pub day: Option<String>,
    /// Le dernier d'une suite : lui seul porte l'heure.
    pub last: bool,
    /// Le dernier de nos messages que l'ami a lu.
    pub read: bool,
    /// Ce à quoi il répond.
    pub quote: Option<Quote>,
    /// Quand il partira, s'il est programmé.
    pub leaves: Option<String>,
    /// Rien ne part pour le moment.
    pub offline: bool,
    /// Sinon, on ne réagit plus.
    pub friends: bool,
    /// Son fichier, s'il en a un.
    pub shelf: Option<Rc<Shelved>>,
}

impl Balloon {
    pub fn mine(&self) -> bool {
        self.shown.message.from_me
    }

    /// Un message que personne n'a écrit : un appel, un réglage, une suppression.
    pub fn is_notice(&self) -> bool {
        !is_written(&self.shown.message)
    }

    /// Ce qui est écrit dedans, sans parler de son fichier.
    pub fn text(&self) -> String {
        match &self.shown.message {
            Message { content: Content::File { .. }, text, .. } => text.clone(),
            message => words::summary(message),
        }
    }

    fn failure(&self) -> Option<&str> {
        self.shown.outgoing.as_ref()?.failure.as_deref()
    }

    pub fn can_retry(&self) -> bool {
        self.failure().is_some_and(|code| !HOPELESS.contains(&code))
    }

    /// L'envoi d'un fichier se voit déjà avancer.
    pub fn waits(&self) -> bool {
        let is_sending = self.shown.outgoing.is_some() && !self.offline;
        self.shown.message.state == State::Pending && !is_sending
    }

    /// L'ami d'abord.
    pub fn marks(&self) -> Vec<Mark> {
        let all = &self.shown.message.reactions;
        let mut marks: Vec<Mark> = Vec::new();
        for one in all {
            if marks.iter().any(|mark| mark.emoji == one.emoji) {
                continue;
            }
            let same = || all.iter().filter(|other| other.emoji == one.emoji);
            let mine = same().any(|other| other.from_me);
            let friend = same().any(|other| !other.from_me).then_some(self.friend.as_str());
            marks.push(Mark {
                emoji: one.emoji.clone(),
                count: same().count(),
                mine,
                told: words::reacted(&one.emoji, friend, mine),
            });
        }
        marks
    }

    /// Entre anciens amis, il ne reste qu'à copier, enregistrer et effacer pour soi.
    pub fn deeds(&self) -> Deeds {
        let message = &self.shown.message;
        // Le serveur ne l'a pas encore : il n'y a rien à en faire.
        if message.seq.is_none() {
            return Deeds::default();
        }
        let content = &message.content;
        let is_alive = self.friends && *content != Content::Deleted;
        let is_told = matches!(content, Content::Call { .. } | Content::Timer { .. });
        Deeds {
            answer: is_alive && !is_told,
            copy: !message.text.is_empty(),
            edit: self.friends && message.from_me && *content == Content::Text,
            save: matches!(content, Content::File { .. }),
            delete: true,
            delete_for_all: is_alive && message.from_me,
        }
    }

    /// Pourquoi il n'est pas parti.
    pub fn trouble(&self) -> Option<&'static str> {
        if let Some(code) = self.failure() {
            return Some(words::error(code, words::Asked::Other));
        }
        match self.shown.message.state {
            State::Refused => Some(words::REFUSED),
            State::Lost => Some(words::LOST_FILE),
            _ => None,
        }
    }

    /// Ce qui est écrit dessous.
    pub fn under(&self) -> Option<String> {
        let Shown { message, unsaved, outgoing, .. } = &self.shown;
        if self.trouble().is_some() {
            return None;
        }
        if self.leaves.is_some() {
            return self.leaves.clone();
        }
        if outgoing.is_some() {
            return self.offline.then(|| words::WAITING.to_owned());
        }
        if self.last && message.state == State::Pending {
            return Some(if *unsaved { words::SAVING } else { words::WAITING }.to_owned());
        }
        let time = message.at.filter(|_| self.last).map(dates::time);
        let edited = message.edited.then(|| words::MESSAGE_EDITED.to_owned());
        let vanishing = message.lasts.filter(|_| self.last);
        let vanishing = vanishing.map(|_| words::MESSAGE_VANISHING.to_owned());
        joined([time, edited, vanishing])
    }

    /// À l'écran, seule la place dit de qui il est.
    pub fn aloud(&self) -> String {
        let author = if self.mine() { words::ME } else { &self.friend };
        let said = words::said(author, &words::summary(&self.shown.message));
        let below = self.trouble().map(str::to_owned).or_else(|| self.under());
        let read = self.read.then(|| words::READ.to_owned());
        let quote = self.quote.as_ref();
        let quote = quote.and_then(|one| Some(words::in_reply_to(one.author.as_ref()?, &one.said)));
        let marks = self.marks().into_iter().map(|one| Some(one.told));
        joined([Some(said), quote, below, read].into_iter().chain(marks)).unwrap_or_default()
    }
}

/// `None` s'il n'y a rien à dire.
fn joined(parts: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    let said: Vec<_> = parts.into_iter().flatten().collect();
    (!said.is_empty()).then(|| said.join(", "))
}

fn is_written(message: &Message) -> bool {
    matches!(message.content, Content::Text | Content::File { .. })
}

type Quoting<'a> = dyn Fn(&str, &str) -> Quote + 'a;
type Shelving<'a> = dyn Fn(&Message) -> Option<Rc<Shelved>> + 'a;

/// Ce que les messages ne disent pas d'eux-mêmes.
#[derive(Default)]
pub struct Around<'a> {
    /// Rien ne part pour le moment.
    pub offline: bool,
    /// Ce qu'on montre de ce message, quand un autre y répond. Reçoit le nom de l'ami.
    pub quote: Option<&'a Quoting<'a>>,
    /// Le fichier d'un message, toujours le même pour un même message.
    pub shelf: Option<&'a Shelving<'a>>,
}

/// Les messages d'une discussion.
pub fn balloons(
    messages: &[Shown],
    with: &Conversation,
    now: i64,
    around: &Around<'_>,
) -> Vec<Balloon> {
    let at = |one: &Shown| one.message.at.unwrap_or(now);
    let days: Vec<_> = messages.iter().map(|one| dates::day(at(one), now)).collect();
    let is_read = |one: &Shown| {
        let seen = one.message.seq.zip(with.friend_read).is_some_and(|(seq, read)| seq <= read);
        one.message.from_me && seen
    };
    let read = messages.iter().rposition(is_read);
    let balloon = |(i, one): (usize, &Shown)| {
        let together = messages.get(i + 1).is_some_and(|next| {
            days[i] == days[i + 1]
                && at(next).saturating_sub(at(one)) < TOGETHER
                && one.message.from_me == next.message.from_me
                && one.message.state == next.message.state
        });
        Balloon {
            shown: one.clone(),
            friend: name(with).to_owned(),
            day: (i == 0 || days[i - 1] != days[i]).then(|| days[i].clone()),
            last: !together,
            read: read == Some(i),
            quote: around
                .quote
                .and_then(|quote| Some(quote(one.message.reply_to.as_ref()?, name(with)))),
            leaves: one
                .outgoing
                .as_ref()
                .and_then(|one| one.at)
                .map(|at| words::will_leave(&dates::moment(at, now))),
            offline: around.offline,
            friends: are_friends(with),
            shelf: around.shelf.and_then(|shelf| shelf(&one.message)),
        }
    };
    messages.iter().enumerate().map(balloon).collect()
}

/// Une discussion, dans la liste.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: String,
    /// L'ID de l'ami.
    pub friend: String,
    pub name: String,
    /// Son ID, si un autre ami est affiché sous le même nom.
    pub same: Option<String>,
    pub preview: Option<String>,
    pub unread: u32,
    pub when: Option<String>,
}

impl Line {
    pub fn aloud(&self) -> String {
        let unread = (self.unread > 0).then(|| words::unread(self.unread));
        let Self { name, same, preview, when, .. } = self.clone();
        joined([Some(name), same, unread, preview, when]).unwrap_or_default()
    }
}

/// Les discussions. `typing` : celles où l'ami est en train d'écrire.
pub fn lines(all: &[Conversation], typing: &[String], now: i64) -> Vec<Line> {
    let line = |one: &Conversation| {
        let twin = all.iter().any(|other| other.id != one.id && name(other) == name(one));
        let last = one.last.as_ref();
        let is_typing = typing.contains(&one.id);
        Line {
            id: one.id.clone(),
            friend: one.friend.clone(),
            name: name(one).to_owned(),
            same: twin.then(|| one.friend.clone()),
            preview: if is_typing { Some(words::TYPING.to_owned()) } else { last.map(preview) },
            unread: one.unread,
            when: last.and_then(|last| last.at).map(|at| dates::short(at, now)),
        }
    };
    all.iter().map(line).collect()
}

fn preview(message: &Message) -> String {
    if matches!(message.state, State::Refused | State::Lost) {
        return words::CONVERSATIONS_REFUSED.to_owned();
    }
    let said = words::summary(message);
    let said =
        if message.from_me && is_written(message) { words::said(words::ME, &said) } else { said };
    said.lines().collect::<Vec<_>>().join(" ")
}

/// Un appareil du compte.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceLine {
    pub id: String,
    pub name: String,
    pub seen: String,
    pub current: bool,
    pub verified: bool,
}

pub fn devices(all: &[Device], now: i64) -> Vec<DeviceLine> {
    let line = |one: &Device| DeviceLine {
        id: one.id.clone(),
        name: one.name.clone().unwrap_or_else(|| words::ACCOUNT_UNKNOWN_DEVICE.to_owned()),
        seen: if one.current {
            words::ACCOUNT_CURRENT.to_owned()
        } else {
            dates::last_seen(one.last_seen_at, now)
        },
        current: one.current,
        verified: one.verified,
    };
    all.iter().map(line).collect()
}

/// Un message programmé.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub message: Message,
    pub moment: String,
    pub text: String,
    /// Pourquoi il ne partira pas.
    pub trouble: Option<&'static str>,
    /// Ce qu'il attend.
    pub waits: Option<&'static str>,
    /// Sinon, il ne reste qu'à le supprimer.
    pub can_change: bool,
}

pub fn planned(all: &[Message], now: i64, friends: bool) -> Vec<Planned> {
    let one = |one: &Message| Planned {
        message: one.clone(),
        moment: dates::capitalized(&dates::moment(one.at.unwrap_or(now), now)),
        text: words::summary(one),
        trouble: match one.state {
            State::Missed => Some(words::SCHEDULE_MISSED),
            State::Refused => Some(words::SCHEDULE_REFUSED),
            State::Lost => Some(words::LOST_FILE),
            _ => None,
        },
        waits: (one.state == State::Pending).then_some(words::SCHEDULE_PENDING),
        can_change: friends && one.state != State::Lost,
    };
    all.iter().map(one).collect()
}

/// Le nom sous lequel la personne connaît son ami.
pub fn name(one: &Conversation) -> &str {
    one.nickname.as_deref().unwrap_or(&one.name)
}

pub fn are_friends(one: &Conversation) -> bool {
    one.friendship == Friendship::Friends
}
