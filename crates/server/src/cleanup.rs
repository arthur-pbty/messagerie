//! Ce que le serveur n'a plus de raison de garder.

use rusqlite::Connection;

use crate::expire;

const DAY: i64 = 24 * 3_600;
/// Au-delà, un appareil éteint se rattrape dans les copies.
const MLS_SECONDS: i64 = 30 * DAY;
/// Six mois : un appareil perdu ou oublié ne reste pas connecté pour toujours.
const FORGOTTEN_SECONDS: i64 = 183 * DAY;
/// Un fichier dont le message n'est jamais parti.
const UNSENT_FILE_SECONDS: i64 = 7 * DAY;

pub fn run(db: &mut Connection, now: i64) -> rusqlite::Result<()> {
    let transaction = db.transaction()?;
    for (sql, limit) in [
        ("DELETE FROM invitations WHERE expires_at <= ?1", now),
        (
            "UPDATE entries SET mls = NULL WHERE mls IS NOT NULL AND created_at <= ?1",
            now - MLS_SECONDS,
        ),
        ("DELETE FROM devices WHERE last_seen_at <= ?1", now - FORGOTTEN_SECONDS),
        (
            "DELETE FROM files WHERE message_id IS NULL AND created_at <= ?1",
            now - UNSENT_FILE_SECONDS,
        ),
        // Aucun appareil encore connecté ne peut plus le déposer.
        ("DELETE FROM scheduled WHERE state = 'cancelled' AND at <= ?1", now - FORGOTTEN_SECONDS),
    ] {
        transaction.execute(sql, [limit])?;
    }
    expire::forget(&transaction, now)?;
    transaction.commit()
}
