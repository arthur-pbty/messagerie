//! Le journal numéroté d'une discussion : les changements de clés et les messages.

use messagerie_proto::{
    AccountId, Bytes, ConversationId, DeviceId, MessageId,
    api::{
        ChangeKind, Entries, Entry, EntryKind, ErrorCode, GroupState, History, MessageAccepted,
        NewChange, NewMessage,
    },
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    auth::Session,
    conversations::{account_id, touch},
    error::ApiError,
};

const ENTRIES_AT_ONCE: usize = 200;
const HISTORY_PAGE: usize = 50;

/// Où en est la discussion, pour un compte qui la voit encore.
struct Head {
    friends: bool,
    last_seq: u64,
    last_change: u64,
}

impl Head {
    fn read(db: &Connection, id: &ConversationId, account: &AccountId) -> Result<Self, ApiError> {
        let sql = "SELECT status = 'friends', last_seq, last_change
            FROM participants JOIN conversations ON id = conversation_id
            WHERE id = ?1 AND account_id = ?2 AND status != 'left'";
        let head = db.query_row(sql, params![id.as_bytes(), account.to_string()], |row| {
            Ok(Self { friends: row.get(0)?, last_seq: row.get(1)?, last_change: row.get(2)? })
        });
        Ok(head.optional()?.ok_or(ErrorCode::NotFound)?)
    }

    fn writable(
        db: &Connection,
        id: &ConversationId,
        account: &AccountId,
    ) -> Result<Self, ApiError> {
        let head = Self::read(db, id, account)?;
        if head.friends { Ok(head) } else { Err(ErrorCode::NotFriends.into()) }
    }
}

pub fn group(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
) -> Result<GroupState, ApiError> {
    let Head { last_seq, .. } = Head::read(db, id, account)?;
    let sql = "SELECT group_info FROM conversations WHERE id = ?1";
    let group_info: Option<_> = db.query_row(sql, [id.as_bytes()], |row| row.get(0))?;
    Ok(GroupState { last_seq, group_info: group_info.map(Bytes) })
}

pub fn change(
    db: &Connection,
    id: &ConversationId,
    session: &Session,
    change: &NewChange,
    now: i64,
) -> Result<u64, ApiError> {
    let head = Head::writable(db, id, &session.account_id)?;
    let NewChange { kind, after, mls, group_info, members } = change;
    let (kind, needs_a_group) = match kind {
        ChangeKind::Start => ("start", false),
        ChangeKind::Change => ("change", true),
    };
    if mls.is_some() != needs_a_group {
        return Err(ErrorCode::InvalidRequest.into());
    }
    if *after != head.last_seq || (needs_a_group && head.last_change == 0) {
        return Err(ErrorCode::Outdated.into());
    }
    let seq = append(db, id, session, (kind, None, mls.as_ref()), now)?;
    let sql = "UPDATE conversations SET last_change = ?2, group_info = ?3 WHERE id = ?1";
    db.execute(sql, params![id.as_bytes(), seq, group_info.0])?;
    db.execute("DELETE FROM group_members WHERE conversation_id = ?1", [id.as_bytes()])?;
    let mut insert = db.prepare("INSERT OR IGNORE INTO group_members VALUES (?1, ?2)")?;
    for device in members {
        insert.execute(params![id.as_bytes(), device.as_bytes()])?;
    }
    Ok(seq)
}

pub fn send(
    db: &Connection,
    id: &ConversationId,
    session: &Session,
    message: &NewMessage,
    now: i64,
) -> Result<MessageAccepted, ApiError> {
    let NewMessage { message_id, last_change, mls, copies } = message;
    // Notre réponse s'est perdue, et l'app renvoie le même message.
    let sql = "SELECT seq, created_at FROM entries
        WHERE conversation_id = ?1 AND message_id = ?2 AND account_id = ?3";
    let account = session.account_id.to_string();
    let sent = db.query_row(sql, params![id.as_bytes(), message_id.as_bytes(), account], |row| {
        Ok(MessageAccepted { seq: row.get(0)?, at: row.get(1)? })
    });
    if let Some(sent) = sent.optional()? {
        return Ok(sent);
    }

    let head = Head::writable(db, id, &session.account_id)?;
    if head.last_change == 0 || *last_change != head.last_change || !gone(db, id)?.is_empty() {
        return Err(ErrorCode::Outdated.into());
    }
    if !participants(db, id)?.iter().eq(copies.keys()) {
        return Err(ErrorCode::InvalidRequest.into());
    }
    let seq = append(db, id, session, ("message", Some(message_id), Some(mls)), now)?;
    let mut insert = db.prepare("INSERT INTO copies VALUES (?1, ?2, ?3, ?4)")?;
    for (account, copy) in copies {
        insert.execute(params![id.as_bytes(), seq, account.to_string(), copy.0])?;
    }
    Ok(MessageAccepted { seq, at: now })
}

fn append(
    db: &Connection,
    id: &ConversationId,
    session: &Session,
    (kind, message_id, mls): (&str, Option<&MessageId>, Option<&Bytes>),
    now: i64,
) -> Result<u64, ApiError> {
    let sql = "UPDATE conversations SET last_seq = last_seq + 1 WHERE id = ?1 RETURNING last_seq";
    let seq: u64 = db.query_row(sql, [id.as_bytes()], |row| row.get(0))?;
    let added = db.execute(
        "INSERT INTO entries
            (conversation_id, seq, kind, account_id, device_id, message_id, mls, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT (conversation_id, message_id) DO NOTHING",
        params![
            id.as_bytes(),
            seq,
            kind,
            session.account_id.to_string(),
            session.device_id.as_bytes(),
            message_id.map(MessageId::as_bytes),
            mls.map(|mls| &mls.0),
            now,
        ],
    )?;
    if added == 0 {
        // Le numéro d'un message de l'autre : aucune app honnête ne fait ça.
        return Err(ErrorCode::InvalidRequest.into());
    }
    for account in participants(db, id)? {
        touch(db, id, &account)?;
    }
    Ok(seq)
}

/// Dans l'ordre de leurs ID, comme les copies.
fn participants(db: &Connection, id: &ConversationId) -> rusqlite::Result<Vec<AccountId>> {
    let sql = "SELECT account_id FROM participants WHERE conversation_id = ?1 ORDER BY account_id";
    let mut statement = db.prepare(sql)?;
    let accounts = statement.query_map([id.as_bytes()], |row| account_id(row, 0))?;
    accounts.collect()
}

/// Les membres du groupe déconnectés depuis : ils ne doivent plus rien pouvoir lire.
fn gone(db: &Connection, id: &ConversationId) -> rusqlite::Result<Vec<DeviceId>> {
    let sql = "SELECT device_id FROM group_members WHERE conversation_id = ?1
        AND NOT EXISTS (SELECT 1 FROM devices WHERE devices.id = device_id)";
    let mut statement = db.prepare(sql)?;
    let devices =
        statement.query_map([id.as_bytes()], |row| row.get(0).map(DeviceId::from_bytes))?;
    devices.collect()
}

const COLUMNS: &str =
    "entries.seq, kind, entries.account_id, device_id, message_id, content, created_at";

pub fn entries(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    after: u64,
) -> Result<Entries, ApiError> {
    let Head { last_seq, last_change, .. } = Head::read(db, id, account)?;
    let mut statement = db.prepare(&format!(
        "SELECT {COLUMNS}, mls FROM entries
         LEFT JOIN copies ON copies.conversation_id = entries.conversation_id
            AND copies.seq = entries.seq AND copies.account_id = ?2
         WHERE entries.conversation_id = ?1 AND entries.seq > ?3
         ORDER BY entries.seq LIMIT ?4"
    ))?;
    let place = params![id.as_bytes(), account.to_string(), after, ENTRIES_AT_ONCE + 1];
    let entries = statement.query_map(place, entry)?.collect::<Result<_, _>>()?;
    let (entries, more) = page(entries, ENTRIES_AT_ONCE);
    Ok(Entries { entries, more, last_seq, last_change, gone: gone(db, id)? })
}

pub fn history(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    before: Option<u64>,
) -> Result<History, ApiError> {
    Head::read(db, id, account)?;
    let (entries, more) = page(copied(db, id, account, before, HISTORY_PAGE + 1)?, HISTORY_PAGE);
    Ok(History { entries, more })
}

pub fn latest(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
) -> rusqlite::Result<Option<Entry>> {
    Ok(copied(db, id, account, None, 1)?.pop())
}

/// Les messages dont ce compte a une copie, du plus récent au plus ancien.
fn copied(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    before: Option<u64>,
    limit: usize,
) -> rusqlite::Result<Vec<Entry>> {
    let mut statement = db.prepare(&format!(
        "SELECT {COLUMNS}, NULL FROM copies
         JOIN entries USING (conversation_id, seq)
         WHERE conversation_id = ?1 AND copies.account_id = ?2 AND (?3 IS NULL OR seq < ?3)
         ORDER BY seq DESC LIMIT ?4"
    ))?;
    let place = params![id.as_bytes(), account.to_string(), before, limit];
    statement.query_map(place, entry)?.collect()
}

/// Une entrée demandée en trop dit s'il y a une suite.
fn page(mut entries: Vec<Entry>, length: usize) -> (Vec<Entry>, bool) {
    let more = entries.len() > length;
    entries.truncate(length);
    (entries, more)
}

fn entry(row: &Row<'_>) -> rusqlite::Result<Entry> {
    Ok(Entry {
        seq: row.get(0)?,
        kind: match row.get_ref(1)?.as_str()? {
            "start" => EntryKind::Start,
            "change" => EntryKind::Change,
            _ => EntryKind::Message,
        },
        from: account_id(row, 2)?,
        device_id: DeviceId::from_bytes(row.get(3)?),
        message_id: row.get::<_, Option<_>>(4)?.map(MessageId::from_bytes),
        copy: row.get::<_, Option<_>>(5)?.map(Bytes),
        at: row.get(6)?,
        mls: row.get::<_, Option<_>>(7)?.map(Bytes),
    })
}

/// Lu jusqu'ici. On ne revient jamais en arrière : un autre appareil a pu lire
/// plus loin.
pub fn read(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    seq: u64,
) -> Result<(), ApiError> {
    let seq = seq.min(Head::read(db, id, account)?.last_seq);
    let sql = "UPDATE participants SET read_seq = ?3
        WHERE conversation_id = ?1 AND account_id = ?2 AND read_seq < ?3";
    if db.execute(sql, params![id.as_bytes(), account.to_string(), seq])? > 0 {
        touch(db, id, account)?;
    }
    Ok(())
}
