//! Ce qui part d'une discussion ouverte.

use std::rc::Rc;

use messagerie_app::{Draft, Failure, Message, Post, What};

use crate::{
    discussion::Discussion,
    rows::Shown,
    session::Session,
    writing::{Chosen, Writing},
};

const MOST_SCHEDULED: usize = 100;

/// Ce que le moteur accepte dans un message.
const LONGEST: usize = 4_000;

/// Le code de l'erreur. Ce qui était écrit et choisi est alors revenu.
type Sent = Result<(), String>;

pub struct Composer {
    session: Rc<Session>,
    discussion: Rc<Discussion>,
    id: String,
    pub writing: Rc<Writing>,
}

impl Composer {
    pub fn new(session: &Rc<Session>, discussion: &Rc<Discussion>, id: &str) -> Self {
        Self {
            session: session.clone(),
            discussion: discussion.clone(),
            id: id.to_owned(),
            writing: session.draft(id),
        }
    }

    pub async fn send(&self) -> Sent {
        let sent = async {
            if self.writing.chosen.get().is_empty() {
                self.send_text().await
            } else {
                self.send_files(None).await
            }
        };
        self.session.unbroken(sent).await
    }

    async fn send_text(&self) -> Sent {
        let (text, reply_to) = (self.writing.text.get(), self.writing.reply_to.get());
        if text.trim().is_empty() {
            return Ok(());
        }
        self.empty();
        self.session.sent(&self.id);
        let draft = self.draft(&text, reply_to.clone(), None);
        let id = self.id.clone();
        let sent = self.session.ask(async |engine| engine.send(id, draft).await);
        let sent = self.discussion.send(&text, reply_to.clone(), sent).await;
        sent.map_err(|Failure::Refused { code }| {
            self.give_back(&text, reply_to);
            code
        })
    }

    fn draft(&self, text: &str, reply_to: Option<String>, at: Option<i64>) -> Draft {
        Draft { text: text.to_owned(), file: None, reply_to, at }
    }

    fn empty(&self) {
        self.writing.text.set(String::new());
        self.writing.reply_to.set(None);
    }

    fn give_back(&self, text: &str, reply_to: Option<String>) {
        self.writing.give_back(text);
        self.answer_again(reply_to);
    }

    fn answer_again(&self, reply_to: Option<String>) {
        if self.writing.reply_to.get().is_none() {
            self.writing.reply_to.set(reply_to);
        }
    }

    /// Devant ce que la personne a choisi depuis.
    fn choose_again(&self, mut files: Vec<Rc<Chosen>>) {
        files.extend(self.writing.chosen.get());
        self.writing.chosen.set(files);
    }

    /// Un seul fichier part avec le texte. Plusieurs partent un par un, puis le texte.
    async fn send_files(&self, at: Option<i64>) -> Sent {
        let writing = &self.writing;
        if writing.leaving.get() {
            return Err("files_preparing".to_owned());
        }
        let files = writing.chosen.get();
        let is_unreadable =
            |one: &Rc<Chosen>| one.ready.get().is_some_and(|ready| ready.unreadable);
        let warned: Vec<_> = files.iter().map(is_unreadable).collect();
        let mut ready = Vec::new();
        writing.leaving.set(true);
        for one in &files {
            ready.extend(one.wait().await);
        }
        writing.leaving.set(false);
        // Entre-temps, un fichier refusé ou retiré : la personne décide à nouveau. Ou elle
        // n'a pas pu lire l'avertissement avant d'appuyer sur « Envoyer ».
        let is_changed = writing.chosen.get() != files || ready.len() < files.len();
        let surprises = files.iter().zip(warned).any(|(one, warned)| is_unreadable(one) && !warned);
        if is_changed || surprises {
            let failure = files.iter().find_map(|one| one.failure.get());
            return Err(failure.unwrap_or_else(|| "files_changed".to_owned()));
        }
        // Lu seulement maintenant : elle a pu écrire pendant la préparation.
        let text = writing.text.get().trim().to_owned();
        if text.chars().count() > LONGEST {
            return Err("invalid_message".to_owned());
        }
        let reply_to = writing.reply_to.get();
        writing.chosen.set(Vec::new());
        self.empty();
        let is_alone = ready.len() == 1;
        let mut answered = reply_to.clone();
        let mut posts: Vec<_> = ready
            .into_iter()
            .map(|one| Post {
                text: if is_alone { text.clone() } else { String::new() },
                file: Some(one.file),
                reply_to: answered.take(),
                at,
            })
            .collect();
        if !is_alone && !text.is_empty() {
            posts.push(Post { text: text.clone(), file: None, reply_to: None, at });
        }
        let id = self.id.clone();
        let sent = self.session.attempt(async |engine| engine.post(id, posts).await).await;
        if sent.is_ok() {
            self.session.sent(&self.id);
        } else {
            // Rien n'est parti : tout revient, devant la suite.
            self.choose_again(files);
            self.give_back(&text, reply_to);
        }
        sent
    }

    /// Un message vocal part tout seul. Ce qui était écrit ou choisi attend.
    pub async fn speak(&self, voice: Rc<Chosen>) -> Sent {
        let spoken = async {
            let reply_to = self.writing.reply_to.get();
            self.writing.reply_to.set(None);
            let Some(ready) = voice.wait().await else {
                self.answer_again(reply_to);
                return Err(voice.failure.get().unwrap_or_default());
            };
            let post = Post {
                text: String::new(),
                file: Some(ready.file),
                reply_to: reply_to.clone(),
                at: None,
            };
            let id = self.id.clone();
            let sent = self.session.attempt(async |engine| engine.post(id, vec![post]).await).await;
            if sent.is_ok() {
                self.session.sent(&self.id);
            } else {
                // Il n'est pas parti : à envoyer de nouveau, ou à retirer.
                self.choose_again(vec![voice]);
                self.answer_again(reply_to);
            }
            sent
        };
        self.session.unbroken(spoken).await
    }

    /// `at` : l'heure à laquelle il partira.
    pub async fn schedule(&self, at: i64) -> Sent {
        let scheduled = async {
            let (text, reply_to) = (self.writing.text.get(), self.writing.reply_to.get());
            let files = self.writing.chosen.get().len();
            let count = files.max(1) + usize::from(files > 1 && !text.trim().is_empty());
            let all = self.session.conversations.get();
            let before: usize = all.iter().map(|one| one.scheduled as usize).sum();
            if before + count > MOST_SCHEDULED {
                return Err("schedule_too_many".to_owned());
            }
            if files > 0 {
                return self.send_files(Some(at)).await;
            }
            let (id, draft) = (self.id.clone(), self.draft(&text, reply_to, Some(at)));
            self.session.attempt(async |engine| engine.send(id, draft).await).await?;
            self.empty();
            Ok(())
        };
        self.session.unbroken(scheduled).await
    }

    pub async fn edit(&self, message: &Message, text: &str) -> Sent {
        let what = What::Edited { text: text.to_owned() };
        self.change(message, what).await
    }

    /// Sans emoji, retire notre réaction.
    pub async fn react(&self, message: &Message, emoji: Option<&str>) -> Sent {
        self.change(message, What::Reaction { emoji: emoji.map(str::to_owned) }).await
    }

    pub async fn delete_for_all(&self, message: &Message) -> Sent {
        self.change(message, What::Deleted).await
    }

    /// De tous nos appareils.
    pub async fn delete_for_me(&self, message: &Message) -> Sent {
        let (id, to) = (self.id.clone(), message.id.clone());
        self.session.attempt(async |engine| engine.delete_for_me(id, to).await).await?;
        self.discussion.forget(&message.id);
        Ok(())
    }

    /// Ce changement se voit tout de suite. S'il échoue, il se défait.
    async fn change(&self, message: &Message, what: What) -> Sent {
        let (id, to, reply_to) = (self.id.clone(), message.id.clone(), message.reply_to.clone());
        let asked = what.clone();
        let save = self.session.ask(async |engine| match asked {
            What::Edited { text } => engine.edit(id, to, text, reply_to).await,
            What::Reaction { emoji } => engine.react(id, to, emoji).await,
            What::Deleted => engine.delete_for_all(id, to).await,
        });
        let changed = self.discussion.change(&message.id, what, save);
        let changed = self.session.unbroken(changed).await;
        changed.map_err(|Failure::Refused { code }| code)
    }

    /// Retire un message qui n'est pas parti.
    pub async fn discard(&self, shown: &Shown) -> Sent {
        if let Some(outgoing) = &shown.outgoing {
            let one = outgoing.id.clone();
            // Trop tard, il est parti : rendre son texte le ferait envoyer deux fois.
            if self.session.attempt(async |engine| Ok(engine.cancel(one))).await? {
                self.writing.give_back(&outgoing.text);
            }
            return Ok(());
        }
        let (id, refused) = (self.id.clone(), shown.message.id.clone());
        self.session.attempt(async |engine| engine.discard(id, refused).await).await?;
        self.writing.give_back(&shown.message.text);
        self.discussion.forget(&shown.message.id);
        Ok(())
    }

    /// Renvoie un fichier qui n'est pas parti.
    pub async fn retry(&self, outgoing: &str) -> Sent {
        let one = outgoing.to_owned();
        let again = async |engine: std::sync::Arc<messagerie_app::Engine>| {
            engine.retry(one);
            Ok(())
        };
        self.session.attempt(again).await
    }
}
