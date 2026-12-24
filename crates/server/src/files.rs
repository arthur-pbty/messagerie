//! Les fichiers joints aux messages, en morceaux que seules les apps savent lire.

use messagerie_proto::{
    AccountId, ConversationId, FileId, MessageId,
    api::{CHUNK_BYTES, ErrorCode, LARGEST_FILE, StorageUse},
};
use rusqlite::{Connection, OptionalExtension, params};

use crate::{error::ApiError, journal::Head};

/// Réserve la place d'un fichier.
pub fn create(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    size: u64,
    limit: u64,
    now: i64,
) -> Result<FileId, ApiError> {
    Head::writable(db, id, account)?;
    if size == 0 || size > LARGEST_FILE {
        return Err(ErrorCode::InvalidRequest.into());
    }
    if storage(db, account, limit)?.used + size > limit {
        return Err(ErrorCode::StorageFull.into());
    }
    let file = FileId::random();
    let sql = "INSERT INTO files (id, conversation_id, account_id, size, created_at)
        VALUES (?1, ?2, ?3, ?4, ?5)";
    db.execute(sql, params![file.as_bytes(), id.as_bytes(), account.to_string(), size, now])?;
    Ok(file)
}

/// Envoyé deux fois, le premier reste : l'app n'avait pas reçu notre réponse.
pub fn write(
    db: &Connection,
    file: &FileId,
    account: &AccountId,
    place: u32,
    chunk: &[u8],
) -> Result<(), ApiError> {
    let sql = "SELECT size FROM files WHERE id = ?1 AND account_id = ?2 AND message_id IS NULL";
    let size = db.query_row(sql, params![file.as_bytes(), account.to_string()], |row| row.get(0));
    let size: u64 = size.optional()?.ok_or(ErrorCode::FileGone)?;
    let left = size.saturating_sub(u64::from(place) * CHUNK_BYTES);
    if chunk.is_empty() || chunk.len() as u64 != left.min(CHUNK_BYTES) {
        return Err(ErrorCode::InvalidRequest.into());
    }
    let sql = "INSERT INTO chunks VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING";
    db.execute(sql, params![file.as_bytes(), place, chunk])?;
    Ok(())
}

pub fn read(
    db: &Connection,
    file: &FileId,
    account: &AccountId,
    place: u32,
) -> Result<Vec<u8>, ApiError> {
    let sql = "SELECT content FROM chunks JOIN files ON files.id = file_id
        JOIN participants USING (conversation_id)
        WHERE file_id = ?1 AND place = ?2 AND participants.account_id = ?3 AND status != 'left'";
    let place = params![file.as_bytes(), place, account.to_string()];
    let chunk = db.query_row(sql, place, |row| row.get(0));
    Ok(chunk.optional()?.ok_or(ErrorCode::FileGone)?)
}

/// Ce fichier part avec ce message. Il doit être complet, et ne servir qu'une fois.
pub fn attach(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    message: &MessageId,
    file: &FileId,
) -> Result<(), ApiError> {
    let sql = "UPDATE files SET message_id = ?4
        WHERE id = ?1 AND conversation_id = ?2 AND account_id = ?3 AND message_id IS NULL
            AND (SELECT count(*) FROM chunks WHERE file_id = ?1) = (size + ?5 - 1) / ?5";
    let (account, message) = (account.to_string(), message.as_bytes());
    let place = params![file.as_bytes(), id.as_bytes(), account, message, CHUNK_BYTES];
    if db.execute(sql, place)? == 0 { Err(ErrorCode::FileGone.into()) } else { Ok(()) }
}

/// Le fichier d'un message programmé : celui-ci, ou aucun. Un autre fichier que ce
/// message avait avant est effacé.
pub fn replace(
    db: &Connection,
    id: &ConversationId,
    account: &AccountId,
    message: &MessageId,
    file: Option<&FileId>,
) -> Result<(), ApiError> {
    let place = params![id.as_bytes(), message.as_bytes(), file.map(FileId::as_bytes)];
    let sql = "DELETE FROM files WHERE conversation_id = ?1 AND message_id = ?2 AND id IS NOT ?3";
    db.execute(sql, place)?;
    let sql = "SELECT EXISTS (SELECT 1 FROM files
        WHERE conversation_id = ?1 AND message_id = ?2 AND id = ?3)";
    let already_there: bool = db.query_row(sql, place, |row| row.get(0))?;
    match file {
        Some(file) if !already_there => attach(db, id, account, message, file),
        _ => Ok(()),
    }
}

/// Efface les fichiers de cette discussion dont plus personne n'a le message, et
/// ceux qui ne pourront plus partir.
pub fn sweep(db: &Connection, id: &ConversationId) -> rusqlite::Result<()> {
    let sql = "DELETE FROM files WHERE conversation_id = ?1 AND NOT iif(message_id IS NULL,
        EXISTS (SELECT 1 FROM participants WHERE conversation_id = ?1
            AND participants.account_id = files.account_id AND status = 'friends'),
        EXISTS (SELECT 1 FROM entries JOIN copies USING (conversation_id, seq)
            WHERE conversation_id = ?1 AND entries.message_id = files.message_id AND NOT erased)
        OR EXISTS (SELECT 1 FROM scheduled_copies
            WHERE conversation_id = ?1 AND scheduled_copies.message_id = files.message_id))";
    db.execute(sql, [id.as_bytes()])?;
    Ok(())
}

pub fn storage(db: &Connection, account: &AccountId, limit: u64) -> rusqlite::Result<StorageUse> {
    let sql = "SELECT coalesce(sum(size), 0) FROM files WHERE account_id = ?1
        AND (message_id IS NULL OR EXISTS (
            SELECT 1 FROM entries JOIN copies USING (conversation_id, seq)
            WHERE entries.conversation_id = files.conversation_id
                AND entries.message_id = files.message_id AND copies.account_id = ?1)
            OR EXISTS (SELECT 1 FROM scheduled_copies
                WHERE scheduled_copies.conversation_id = files.conversation_id
                    AND scheduled_copies.message_id = files.message_id
                    AND scheduled_copies.account_id = ?1))";
    let used = db.query_row(sql, [account.to_string()], |row| row.get(0))?;
    Ok(StorageUse { used, limit })
}
