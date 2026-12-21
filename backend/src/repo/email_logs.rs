use sqlx::PgExecutor;
use uuid::Uuid;

use crate::models::EmailLog;

pub async fn insert<'e>(
    db: impl PgExecutor<'e>,
    user_id: Option<Uuid>,
    to_email: &str,
    subject: &str,
    body: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO email_logs (id, user_id, to_email, subject, body)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(to_email)
    .bind(subject)
    .bind(body)
    .execute(db)
    .await?;
    Ok(())
}

/// The most recent email, optionally only for one recipient.
pub async fn latest<'e>(
    db: impl PgExecutor<'e>,
    to_email: Option<&str>,
) -> Result<Option<EmailLog>, sqlx::Error> {
    sqlx::query_as::<_, EmailLog>(
        "SELECT id, user_id, to_email, subject, body, created_at
           FROM email_logs
          WHERE $1::text IS NULL OR to_email = $1
          ORDER BY created_at DESC
          LIMIT 1",
    )
    .bind(to_email)
    .fetch_optional(db)
    .await
}
