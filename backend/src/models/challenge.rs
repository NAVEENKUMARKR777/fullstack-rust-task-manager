use chrono::{DateTime, Utc};
use uuid::Uuid;

/// A pending two-factor login. `code_hash` is an HMAC of the one-time code.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LoginChallenge {
    pub id: Uuid,
    pub user_id: Uuid,
    pub code_hash: String,
    pub expires_at: DateTime<Utc>,
    pub consumed_at: Option<DateTime<Utc>>,
    pub attempts: i32,
    pub created_at: DateTime<Utc>,
}
