//! Ce qu'on fait d'un message, et les réglages.

use messagerie_core::{ChangeSettings, Error};
use messagerie_proto::MessageId;

use crate::{
    Draft, Engine, Failure, Message, Settings, StorageUse,
    engine::{conversation, finish, message},
    shown::place,
};

#[uniffi::export]
impl Engine {
    /// Remplace notre réaction, ou la retire sans `emoji`. Comme `edit` et
    /// `delete_for_all`, répond dès que c'est enregistré ici.
    pub async fn react(
        &self,
        id: String,
        to: String,
        emoji: Option<String>,
    ) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            let (id, to) = (conversation(&id)?, message(&to)?);
            soon!(&inside, core => core.react(&id, &to, emoji.as_deref()))?;
            inside.hurry();
            Ok(())
        })
        .await
    }

    /// `reply_to` est celui du message modifié : il ne change pas.
    pub async fn edit(
        &self,
        id: String,
        to: String,
        text: String,
        reply_to: Option<String>,
    ) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            let (id, to) = (conversation(&id)?, message(&to)?);
            let reply_to = reply_to.as_deref().map(message).transpose()?;
            soon!(&inside, core => core.edit(&id, &to, &text, reply_to))?;
            inside.hurry();
            Ok(())
        })
        .await
    }

    pub async fn delete_for_all(&self, id: String, to: String) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            let (id, to) = (conversation(&id)?, message(&to)?);
            soon!(&inside, core => core.delete_for_all(&id, &to))?;
            inside.release(&id.to_string(), Some(&to.to_string()));
            inside.hurry();
            Ok(())
        })
        .await
    }

    /// De tous nos appareils. Demande le réseau.
    pub async fn delete_for_me(&self, id: String, to: String) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            let (id, to) = (conversation(&id)?, message(&to)?);
            repeat!(&inside, core => core.delete_for_me(&id, &to))?;
            inside.release(&id.to_string(), Some(&to.to_string()));
            Ok(())
        })
        .await
    }

    /// Ceux de ces messages qui existent encore, où qu'ils soient dans la discussion.
    pub async fn find(&self, id: String, messages: Vec<String>) -> Result<Vec<Message>, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let id = conversation(&id)?;
            let wanted: Vec<MessageId> =
                messages.iter().map(|one| message(one)).collect::<Result<_, _>>()?;
            let found = repeat!(&inside, core => core.find(&id, &wanted))?;
            Ok(found.iter().map(Message::from).collect())
        })
        .await
    }

    /// Nos messages programmés dans cette discussion, par heure.
    pub async fn scheduled(&self, id: String) -> Result<Vec<Message>, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let id = conversation(&id)?;
            let found = repeat!(&inside, core => core.scheduled(&id))?;
            Ok(found.iter().map(Message::from).collect())
        })
        .await
    }

    /// Ceux que le serveur n'a pas encore. Sans réseau.
    pub async fn scheduled_here(&self, id: String) -> Result<Vec<Message>, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let id = conversation(&id)?;
            let found = soon!(&inside, core => core.scheduled_here(&id))?;
            Ok(found.iter().map(Message::from).collect())
        })
        .await
    }

    /// Remplace un message programmé. Sans heure, il part tout de suite.
    pub async fn reschedule(&self, id: String, to: String, draft: Draft) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            let (id, to, draft) = (conversation(&id)?, message(&to)?, draft.try_into()?);
            once!(&inside, core => core.reschedule(&id, &to, draft))?;
            inside.hurry();
            Ok(())
        })
        .await
    }

    pub async fn unschedule(&self, id: String, to: String) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            let (id, to) = (conversation(&id)?, message(&to)?);
            once!(&inside, core => core.unschedule(&id, &to))?;
            inside.release(&id.to_string(), Some(&to.to_string()));
            Ok(())
        })
        .await
    }

    /// Le temps que dureront les prochains messages, en secondes. Sans lui, ils restent.
    pub async fn set_timer(&self, id: String, lasts: Option<u32>) -> Result<Message, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let id = conversation(&id)?;
            let sent = soon!(&inside, core => core.set_timer(&id, lasts))?;
            inside.hurry();
            Ok(Message::from(&sent))
        })
        .await
    }

    pub async fn settings(&self) -> Result<Settings, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let messagerie_core::Settings { presence, keep } =
                repeat!(&inside, core => core.settings())?;
            Ok(Settings { presence, keep })
        })
        .await
    }

    pub async fn show_presence(&self, presence: bool) -> Result<(), Failure> {
        self.change(ChangeSettings { presence: Some(presence), keep: None }).await
    }

    /// Le temps que le serveur garde nos messages, en secondes. Sans lui, toujours.
    pub async fn keep_messages(&self, keep: Option<u32>) -> Result<(), Failure> {
        self.change(ChangeSettings { presence: None, keep: Some(keep.unwrap_or(0)) }).await
    }

    pub async fn storage_use(&self) -> Result<StorageUse, Failure> {
        let inside = self.0.clone();
        finish(async move {
            let messagerie_core::StorageUse { used, limit } =
                repeat!(&inside, core => core.storage_use())?;
            Ok(StorageUse { used: place(used), limit: place(limit) })
        })
        .await
    }
}

impl Engine {
    async fn change(&self, change: ChangeSettings) -> Result<(), Failure> {
        let inside = self.0.clone();
        finish(async move {
            repeat!(&inside, core => core.change_settings(change))?;
            inside.hurry();
            Ok::<_, Error>(())
        })
        .await
    }
}
