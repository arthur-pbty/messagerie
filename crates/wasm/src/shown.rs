//! Ce que `web/src/core/types.ts` décrit, en JSON.

use messagerie_core::{Body, Conversation, Invited, Message, SendState, Status, Update};
use serde_json::{Value, json};

pub fn invited(invited: &Invited) -> Value {
    json!({ "secret": invited.secret, "id": invited.account_id, "name": invited.name })
}

pub fn conversation(conversation: &Conversation) -> Value {
    json!({
        "id": conversation.id,
        "friend": conversation.friend,
        "status": match conversation.status {
            Status::Friends => "friends",
            Status::Deleted => "deleted",
            // Une discussion quittée n'est jamais montrée.
            Status::Removed | Status::Left => "removed",
        },
        "name": conversation.name,
        "nickname": conversation.nickname,
        "unread": conversation.unread,
        "last": conversation.last.as_ref().map(message),
        "verificationCode": conversation.verification_code,
    })
}

pub fn message(message: &Message) -> Value {
    let (kind, text) = match &message.body {
        Body::Text(text) => ("text", text.as_str()),
        Body::Unknown => ("unknown", ""),
        Body::Unreadable => ("unreadable", ""),
    };
    json!({
        "id": message.id,
        "seq": message.seq,
        "fromMe": message.from_me,
        "at": message.at,
        "kind": kind,
        "text": text,
        "state": match message.state {
            SendState::Sent => "sent",
            SendState::Pending => "pending",
            SendState::Refused => "refused",
        },
    })
}

pub fn update(update: &Update) -> Value {
    let messages = update.messages.iter();
    let messages = messages.map(|(id, new)| json!({ "conversation": id, "message": message(new) }));
    json!({
        "messages": messages.collect::<Vec<_>>(),
        "reload": update.reload,
        "more": update.more,
    })
}
