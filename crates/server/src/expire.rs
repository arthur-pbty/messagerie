//! Les messages dont le temps est passé, compte par compte. Un message pas encore lu
//! n'en fait jamais partie.

use std::collections::BTreeSet;

use messagerie_proto::{AccountId, ConversationId};
use rusqlite::{Connection, Params, params};

use crate::{
    conversations::{account_id, revise},
    files,
};

/// Les messages éphémères. À appeler dans une transaction, comme les autres.
pub fn vanish(db: &Connection, now: i64) -> rusqlite::Result<()> {
    erase(db, "SELECT conversation_id, seq, account_id FROM copies WHERE expires_at <= ?1", [now])
}

/// Ce que leurs comptes ne veulent pas garder plus longtemps.
pub fn forget(db: &Connection, now: i64) -> rusqlite::Result<()> {
    let sql = "SELECT conversation_id, seq, account_id FROM accounts
        JOIN copies ON account_id = id WHERE keep IS NOT NULL AND since <= ?1 - keep";
    erase(db, sql, [now])
}

/// De même, pour un seul compte.
pub fn forget_of(db: &Connection, account: &AccountId, now: i64) -> rusqlite::Result<()> {
    let sql = "SELECT conversation_id, seq, account_id FROM accounts
        JOIN copies ON account_id = id WHERE id = ?2 AND keep IS NOT NULL AND since <= ?1 - keep";
    erase(db, sql, params![now, account.to_string()])
}

fn erase(db: &Connection, found: &str, wanted: impl Params) -> rusqlite::Result<()> {
    let mut statement = db.prepare_cached(found)?;
    let found = statement.query_map(wanted, |row| {
        Ok((ConversationId::from_bytes(row.get(0)?), row.get::<_, u64>(1)?, account_id(row, 2)?))
    })?;
    let found: Vec<_> = found.collect::<Result<_, _>>()?;
    let (mut readers, mut conversations) = (BTreeSet::new(), BTreeSet::new());
    for (id, seq, account) in found {
        let sql = "DELETE FROM copies WHERE conversation_id = ?1 AND seq = ?2 AND account_id = ?3";
        db.execute(sql, params![id.as_bytes(), seq, account.to_string()])?;
        // Ses modifications contiennent aussi son texte. Un appareil en retard lira la
        // copie, s'il en reste une.
        let sql = "UPDATE entries SET mls = NULL WHERE conversation_id = ?1 AND mls IS NOT NULL
            AND (seq = ?2 OR about = (SELECT message_id FROM entries
                WHERE conversation_id = ?1 AND seq = ?2))";
        db.execute(sql, params![id.as_bytes(), seq])?;
        readers.insert((id, account));
        conversations.insert(id);
    }
    for (id, account) in readers {
        revise(db, &id, &account)?;
    }
    for id in conversations {
        files::sweep(db, &id)?;
    }
    Ok(())
}
