//! Les réglages d'un compte, les mêmes sur tous ses appareils.

use axum::{extract::State, http::StatusCode};
use messagerie_proto::{
    AccountId, ConversationId,
    api::{ChangeSettings, ErrorCode, LONGEST_LIFE, Settings},
};
use rusqlite::{Connection, params};

use crate::{
    app::{AppState, Json},
    auth::Session,
    conversations::{account_id, touch},
    error::ApiError,
    expire,
};

pub async fn read(
    session: Session,
    State(app): State<AppState>,
) -> Result<Json<Settings>, ApiError> {
    let settings = app.db.call(move |db| Ok(settings(db, &session.account_id)?));
    Ok(Json(settings.await?))
}

pub async fn write(
    session: Session,
    State(app): State<AppState>,
    Json(change): Json<ChangeSettings>,
) -> Result<StatusCode, ApiError> {
    if change.keep.is_some_and(|keep| keep > LONGEST_LIFE) {
        return Err(ErrorCode::InvalidRequest.into());
    }
    let now = app.now();
    let written = app.db.call(move |db| {
        let (transaction, account) = (db.transaction()?, session.account_id);
        let old = settings(&transaction, &account)?;
        let new = Settings {
            presence: change.presence.unwrap_or(old.presence),
            keep: change.keep.map_or(old.keep, |keep| (keep > 0).then_some(keep)),
        };
        let sql = "UPDATE accounts SET presence = ?2, keep = ?3 WHERE id = ?1";
        transaction.execute(sql, params![account.to_string(), new.presence, new.keep])?;
        if new.presence != old.presence {
            tell_friends(&transaction, &account)?;
        }
        expire::forget_of(&transaction, &account, now)?;
        Ok(transaction.commit()?)
    });
    written.await?;
    Ok(StatusCode::NO_CONTENT)
}

fn settings(db: &Connection, account: &AccountId) -> rusqlite::Result<Settings> {
    let sql = "SELECT presence, keep FROM accounts WHERE id = ?1";
    db.query_row(sql, [account.to_string()], |row| {
        Ok(Settings { presence: row.get(0)?, keep: row.get(1)? })
    })
}

/// « Lu » apparaît ou disparaît des deux côtés.
fn tell_friends(db: &Connection, account: &AccountId) -> rusqlite::Result<()> {
    let sql = "SELECT conversation_id, friend_id FROM participants
        WHERE account_id = ?1 AND status = 'friends'";
    let mut statement = db.prepare(sql)?;
    let friends = statement.query_map([account.to_string()], |row| {
        Ok((ConversationId::from_bytes(row.get(0)?), account_id(row, 1)?))
    })?;
    for (id, friend) in friends.collect::<Result<Vec<_>, _>>()? {
        touch(db, &id, account)?;
        touch(db, &id, &friend)?;
    }
    Ok(())
}
