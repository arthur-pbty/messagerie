//! Ce que montre chaque ligne des listes, et ce qu'en dit un lecteur d'écran.

use messagerie_app::{Content, Conversation, Device, Friendship, Message, State};

use crate::{dates, words};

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
}

impl From<Message> for Shown {
    fn from(message: Message) -> Self {
        Self { key: message.id.clone(), message, unsaved: false }
    }
}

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
}

impl Balloon {
    pub fn mine(&self) -> bool {
        self.shown.message.from_me
    }

    /// Un message que personne n'a écrit : un appel, un réglage, une suppression.
    pub fn is_notice(&self) -> bool {
        !is_written(&self.shown.message)
    }

    /// Pourquoi il n'est pas parti.
    pub fn trouble(&self) -> Option<&'static str> {
        match self.shown.message.state {
            State::Refused => Some(words::REFUSED),
            State::Lost => Some(words::LOST_FILE),
            _ => None,
        }
    }

    /// Ce qui est écrit dessous.
    pub fn under(&self) -> Option<String> {
        let Shown { message, unsaved, .. } = &self.shown;
        if self.trouble().is_some() {
            return None;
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
        joined([Some(said), below, read]).unwrap_or_default()
    }
}

/// `None` s'il n'y a rien à dire.
fn joined<const N: usize>(parts: [Option<String>; N]) -> Option<String> {
    let said: Vec<_> = parts.into_iter().flatten().collect();
    (!said.is_empty()).then(|| said.join(", "))
}

fn is_written(message: &Message) -> bool {
    matches!(message.content, Content::Text | Content::File { .. })
}

/// Les messages d'une discussion.
pub fn balloons(messages: &[Shown], with: &Conversation, now: i64) -> Vec<Balloon> {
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

/// Le nom sous lequel la personne connaît son ami.
pub fn name(one: &Conversation) -> &str {
    one.nickname.as_deref().unwrap_or(&one.name)
}

pub fn are_friends(one: &Conversation) -> bool {
    one.friendship == Friendship::Friends
}
