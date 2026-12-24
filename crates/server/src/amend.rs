//! Ce qui change un message déjà là : réactions, modifications et suppressions.
//!
//! Une modification ou une suppression prend la place du message dans
//! l'historique, qui reste ainsi une simple liste de messages.

use std::collections::BTreeMap;

use messagerie_proto::{
    AccountId, Bytes, ConversationId, MessageId,
    api::{About, AboutKind, ErrorCode, SealedReaction},
};
use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    conversations::{account_id, touch},
    error::ApiError,
    files,
};

/// À appeler après avoir ajouté l'entrée numéro `seq`, qui porte ce changement.
pub fn apply(
    db: &Connection,
    id: &ConversationId,
    author: &AccountId,
    seq: u64,
    About { message, kind }: &About,
    copies: &BTreeMap<AccountId, Bytes>,
) -> Result<(), ApiError> {
    let sql = "SELECT seq, account_id FROM entries
        WHERE conversation_id = ?1 AND message_id = ?2 AND about IS NULL AND NOT erased
            AND EXISTS (SELECT 1 FROM copies WHERE copies.conversation_id = ?1
                AND copies.seq = entries.seq AND copies.account_id = ?3)";
    let place = params![id.as_bytes(), message.as_bytes(), author.to_string()];
    let target = db.query_row(sql, place, |row| Ok((row.get(0)?, account_id(row, 1)?)));
    let (target, written_by): (u64, _) = target.optional()?.ok_or(ErrorCode::MessageGone)?;
    if *kind == AboutKind::Reaction {
        return react(db, id, author, target, copies);
    }
    if written_by != *author {
        return Err(ErrorCode::InvalidRequest.into());
    }

    // Seulement là où il en reste une : un message effacé pour soi ne revient pas.
    let mut replace = db.prepare(
        "UPDATE copies SET content = ?4
         WHERE conversation_id = ?1 AND seq = ?2 AND account_id = ?3",
    )?;
    for (account, copy) in copies {
        replace.execute(params![id.as_bytes(), target, account.to_string(), copy.0])?;
    }
    let sql = "UPDATE entries SET mls = NULL
        WHERE conversation_id = ?1 AND (message_id = ?2 OR about = ?2) AND seq != ?3";
    db.execute(sql, params![id.as_bytes(), message.as_bytes(), seq])?;
    if *kind == AboutKind::Deletion {
        let place = params![id.as_bytes(), target];
        db.execute("DELETE FROM reactions WHERE conversation_id = ?1 AND seq = ?2", place)?;
        let sql = "UPDATE entries SET erased = 1 WHERE conversation_id = ?1 AND seq = ?2";
        db.execute(sql, place)?;
        files::sweep(db, id)?;
    }
    Ok(())
}

/// Remplace la réaction précédente de la même personne.
fn react(
    db: &Connection,
    id: &ConversationId,
    author: &AccountId,
    target: u64,
    copies: &BTreeMap<AccountId, Bytes>,
) -> Result<(), ApiError> {
    let mut insert = db.prepare(
        "INSERT INTO reactions SELECT conversation_id, seq, account_id, ?4, ?5 FROM copies
         WHERE conversation_id = ?1 AND seq = ?2 AND account_id = ?3
         ON CONFLICT DO UPDATE SET content = excluded.content",
    )?;
    for (account, copy) in copies {
        let account = account.to_string();
        insert.execute(params![id.as_bytes(), target, account, author.to_string(), copy.0])?;
    }
    Ok(())
}

/// Les réactions à ce message, scellées pour ce compte.
pub fn reactions(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    seq: u64,
) -> rusqlite::Result<Vec<SealedReaction>> {
    let sql = "SELECT author_id, content FROM reactions
        WHERE conversation_id = ?1 AND seq = ?2 AND account_id = ?3";
    let mut statement = db.prepare_cached(sql)?;
    let place = params![id.as_bytes(), seq, account.to_string()];
    let reactions = statement.query_map(place, |row| {
        Ok(SealedReaction { from: account_id(row, 0)?, copy: Bytes(row.get(1)?) })
    })?;
    reactions.collect()
}

/// Efface un message pour ce compte seulement. `false` s'il n'en avait pas.
pub fn erase(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    message: &MessageId,
) -> rusqlite::Result<bool> {
    let sql = "DELETE FROM copies WHERE conversation_id = ?1 AND account_id = ?2
        AND seq = (SELECT seq FROM entries WHERE conversation_id = ?1 AND message_id = ?3)";
    let place = params![id.as_bytes(), account.to_string(), message.as_bytes()];
    if db.execute(sql, place)? == 0 {
        return Ok(false);
    }
    let sql = "UPDATE participants SET revision = revision + 1
        WHERE conversation_id = ?1 AND account_id = ?2";
    db.execute(sql, params![id.as_bytes(), account.to_string()])?;
    touch(db, id, account)?;
    files::sweep(db, id)?;
    Ok(true)
}
