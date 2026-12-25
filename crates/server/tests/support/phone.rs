//! Une vraie app sur un appareil, avec son écran.

use std::collections::{BTreeMap, BTreeSet};

use messagerie_core::{
    Body, Change, Changed, Client, Draft, Error, Message, Method, Request, SendState,
};
use messagerie_proto::{AccountId, ConversationId, MessageId};

use super::{Disk, Link, TestServer, open};

pub const PASSWORD: &str = "trois chats dorment";

/// Un appareil, et ce que son écran montre.
pub struct Phone {
    pub link: Link,
    pub disk: Disk,
    pub app: Client<Link, Disk>,
    pub screen: BTreeMap<ConversationId, Vec<Message>>,
    /// L'app vient de s'ouvrir : rien n'est encore affiché.
    pub blank: bool,
    /// Les messages que cette personne n'a pas encore vus partir.
    pub waiting: BTreeSet<MessageId>,
}

impl Phone {
    pub async fn new(server: &TestServer) -> Self {
        let (link, disk) = (Link::new(server.visitor("203.0.113.1")), Disk::default());
        let app = open(link.clone(), &disk).await;
        let (screen, waiting) = (BTreeMap::new(), BTreeSet::new());
        Self { link, disk, app, screen, blank: false, waiting }
    }

    pub async fn new_account(server: &TestServer, name: &str) -> Self {
        let mut phone = Self::new(server).await;
        phone.app.register(name, PASSWORD, "Chrome").await.unwrap();
        phone
    }

    /// Un autre appareil du même compte.
    pub async fn second(&self, server: &TestServer) -> Self {
        let mut phone = Self::new(server).await;
        phone.login(self.account()).await;
        phone
    }

    pub async fn login(&mut self, account: AccountId) {
        self.app.login(&account.to_string(), PASSWORD, "Safari").await.unwrap();
    }

    pub fn account(&self) -> AccountId {
        self.app.account().unwrap().account_id
    }

    /// L'app est fermée, puis rouverte.
    pub async fn reopen(&mut self) {
        self.app = open(self.link.clone(), &self.disk).await;
        self.screen.clear();
        self.blank = true;
    }

    /// Fait tout ce qu'il y a à faire, comme l'interface quand elle est réveillée.
    pub async fn sync(&mut self) -> Result<(), Error> {
        for _ in 0..200 {
            let update = self.app.sync().await?;
            let before = self.screen.clone();
            for id in update.reload {
                self.load(&id).await?;
            }
            for (id, message) in update.messages {
                self.show(&id, message);
            }
            for (id, change) in update.changes {
                self.change(&id, &change);
            }
            let quiet = !update.more && self.screen == before;
            if quiet && self.blank {
                let shown = self.app.conversations();
                for id in shown.iter().map(|shown| shown.id).collect::<Vec<_>>() {
                    self.load(&id).await?;
                }
                self.blank = false;
            } else if quiet {
                return Ok(());
            }
        }
        panic!("cet appareil n'arrive pas au repos");
    }

    /// Toute la discussion, page par page.
    pub async fn load(&mut self, id: &ConversationId) -> Result<(), Error> {
        let mut page = self.app.messages(id, None).await?;
        let mut messages = page.messages;
        while page.more {
            page = self.app.messages(id, messages[0].seq).await?;
            messages.splice(0..0, page.messages);
        }
        messages.iter().for_each(|message| self.follow(message));
        self.screen.insert(*id, messages);
        Ok(())
    }

    pub fn follow(&mut self, message: &Message) {
        if message.from_me {
            match message.state {
                SendState::Pending => drop(self.waiting.insert(message.id)),
                _ => drop(self.waiting.remove(&message.id)),
            }
        }
    }

    pub fn change(&mut self, id: &ConversationId, change: &Change) {
        let shown = self.screen.get_mut(id).into_iter().flatten();
        shown.filter(|shown| shown.id == change.message).for_each(|shown| change.apply(shown));
    }

    pub fn show(&mut self, id: &ConversationId, message: Message) {
        self.follow(&message);
        let messages = self.screen.entry(*id).or_default();
        messages.retain(|shown| shown.id != message.id);
        messages.push(message);
        messages.sort_by_key(|message| message.seq.unwrap_or(u64::MAX));
    }

    pub async fn write(&mut self, id: &ConversationId, text: &str) {
        self.reply(id, text, None).await;
    }

    pub async fn reply(&mut self, id: &ConversationId, text: &str, to: Option<MessageId>) {
        let draft = Draft { reply_to: to, ..text.into() };
        let message = self.app.compose(id, draft).await.unwrap();
        self.show(id, message);
    }

    /// Le message affiché qui contient ce texte.
    pub fn find(&self, id: &ConversationId, text: &str) -> MessageId {
        let is_it = |message: &&Message| matches!(&message.body, Body::Text { text: shown, .. } if shown == text);
        self.screen[id].iter().find(is_it).unwrap().id
    }

    /// Ces trois-là se voient tout de suite, sans attendre l'envoi.
    pub async fn react(&mut self, id: &ConversationId, to: MessageId, emoji: Option<&str>) {
        self.app.react(id, &to, emoji).await.unwrap();
        self.did(id, to, Changed::Reaction(emoji.map(str::to_owned)));
    }

    pub async fn edit(&mut self, id: &ConversationId, to: MessageId, text: &str) {
        self.app.edit(id, &to, text, None).await.unwrap();
        self.did(id, to, Changed::Edited(text.to_owned()));
    }

    pub async fn delete(&mut self, id: &ConversationId, to: MessageId) {
        self.app.delete_for_all(id, &to).await.unwrap();
        self.did(id, to, Changed::Deleted);
    }

    pub fn did(&mut self, id: &ConversationId, message: MessageId, what: Changed) {
        self.change(id, &Change { message, from_me: true, what });
    }

    /// Écrit et envoie.
    pub async fn send(&mut self, id: &ConversationId, text: &str) {
        self.write(id, text).await;
        self.sync().await.unwrap();
    }

    pub fn texts(&self, id: &ConversationId) -> Vec<String> {
        self.screen.get(id).into_iter().flatten().map(text).collect()
    }

    /// Les demandes qui changent quelque chose sur le serveur.
    pub fn posts(&self) -> Vec<String> {
        let posts = self.link.sent().into_iter();
        posts.filter(|sent| sent.method == Method::Post).map(|sent| sent.path).collect()
    }
}

pub fn side(from_me: bool) -> char {
    if from_me { '>' } else { '<' }
}

/// « > » pour moi, « < » pour l'autre, puis l'état s'il n'est pas envoyé, et les
/// réactions : « > oui (modifié) <👍 ».
pub fn text(message: &Message) -> String {
    let from = side(message.from_me);
    let body = match &message.body {
        Body::Text { text, edited: false } => text,
        Body::Text { text, edited: true } => &format!("{text} (modifié)"),
        Body::File { file, text } => &format!("[{}] {text}", file.name),
        Body::Timer { lasts } => &format!("[durée {lasts:?}]"),
        Body::Call { video, outcome } => &format!("[appel {video} {outcome:?}]"),
        Body::Deleted => "[supprimé]",
        Body::Unknown => "[inconnu]",
        Body::Unreadable => "[illisible]",
    };
    let state = match message.state {
        SendState::Sent => "",
        SendState::Pending => " (en attente)",
        SendState::Refused => " (refusé)",
        SendState::Lost => " (perdu)",
        SendState::Scheduled | SendState::Missed => panic!("sa place est à part"),
    };
    assert_eq!(message.seq.is_some(), message.state == SendState::Sent);
    assert_eq!(message.at.is_some(), message.state == SendState::Sent);
    // L'auteur d'abord : le même ordre, vu des deux comptes.
    let mut reactions = message.reactions.clone();
    reactions.sort_by_key(|reaction| reaction.from_me != message.from_me);
    let reactions = reactions.iter();
    let reactions: Vec<_> = reactions
        .map(|reaction| format!(" {}{}", side(reaction.from_me), reaction.emoji))
        .collect();
    format!("{from} {body}{state}{}", reactions.concat())
}

/// Le même écran, vu de l'autre compte.
pub fn seen_by_the_other(texts: &[String]) -> Vec<String> {
    let flip = |letter| match letter {
        '>' => '<',
        '<' => '>',
        letter => letter,
    };
    texts.iter().map(|text| text.chars().map(flip).collect()).collect()
}

pub async fn befriend(inviter: &mut Phone, invited: &mut Phone) -> ConversationId {
    let secret = inviter.app.invite().await.unwrap().secret;
    invited.app.open_invitation(&secret).await.unwrap();
    invited.app.accept_invitation().await.unwrap()
}

/// Léa et Zoé, amies, avec un appareil chacune.
pub async fn friends(server: &TestServer) -> (Phone, Phone, ConversationId) {
    let mut lea = Phone::new_account(server, "Léa").await;
    let mut zoe = Phone::new_account(server, "Zoé").await;
    let id = befriend(&mut lea, &mut zoe).await;
    settle(&mut [&mut lea, &mut zoe]).await;
    (lea, zoe, id)
}

/// Laisse chacun apprendre ce que les autres viennent de faire.
pub async fn settle(phones: &mut [&mut Phone]) {
    for _ in 0..3 {
        for phone in phones.iter_mut() {
            phone.sync().await.unwrap();
        }
    }
}

/// Les deux peuvent s'écrire, et chacun lit l'autre.
pub async fn they_can_talk(lea: &mut Phone, zoe: &mut Phone, id: &ConversationId, about: &str) {
    lea.send(id, &format!("{about}, ça va ?")).await;
    zoe.sync().await.unwrap();
    zoe.send(id, &format!("{about}, oui")).await;
    lea.sync().await.unwrap();
    let expected = [format!("> {about}, ça va ?"), format!("< {about}, oui")];
    assert!(lea.texts(id).ends_with(&expected), "{:?}", lea.texts(id));
    assert!(zoe.texts(id).ends_with(&seen_by_the_other(&expected)), "{:?}", zoe.texts(id));
    assert_eq!(seen_by_the_other(&lea.texts(id)), zoe.texts(id));
}

pub fn is_message(request: &Request) -> bool {
    request.method == Method::Post && request.path.ends_with("/messages")
}

pub fn is_change(request: &Request) -> bool {
    request.method == Method::Post && request.path.ends_with("/changes")
}

pub fn everything(_: &Request) -> bool {
    true
}

pub fn count(server: &TestServer, condition: &str) -> i64 {
    let sql = format!("SELECT count(*) FROM entries WHERE {condition}");
    server.database().query_row(&sql, [], |row| row.get(0)).unwrap()
}
