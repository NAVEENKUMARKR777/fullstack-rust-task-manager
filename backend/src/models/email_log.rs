use chrono::{DateTime, Utc};
use uuid::Uuid;

/// An email "sent" through the development mail transport.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct EmailLog {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub to_email: String,
    pub subject: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
}
