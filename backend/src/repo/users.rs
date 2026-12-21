use sqlx::PgExecutor;
use uuid::Uuid;

use crate::models::{Role, User};

const USER_COLUMNS: &str = "id, full_name, email, hashed_password, role, created_at, updated_at";

pub async fn find_by_email<'e>(
    db: impl PgExecutor<'e>,
    email: &str,
) -> Result<Option<User>, sqlx::Error> {
    sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS} FROM users WHERE email = $1"
    ))
    .bind(email)
    .fetch_optional(db)
    .await
}

pub async fn find_by_id<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
) -> Result<Option<User>, sqlx::Error> {
    sqlx::query_as::<_, User>(&format!("SELECT {USER_COLUMNS} FROM users WHERE id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn list<'e>(db: impl PgExecutor<'e>) -> Result<Vec<User>, sqlx::Error> {
    sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS} FROM users ORDER BY role, full_name"
    ))
    .fetch_all(db)
    .await
}

/// Inserts the user, or refreshes name/password/role if the email exists.
pub async fn upsert<'e>(
    db: impl PgExecutor<'e>,
    full_name: &str,
    email: &str,
    hashed_password: &str,
    role: Role,
) -> Result<User, sqlx::Error> {
    sqlx::query_as::<_, User>(&format!(
        "INSERT INTO users (id, full_name, email, hashed_password, role)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (email) DO UPDATE
            SET full_name = EXCLUDED.full_name,
                hashed_password = EXCLUDED.hashed_password,
                role = EXCLUDED.role,
                updated_at = now()
         RETURNING {USER_COLUMNS}"
    ))
    .bind(Uuid::new_v4())
    .bind(full_name)
    .bind(email)
    .bind(hashed_password)
    .bind(role)
    .fetch_one(db)
    .await
}
