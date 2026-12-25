//! Ce que `web/src/core/types.ts` décrit, en JSON.

use messagerie_core::{
    Body, Change, Changed, Conversation, Heard, Invited, Message, Outcome, SendState, Status,
    Update,
};
use messagerie_proto::ConversationId;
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
        "scheduled": conversation.scheduled,
        "lasts": conversation.lasts,
        "friendRead": conversation.friend_read,
        "last": conversation.last.as_ref().map(message),
        "verificationCode": conversation.verification_code,
    })
}

pub fn message(message: &Message) -> Value {
    let (kind, text) = match &message.body {
        Body::Text { text, .. } => ("text", text.as_str()),
        Body::File { text, .. } => ("file", text.as_str()),
        Body::Call { .. } => ("call", ""),
        Body::Timer { .. } => ("timer", ""),
        Body::Deleted => ("deleted", ""),
        Body::Unknown => ("unknown", ""),
        Body::Unreadable => ("unreadable", ""),
    };
    let file = match &message.body {
        Body::File { file, .. } => Some(file),
        _ => None,
    };
    let call = match &message.body {
        Body::Call { video, outcome } => {
            let (outcome, seconds) = match outcome {
                Outcome::Missed => ("missed", 0),
                Outcome::Declined => ("declined", 0),
                Outcome::Answered { seconds } => ("answered", *seconds),
            };
            Some(json!({ "video": video, "outcome": outcome, "seconds": seconds }))
        }
        _ => None,
    };
    let reactions = message.reactions.iter();
    let reactions =
        reactions.map(|reaction| json!({ "fromMe": reaction.from_me, "emoji": reaction.emoji }));
    json!({
        "id": message.id,
        "seq": message.seq,
        "fromMe": message.from_me,
        "at": message.at,
        "kind": kind,
        "text": text,
        "file": file,
        "call": call,
        "timer": match message.body {
            Body::Timer { lasts } => lasts,
            _ => None,
        },
        "lasts": message.lasts,
        "edited": matches!(message.body, Body::Text { edited: true, .. }),
        "replyTo": message.reply_to,
        "reactions": reactions.collect::<Vec<_>>(),
        "state": match message.state {
            SendState::Sent => "sent",
            SendState::Pending => "pending",
            SendState::Refused => "refused",
            SendState::Lost => "lost",
            SendState::Scheduled => "scheduled",
            SendState::Missed => "missed",
        },
    })
}

fn change(conversation: &ConversationId, change: &Change) -> Value {
    let Change { message, from_me, what } = change;
    let mut shown = match what {
        Changed::Reaction(emoji) => json!({ "kind": "reaction", "emoji": emoji }),
        Changed::Edited(text) => json!({ "kind": "edited", "text": text }),
        Changed::Deleted => json!({ "kind": "deleted" }),
    };
    shown["message"] = json!(message);
    shown["fromMe"] = json!(from_me);
    json!({ "conversation": conversation, "change": shown })
}

pub fn heard(heard: &Heard) -> Value {
    let Heard { conversation, call, from_me, device, signal } = heard;
    json!({
        "conversation": conversation,
        "call": call,
        "fromMe": from_me,
        "device": device,
        "signal": signal,
    })
}

pub fn update(update: &Update) -> Value {
    let messages = update.messages.iter();
    let messages = messages.map(|(id, new)| json!({ "conversation": id, "message": message(new) }));
    json!({
        "messages": messages.collect::<Vec<_>>(),
        "changes": update.changes.iter().map(|(id, new)| change(id, new)).collect::<Vec<_>>(),
        "reload": update.reload,
        "more": update.more,
    })
}
