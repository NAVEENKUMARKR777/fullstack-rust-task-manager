use chrono::{DateTime, Utc};
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::models::LoginChallenge;

pub async fn insert<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    user_id: Uuid,
    code_hash: &str,
    expires_at: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO login_challenges (id, user_id, code_hash, expires_at)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(user_id)
    .bind(code_hash)
    .bind(expires_at)
    .execute(db)
    .await?;
    Ok(())
}

/// Row-locks the challenge so concurrent verifications of the same code serialize.
pub async fn find_for_update<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
) -> Result<Option<LoginChallenge>, sqlx::Error> {
    sqlx::query_as::<_, LoginChallenge>(
        "SELECT id, user_id, code_hash, expires_at, consumed_at, attempts, created_at
           FROM login_challenges WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn increment_attempts<'e>(db: impl PgExecutor<'e>, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE login_challenges SET attempts = attempts + 1 WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn mark_consumed<'e>(db: impl PgExecutor<'e>, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE login_challenges SET consumed_at = now() WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}
