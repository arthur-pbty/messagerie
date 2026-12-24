//! Les messages programmés. Le serveur les garde scellés, puis les inscrit dans le
//! journal à l'heure dite, même si toutes les apps de leur auteur sont fermées.

use messagerie_proto::{
    AccountId, Bytes, ConversationId, DeviceId, MessageId,
    api::{ErrorCode, NewScheduled, Scheduled},
};
use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    auth::Session,
    conversations::{account_id, revise},
    error::ApiError,
    files,
    journal::{self, Head, participants},
};

const FURTHEST_SECONDS: i64 = 366 * 24 * 3_600;
const PER_ACCOUNT: u32 = 100;

/// Garde un message, ou change celui qui porte déjà ce numéro. `MessageGone` s'il est
/// déjà parti, ou annulé.
pub fn deposit(
    db: &Connection,
    id: &ConversationId,
    Session { account_id, device_id }: &Session,
    NewScheduled { message_id, at, copies, file, replaces }: &NewScheduled,
    now: i64,
) -> Result<(), ApiError> {
    Head::read(db, id, account_id)?;
    let known = is_known(db, id, account_id, message_id)?;
    if known && !replaces {
        // Notre réponse s'est perdue. Un autre appareil a pu le changer depuis.
        return Ok(());
    }
    if *replaces && !known {
        return Err(ErrorCode::MessageGone.into());
    }
    Head::writable(db, id, account_id)?;
    let account = account_id.to_string();
    let sql = "SELECT count(*) FROM scheduled WHERE account_id = ?1 AND state != 'cancelled'";
    let full = !known && db.query_row(sql, [&account], |row| row.get::<_, u32>(0))? >= PER_ACCOUNT;
    let too_far = *at > now + FURTHEST_SECONDS;
    if full || too_far || !participants(db, id)?.iter().eq(copies.keys()) {
        return Err(ErrorCode::InvalidRequest.into());
    }

    let place = params![id.as_bytes(), message_id.as_bytes()];
    db.execute(
        "INSERT INTO scheduled (conversation_id, message_id, account_id, device_id, at, state)
         VALUES (?1, ?2, ?3, ?4, ?5, 'waiting')
         ON CONFLICT DO UPDATE SET device_id = excluded.device_id, at = excluded.at,
            state = 'waiting'",
        params![id.as_bytes(), message_id.as_bytes(), account, device_id.as_bytes(), at],
    )?;
    let sql = "DELETE FROM scheduled_copies WHERE conversation_id = ?1 AND message_id = ?2";
    db.execute(sql, place)?;
    let mut insert = db.prepare("INSERT INTO scheduled_copies VALUES (?1, ?2, ?3, ?4)")?;
    for (account, copy) in copies {
        let account = account.to_string();
        insert.execute(params![id.as_bytes(), message_id.as_bytes(), account, copy.0])?;
    }
    files::replace(db, id, account_id, message_id, file.as_ref())?;
    revise(db, id, account_id)?;
    if *at <= now { release(db, now) } else { Ok(()) }
}

/// `true` si ce compte a un message programmé avec ce numéro.
fn is_known(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    message: &MessageId,
) -> Result<bool, ApiError> {
    let sql = "SELECT account_id, 1 FROM entries WHERE conversation_id = ?1 AND message_id = ?2
        UNION ALL SELECT account_id, state = 'cancelled' FROM scheduled
            WHERE conversation_id = ?1 AND message_id = ?2";
    let found = db.query_row(sql, params![id.as_bytes(), message.as_bytes()], |row| {
        Ok((account_id(row, 0)?, row.get(1)?))
    });
    match found.optional()? {
        None => Ok(false),
        // Le numéro d'un message de l'autre : aucune app honnête ne fait ça.
        Some((author, _)) if author != *account => Err(ErrorCode::InvalidRequest.into()),
        Some((_, true)) => Err(ErrorCode::MessageGone.into()),
        Some((_, false)) => Ok(true),
    }
}

/// Même inconnu, un message annulé ne pourra plus être déposé : il est peut-être
/// encore en route. Sans effet sur ceux de l'autre.
pub fn cancel(
    db: &Connection,
    id: &ConversationId,
    Session { account_id, device_id }: &Session,
    message: &MessageId,
    now: i64,
) -> Result<(), ApiError> {
    Head::read(db, id, account_id)?;
    let place = params![id.as_bytes(), message.as_bytes()];
    let sql = "SELECT EXISTS (SELECT 1 FROM entries
        WHERE conversation_id = ?1 AND message_id = ?2)";
    if db.query_row(sql, place, |row| row.get(0))? {
        return Err(ErrorCode::MessageGone.into());
    }
    let (account, device) = (account_id.to_string(), device_id.as_bytes());
    let cancelled = db.execute(
        "INSERT INTO scheduled (conversation_id, message_id, account_id, device_id, at, state)
         VALUES (?1, ?2, ?3, ?4, ?5, 'cancelled')
         ON CONFLICT DO UPDATE SET at = excluded.at, state = 'cancelled'
            WHERE account_id = excluded.account_id AND state != 'cancelled'",
        params![id.as_bytes(), message.as_bytes(), account, device, now],
    )?;
    if cancelled > 0 {
        let sql = "DELETE FROM scheduled_copies WHERE conversation_id = ?1 AND message_id = ?2";
        db.execute(sql, place)?;
        files::sweep(db, id)?;
        revise(db, id, account_id)?;
    }
    Ok(())
}

/// Ceux de ce compte, par heure.
pub fn list(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
) -> Result<Vec<Scheduled>, ApiError> {
    Head::read(db, id, account)?;
    let mut statement = db.prepare(
        "SELECT message_id, at, content, state = 'missed' FROM scheduled
         JOIN scheduled_copies USING (conversation_id, message_id, account_id)
         WHERE conversation_id = ?1 AND account_id = ?2 ORDER BY at, scheduled.rowid",
    )?;
    let listed = statement.query_map(params![id.as_bytes(), account.to_string()], |row| {
        Ok(Scheduled {
            message_id: MessageId::from_bytes(row.get(0)?),
            at: row.get(1)?,
            copy: Bytes(row.get(2)?),
            missed: row.get(3)?,
        })
    })?;
    Ok(listed.collect::<Result<_, _>>()?)
}

/// Un message dont l'heure est venue.
struct Due {
    id: ConversationId,
    message: MessageId,
    author: AccountId,
    device: DeviceId,
    friends: bool,
    /// Une app trafiquée a envoyé un autre message avec ce numéro.
    taken: bool,
}

/// Fait partir tout ce dont l'heure est passée. À appeler dans une transaction : un
/// message part et quitte cette liste en même temps, donc une seule fois.
pub fn release(db: &Connection, now: i64) -> Result<(), ApiError> {
    let mut statement = db.prepare_cached(
        "SELECT conversation_id, message_id, account_id, device_id, status = 'friends',
            EXISTS (SELECT 1 FROM entries WHERE entries.message_id = scheduled.message_id
                AND entries.conversation_id = scheduled.conversation_id)
         FROM scheduled JOIN participants USING (conversation_id, account_id)
         WHERE state = 'waiting' AND at <= ?1 ORDER BY at, scheduled.rowid",
    )?;
    let due = statement.query_map([now], |row| {
        Ok(Due {
            id: ConversationId::from_bytes(row.get(0)?),
            message: MessageId::from_bytes(row.get(1)?),
            author: account_id(row, 2)?,
            device: DeviceId::from_bytes(row.get(3)?),
            friends: row.get(4)?,
            taken: row.get(5)?,
        })
    })?;
    for due in due.collect::<Result<Vec<_>, _>>()? {
        depart(db, &due, now)?;
    }
    Ok(())
}

fn depart(db: &Connection, due: &Due, now: i64) -> Result<(), ApiError> {
    let Due { id, message, author, device, friends, taken } = due;
    let place = params![id.as_bytes(), message.as_bytes()];
    if !friends {
        let sql = "UPDATE scheduled SET state = 'missed'
            WHERE conversation_id = ?1 AND message_id = ?2";
        db.execute(sql, place)?;
        return Ok(revise(db, id, author)?);
    }
    if !taken {
        journal::write_scheduled(db, id, (author, device), message, now)?;
    }
    db.execute("DELETE FROM scheduled WHERE conversation_id = ?1 AND message_id = ?2", place)?;
    Ok(())
}
