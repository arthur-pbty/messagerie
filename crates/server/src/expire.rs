//! Les messages dont le temps est passé, compte par compte. Un message pas encore lu
//! n'en fait jamais partie.

use std::collections::BTreeSet;

use messagerie_proto::{AccountId, ConversationId};
use rusqlite::{Connection, Params, params};

use crate::{
    conversations::{account_id, revise},
    files,
};

const FORGET_MESSAGE: &str =
    "UPDATE entries SET mls = NULL WHERE conversation_id = ?1 AND seq = ?2 AND mls IS NOT NULL";
/// À part : avec un seul `OR`, SQLite relirait toute la discussion pour chaque message.
const FORGET_AMENDS: &str = "UPDATE entries SET mls = NULL
    WHERE conversation_id = ?1 AND mls IS NOT NULL AND about IS NOT NULL
        AND about = (SELECT message_id FROM entries WHERE conversation_id = ?1 AND seq = ?2)";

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
        for sql in [FORGET_MESSAGE, FORGET_AMENDS] {
            db.execute(sql, params![id.as_bytes(), seq])?;
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    #[test]
    fn erasing_one_message_does_not_read_the_whole_conversation() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(dir.path()).unwrap();
        for sql in [FORGET_MESSAGE, FORGET_AMENDS] {
            let db = db.lock();
            let mut plan = db.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
            let steps = plan.query_map(params![[0_u8; 16], 1], |row| row.get::<_, String>(3));
            for step in steps.unwrap().map(Result::unwrap) {
                let precise = ["seq=?", "about=?"].iter().any(|key| step.contains(key));
                assert!(precise || step.starts_with("SCALAR SUBQUERY"), "{step}");
            }
        }
    }
}
