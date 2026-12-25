//! Le journal numéroté d'une discussion : les changements de clés et les messages.

use std::collections::BTreeMap;

use messagerie_proto::{
    AccountId, Bytes, ConversationId, DeviceId, MessageId,
    api::{
        About, ChangeKind, Entries, Entry, EntryKind, ErrorCode, GroupState, History, LONGEST_LIFE,
        MessageAccepted, NewChange, NewMessage,
    },
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    amend,
    auth::Session,
    conversations::{account_id, show_presence, touch},
    error::ApiError,
    files, push,
};

const ENTRIES_AT_ONCE: usize = 200;
const HISTORY_PAGE: usize = 50;
/// Messages cherchés un par un, d'un coup.
const FOUND_AT_ONCE: usize = 50;

/// Où en est la discussion, pour un compte qui la voit encore.
pub struct Head {
    friends: bool,
    last_seq: u64,
    last_change: u64,
}

impl Head {
    pub fn read(
        db: &Connection,
        id: &ConversationId,
        account: &AccountId,
    ) -> Result<Self, ApiError> {
        let sql = "SELECT status = 'friends', last_seq, last_change
            FROM participants JOIN conversations ON id = conversation_id
            WHERE id = ?1 AND account_id = ?2 AND status != 'left'";
        let head = db.query_row(sql, params![id.as_bytes(), account.to_string()], |row| {
            Ok(Self { friends: row.get(0)?, last_seq: row.get(1)?, last_change: row.get(2)? })
        });
        Ok(head.optional()?.ok_or(ErrorCode::NotFound)?)
    }

    /// Écrire ici demande d'être encore amis.
    pub fn writable(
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
    let new = New { kind, message: None, about: None, mls: mls.as_ref(), lasts: None };
    let seq = append(db, id, author(session), new, now)?;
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
    let NewMessage { message_id, last_change, mls, copies, about, file, timer, quiet } = message;
    // Notre réponse s'est perdue, et l'app renvoie le même message.
    let sql = "SELECT seq, created_at, lasts FROM entries
        WHERE conversation_id = ?1 AND message_id = ?2 AND account_id = ?3";
    let account = session.account_id.to_string();
    let sent = db.query_row(sql, params![id.as_bytes(), message_id.as_bytes(), account], |row| {
        Ok(MessageAccepted { seq: row.get(0)?, at: row.get(1)?, lasts: row.get(2)? })
    });
    if let Some(sent) = sent.optional()? {
        return Ok(sent);
    }

    let head = Head::writable(db, id, &session.account_id)?;
    if head.last_change == 0 || *last_change != head.last_change || !gone(db, id)?.is_empty() {
        return Err(ErrorCode::Outdated.into());
    }
    let carried_by_a_change = about.is_some() && file.is_some();
    let strange_timer =
        timer.is_some_and(|timer| timer > LONGEST_LIFE || about.is_some() || file.is_some());
    if carried_by_a_change || strange_timer || !participants(db, id)?.iter().eq(copies.keys()) {
        return Err(ErrorCode::InvalidRequest.into());
    }
    let lasts = match (about, timer) {
        (None, None) => lasts(db, id)?,
        _ => None,
    };
    let about = about.as_ref();
    let new = New { kind: "message", message: Some(message_id), about, mls: Some(mls), lasts };
    let seq = append(db, id, author(session), new, now)?;
    if let Some(about) = about {
        amend::apply(db, id, &session.account_id, seq, about, copies)?;
        return Ok(MessageAccepted { seq, at: now, lasts });
    }
    if let Some(file) = file {
        files::attach(db, id, &session.account_id, message_id, file)?;
    }
    if let Some(timer) = timer {
        let sql = "UPDATE conversations SET lasts = nullif(?2, 0) WHERE id = ?1";
        db.execute(sql, params![id.as_bytes(), timer])?;
    }
    let sql =
        "INSERT INTO copies (conversation_id, seq, account_id, content) VALUES (?1, ?2, ?3, ?4)";
    let mut insert = db.prepare(sql)?;
    for (account, copy) in copies {
        insert.execute(params![id.as_bytes(), seq, account.to_string(), copy.0])?;
    }
    start_clock(db, id, &session.account_id, Some(seq), now)?;
    if timer.is_none() && !quiet {
        push::wake_others(db, id, &session.account_id, false)?;
    }
    Ok(MessageAccepted { seq, at: now, lasts })
}

/// Le temps que durent les messages d'à présent.
fn lasts(db: &Connection, id: &ConversationId) -> rusqlite::Result<Option<u32>> {
    let sql = "SELECT lasts FROM conversations WHERE id = ?1";
    db.query_row(sql, [id.as_bytes()], |row| row.get(0))
}

/// Ce compte vient d'écrire le message `only`, ou de lire tous les autres jusqu'à
/// `read_seq` : leur temps commence.
fn start_clock(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    only: Option<u64>,
    now: i64,
) -> rusqlite::Result<()> {
    let sql = "UPDATE copies SET since = ?4, expires_at = ?4 + (SELECT lasts FROM entries
            WHERE entries.conversation_id = ?1 AND entries.seq = copies.seq)
        WHERE conversation_id = ?1 AND account_id = ?2 AND since IS NULL
            AND iif(?3 IS NULL, seq <= (SELECT read_seq FROM participants
                WHERE conversation_id = ?1 AND account_id = ?2), seq = ?3)";
    db.execute(sql, params![id.as_bytes(), account.to_string(), only, now])?;
    Ok(())
}

/// Écrit un message programmé, à la place de son auteur. Sans bloc MLS, que lui seul
/// aurait pu faire : chacun lira sa copie.
pub fn write_scheduled(
    db: &Connection,
    id: &ConversationId,
    author: Author<'_>,
    message: &MessageId,
    now: i64,
) -> Result<(), ApiError> {
    let lasts = lasts(db, id)?;
    let new = New { kind: "message", message: Some(message), about: None, mls: None, lasts };
    let seq = append(db, id, author, new, now)?;
    let sql = "INSERT INTO copies (conversation_id, seq, account_id, content)
        SELECT conversation_id, ?3, account_id, content
        FROM scheduled_copies WHERE conversation_id = ?1 AND message_id = ?2";
    db.execute(sql, params![id.as_bytes(), message.as_bytes(), seq])?;
    start_clock(db, id, author.0, Some(seq), now)?;
    push::wake_others(db, id, author.0, false)?;
    Ok(())
}

/// Le compte et l'appareil qui ont écrit une entrée.
type Author<'a> = (&'a AccountId, &'a DeviceId);

fn author(session: &Session) -> Author<'_> {
    (&session.account_id, &session.device_id)
}

/// Une entrée à ajouter.
struct New<'a> {
    kind: &'a str,
    message: Option<&'a MessageId>,
    about: Option<&'a About>,
    mls: Option<&'a Bytes>,
    lasts: Option<u32>,
}

fn append(
    db: &Connection,
    id: &ConversationId,
    (account, device): Author<'_>,
    New { kind, message, about, mls, lasts }: New<'_>,
    now: i64,
) -> Result<u64, ApiError> {
    let sql = "UPDATE conversations SET last_seq = last_seq + 1 WHERE id = ?1 RETURNING last_seq";
    let seq: u64 = db.query_row(sql, [id.as_bytes()], |row| row.get(0))?;
    let added = db.execute(
        "INSERT INTO entries
            (conversation_id, seq, kind, account_id, device_id, message_id, mls, created_at, about,
             lasts)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT (conversation_id, message_id) DO NOTHING",
        params![
            id.as_bytes(),
            seq,
            kind,
            account.to_string(),
            device.as_bytes(),
            message.map(MessageId::as_bytes),
            mls.map(|mls| &mls.0),
            now,
            about.map(|about| about.message.as_bytes()),
            lasts,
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
pub fn participants(db: &Connection, id: &ConversationId) -> rusqlite::Result<Vec<AccountId>> {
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

pub fn entries(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    after: u64,
) -> Result<Entries, ApiError> {
    let Head { last_seq, last_change, .. } = Head::read(db, id, account)?;
    let mut statement = db.prepare(
        "SELECT entries.seq, kind, entries.account_id, device_id, message_id, content, created_at,
            about, mls, lasts FROM entries
         LEFT JOIN copies ON copies.conversation_id = entries.conversation_id
            AND copies.seq = entries.seq AND copies.account_id = ?2
         WHERE entries.conversation_id = ?1 AND entries.seq > ?3
         ORDER BY entries.seq LIMIT ?4",
    )?;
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
    Ok(History { entries: with_reactions(db, id, account, entries)?, more })
}

/// Ces messages-là, sauf ceux dont ce compte n'a pas de copie.
pub fn find(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    messages: &[MessageId],
) -> Result<History, ApiError> {
    Head::read(db, id, account)?;
    if messages.len() > FOUND_AT_ONCE {
        return Err(ErrorCode::InvalidRequest.into());
    }
    let mut statement = db.prepare(&format!("{COPIED} AND message_id = ?3"))?;
    let mut found = BTreeMap::new();
    for message in messages {
        let place = params![id.as_bytes(), account.to_string(), message.as_bytes()];
        if let Some(entry) = statement.query_row(place, entry).optional()? {
            found.insert(entry.seq, entry);
        }
    }
    let entries = found.into_values().rev().collect();
    Ok(History { entries: with_reactions(db, id, account, entries)?, more: false })
}

pub fn latest(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
) -> rusqlite::Result<Option<Entry>> {
    let latest = with_reactions(db, id, account, copied(db, id, account, None, 1)?);
    Ok(latest?.pop())
}

const COPIED: &str = "SELECT entries.seq, kind, entries.account_id, device_id, message_id, content,
        created_at, about, NULL, lasts FROM copies
    JOIN entries USING (conversation_id, seq)
    WHERE conversation_id = ?1 AND copies.account_id = ?2";

/// Les messages dont ce compte a une copie, du plus récent au plus ancien.
fn copied(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    before: Option<u64>,
    limit: usize,
) -> rusqlite::Result<Vec<Entry>> {
    let mut statement =
        db.prepare(&format!("{COPIED} AND (?3 IS NULL OR seq < ?3) ORDER BY seq DESC LIMIT ?4"))?;
    let place = params![id.as_bytes(), account.to_string(), before, limit];
    statement.query_map(place, entry)?.collect()
}

fn with_reactions(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    mut entries: Vec<Entry>,
) -> rusqlite::Result<Vec<Entry>> {
    for entry in &mut entries {
        entry.reactions = amend::reactions(db, id, account, entry.seq)?;
    }
    Ok(entries)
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
        about: row.get::<_, Option<_>>(7)?.map(MessageId::from_bytes),
        mls: row.get::<_, Option<_>>(8)?.map(Bytes),
        reactions: Vec::new(),
        lasts: row.get(9)?,
    })
}

/// Lu jusqu'ici. On ne revient jamais en arrière : un autre appareil a pu lire
/// plus loin.
pub fn read(
    db: &Connection,
    id: &ConversationId,
    Session { account_id: account, device_id }: &Session,
    seq: u64,
    now: i64,
) -> Result<(), ApiError> {
    let sql = "SELECT EXISTS (SELECT 1 FROM entries JOIN participants USING (conversation_id)
        WHERE conversation_id = ?1 AND participants.account_id = ?2 AND seq > read_seq
            AND entries.account_id != ?2 AND kind = 'message' AND about IS NULL)";
    let place = params![id.as_bytes(), account.to_string()];
    let unread: bool = db.query_row(sql, place, |row| row.get(0))?;
    let seq = seq.min(Head::read(db, id, account)?.last_seq);
    let sql = "UPDATE participants SET read_seq = ?3
        WHERE conversation_id = ?1 AND account_id = ?2 AND read_seq < ?3";
    if db.execute(sql, params![id.as_bytes(), account.to_string(), seq])? > 0 {
        touch(db, id, account)?;
        if unread {
            push::correct_own(db, account, device_id)?;
        }
        let sql = "UPDATE participants SET shown_seq = ?3
            WHERE conversation_id = ?1 AND account_id = ?2 AND status = 'friends' RETURNING friend_id";
        let place = params![id.as_bytes(), account.to_string(), seq];
        // Sinon, activer le réglage un instant dirait ce qui a été lu entre-temps.
        if show_presence(db, id)?
            && let Some(friend) = db.query_row(sql, place, |row| account_id(row, 0)).optional()?
        {
            touch(db, id, &friend)?;
        }
    }
    Ok(start_clock(db, id, account, None, now)?)
}
