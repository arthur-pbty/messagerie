//! Discussions entre deux comptes : où en est chacun, et ce qu'il doit apprendre.

use messagerie_proto::{
    AccountId, Bytes, ConversationId, DeviceId,
    api::{Changes, ListedConversation, ReceivedCard, SaveContact, Status},
};
use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};

use crate::{files, journal};

/// `true` si ces deux comptes montrent quand ils lisent et quand ils écrivent.
pub fn show_presence(db: &Connection, id: &ConversationId) -> rusqlite::Result<bool> {
    let sql = "SELECT min(presence) FROM participants JOIN accounts ON accounts.id = account_id
        WHERE conversation_id = ?1";
    db.query_row(sql, [id.as_bytes()], |row| row.get(0))
}

/// Deux comptes deviennent amis. S'ils le sont déjà, rien ne change.
///
/// Si l'un d'eux a gardé une fiche de l'autre, elle reste : on y trouve le
/// surnom, et les clés déjà vérifiées.
pub fn befriend(
    db: &Connection,
    inviter: &AccountId,
    received: &ReceivedCard,
    invited: &AccountId,
    contact: &Bytes,
) -> rusqlite::Result<()> {
    let id = ConversationId::between(inviter, invited);
    let sql = "SELECT EXISTS (SELECT 1 FROM participants
        WHERE conversation_id = ?1 AND account_id = ?2 AND status = 'friends')";
    if db.query_row(sql, params![id.as_bytes(), invited.to_string()], |row| row.get(0))? {
        return Ok(());
    }

    let sql = "INSERT INTO conversations (id) VALUES (?1) ON CONFLICT DO NOTHING";
    db.execute(sql, [id.as_bytes()])?;
    let sql = "INSERT INTO participants (conversation_id, account_id, friend_id, status,
            contact, card, sealed_secret, read_seq, joined_seq, version)
        SELECT id, ?2, ?3, 'friends', ?4, ?5, ?6, last_seq, last_seq, 0 FROM conversations WHERE id = ?1
        ON CONFLICT DO UPDATE SET
            status = 'friends',
            contact = coalesce(contact, excluded.contact),
            card = iif(contact IS NULL, excluded.card, NULL),
            sealed_secret = iif(contact IS NULL, excluded.sealed_secret, NULL),
            read_seq = iif(status = 'left', excluded.read_seq, read_seq),
            joined_seq = iif(status = 'left', excluded.joined_seq, joined_seq)";
    let ReceivedCard { card, sealed_secret } = received;
    let (inviter_id, invited_id) = (inviter.to_string(), invited.to_string());
    let nothing: Option<&[u8]> = None;
    db.execute(
        sql,
        params![id.as_bytes(), inviter_id, invited_id, nothing, card.0, sealed_secret.0],
    )?;
    db.execute(sql, params![id.as_bytes(), invited_id, inviter_id, contact.0, nothing, nothing])?;
    touch(db, &id, inviter)?;
    touch(db, &id, invited)
}

/// Enregistre une fiche. `false` si elle n'a plus lieu d'être : discussion
/// inconnue ou quittée, ou carte déjà traitée par un autre appareil.
pub fn save_contact(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    SaveContact { contact, from_card }: &SaveContact,
) -> rusqlite::Result<bool> {
    let sql = "UPDATE participants SET contact = ?3, card = NULL, sealed_secret = NULL
        WHERE conversation_id = ?1 AND account_id = ?2 AND status != 'left'
            AND (card IS NOT NULL OR NOT ?4)";
    let saved =
        db.execute(sql, params![id.as_bytes(), account.to_string(), contact.0, from_card])?;
    if saved > 0 {
        touch(db, id, account)?;
    }
    Ok(saved > 0)
}

/// Efface cette discussion pour ce compte, et le retire des amis de l'autre.
/// `false` si c'était déjà fait.
pub fn leave(db: &Connection, id: &ConversationId, account: &AccountId) -> rusqlite::Result<bool> {
    let sql = "UPDATE participants
        SET status = 'left', contact = NULL, card = NULL, sealed_secret = NULL
        WHERE conversation_id = ?1 AND account_id = ?2 AND status != 'left'
        RETURNING friend_id";
    let mine = params![id.as_bytes(), account.to_string()];
    let left = db.query_row(sql, mine, |row| account_id(row, 0)).optional()?;
    let Some(friend) = left else { return Ok(false) };
    db.execute("DELETE FROM copies WHERE conversation_id = ?1 AND account_id = ?2", mine)?;
    db.execute("DELETE FROM scheduled WHERE conversation_id = ?1 AND account_id = ?2", mine)?;
    touch(db, id, account)?;

    let sql = "UPDATE participants SET status = 'removed'
        WHERE conversation_id = ?1 AND account_id = ?2 AND status = 'friends'";
    if db.execute(sql, params![id.as_bytes(), friend.to_string()])? > 0 {
        touch(db, id, &friend)?;
    }
    erase_if_abandoned(db, id)?;
    files::sweep(db, id)?;
    Ok(true)
}

/// Efface un compte et tout ce qui lui appartient. Ses amis gardent leur
/// discussion, sans pouvoir y écrire.
pub fn delete_account(db: &Connection, account: &AccountId) -> rusqlite::Result<()> {
    let sql = "SELECT conversation_id, friend_id FROM participants WHERE account_id = ?1";
    let mut statement = db.prepare(sql)?;
    let conversations = statement.query_map([account.to_string()], |row| {
        Ok((ConversationId::from_bytes(row.get(0)?), account_id(row, 1)?))
    })?;
    let conversations: Vec<_> = conversations.collect::<Result<_, _>>()?;
    db.execute("DELETE FROM accounts WHERE id = ?1", [account.to_string()])?;

    for (id, friend) in conversations {
        let sql = "UPDATE participants SET status = 'deleted'
            WHERE conversation_id = ?1 AND account_id = ?2 AND status IN ('friends', 'removed')";
        if db.execute(sql, params![id.as_bytes(), friend.to_string()])? > 0 {
            touch(db, &id, &friend)?;
        }
        erase_if_abandoned(db, &id)?;
        files::sweep(db, &id)?;
        // Plus aucun compte ne la connaît : même sa numérotation ne sert plus.
        let sql = "DELETE FROM conversations WHERE id = ?1
            AND NOT EXISTS (SELECT 1 FROM participants WHERE conversation_id = ?1)";
        db.execute(sql, [id.as_bytes()])?;
    }
    Ok(())
}

/// Quand plus personne ne garde la discussion, seule sa numérotation reste : un
/// appareil longtemps éteint ne doit pas prendre une nouvelle entrée pour une
/// ancienne.
fn erase_if_abandoned(db: &Connection, id: &ConversationId) -> rusqlite::Result<()> {
    let sql = "SELECT EXISTS (SELECT 1 FROM participants
        WHERE conversation_id = ?1 AND status != 'left')";
    if db.query_row(sql, [id.as_bytes()], |row| row.get(0))? {
        return Ok(());
    }
    for sql in [
        "DELETE FROM entries WHERE conversation_id = ?1",
        "DELETE FROM group_members WHERE conversation_id = ?1",
        "UPDATE conversations SET group_info = NULL, last_change = 0, lasts = NULL WHERE id = ?1",
    ] {
        db.execute(sql, [id.as_bytes()])?;
    }
    Ok(())
}

/// Ce compte a quelque chose à apprendre sur cette discussion.
pub fn touch(db: &Connection, id: &ConversationId, account: &AccountId) -> rusqlite::Result<()> {
    let account = account.to_string();
    let sql = "UPDATE accounts SET version = version + 1 WHERE id = ?1 RETURNING version";
    let version: u64 = db.query_row(sql, [&account], |row| row.get(0))?;
    let sql = "UPDATE participants SET version = ?3 WHERE conversation_id = ?1 AND account_id = ?2";
    db.execute(sql, params![id.as_bytes(), account, version])?;
    Ok(())
}

/// Ce compte a changé chez lui ce que le journal ne dit pas : ses autres appareils
/// doivent relire.
pub fn revise(db: &Connection, id: &ConversationId, account: &AccountId) -> rusqlite::Result<()> {
    let sql = "UPDATE participants SET revision = revision + 1
        WHERE conversation_id = ?1 AND account_id = ?2";
    db.execute(sql, params![id.as_bytes(), account.to_string()])?;
    touch(db, id, account)
}

/// La version du compte de cet appareil. `None` s'il n'est plus connecté.
pub fn version(db: &Connection, device: &DeviceId) -> rusqlite::Result<Option<u64>> {
    let sql = "SELECT version FROM devices JOIN accounts ON accounts.id = account_id
        WHERE devices.id = ?1";
    db.query_row(sql, [device.as_bytes()], |row| row.get(0)).optional()
}

/// Les discussions qui ont changé depuis cette version.
pub fn changes(db: &Connection, account: &AccountId, since: u64) -> rusqlite::Result<Changes> {
    let sql = "SELECT version FROM accounts WHERE id = ?1";
    let version: u64 = db.query_row(sql, [account.to_string()], |row| row.get(0))?;
    // Une version plus grande que la nôtre date d'avant une panne : la base a
    // été ramenée en arrière, et l'app doit repartir de ce qu'elle contient.
    let complete = since == 0 || since > version;
    let since = if complete { 0 } else { since };

    let mut statement = db.prepare(
        "SELECT id, friend_id, status, contact, card, sealed_secret, last_seq,
            (SELECT count(*) FROM entries WHERE conversation_id = id AND kind = 'message'
                AND about IS NULL AND NOT erased
                AND seq > read_seq AND entries.account_id != participants.account_id),
            revision,
            (SELECT count(*) FROM scheduled WHERE conversation_id = id AND state != 'cancelled'
                AND scheduled.account_id = participants.account_id),
            lasts,
            (SELECT shown_seq FROM participants AS theirs
                WHERE theirs.conversation_id = id AND theirs.account_id = participants.friend_id
                    AND participants.status = 'friends'
                    AND 2 = (SELECT sum(presence) FROM accounts
                        WHERE accounts.id IN (participants.account_id, participants.friend_id))),
            (SELECT created_at FROM entries WHERE conversation_id = id AND kind = 'message'
                AND about IS NULL AND seq > joined_seq ORDER BY seq DESC LIMIT 1)
         FROM participants JOIN conversations ON id = conversation_id
         WHERE account_id = ?1 AND version > ?2",
    )?;
    let conversations = statement.query_map(params![account.to_string(), since], listed)?;
    let mut conversations: Vec<_> = conversations.collect::<Result<_, _>>()?;
    for conversation in &mut conversations {
        conversation.last = journal::latest(db, &conversation.id, account)?;
    }
    Ok(Changes { version, complete, conversations })
}

fn listed(row: &Row<'_>) -> rusqlite::Result<ListedConversation> {
    let received = match (row.get(4)?, row.get(5)?) {
        (Some(card), Some(sealed_secret)) => {
            Some(ReceivedCard { card: Bytes(card), sealed_secret: Bytes(sealed_secret) })
        }
        _ => None,
    };
    Ok(ListedConversation {
        id: ConversationId::from_bytes(row.get(0)?),
        friend: account_id(row, 1)?,
        status: match row.get_ref(2)?.as_str()? {
            "friends" => Status::Friends,
            "removed" => Status::Removed,
            "left" => Status::Left,
            _ => Status::Deleted,
        },
        contact: row.get::<_, Option<_>>(3)?.map(Bytes),
        received,
        last_seq: row.get(6)?,
        unread: row.get(7)?,
        revision: row.get(8)?,
        scheduled: row.get(9)?,
        lasts: row.get(10)?,
        friend_read: row.get(11)?,
        active_at: row.get(12)?,
        last: None,
    })
}

pub fn account_id(row: &Row<'_>, column: usize) -> rusqlite::Result<AccountId> {
    row.get::<_, String>(column)?.parse().map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(column, Type::Text, Box::new(error))
    })
}
