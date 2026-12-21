use axum::{
    extract::{Query, State},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use crate::{
    dto::{EmailLogResponse, MessageResponse},
    error::{AppError, AppResult},
    repo,
    services::auth::normalize_email,
    state::AppState,
};

/// Development only (mounted when `APP_ENV=development`).
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/dev/email-logs/latest", get(latest_email))
        .route("/dev/reset", post(reset))
}

#[derive(Debug, Deserialize)]
struct LatestEmailQuery {
    email: Option<String>,
}

/// The latest email in the dev mailbox, optionally for one recipient.
async fn latest_email(
    State(state): State<AppState>,
    Query(query): Query<LatestEmailQuery>,
) -> AppResult<Json<EmailLogResponse>> {
    let email = query.email.as_deref().map(normalize_email);
    let log = repo::email_logs::latest(&state.db, email.as_deref())
        .await?
        .ok_or_else(|| AppError::NotFound("No emails have been sent yet".into()))?;
    Ok(Json(log.into()))
}

/// Deletes tasks, challenges and emails and clears the cache, so the
/// validation workflow can be repeated from a clean slate. Users are kept.
async fn reset(State(state): State<AppState>) -> AppResult<Json<MessageResponse>> {
    sqlx::query("TRUNCATE tasks, login_challenges, email_logs")
        .execute(&state.db)
        .await?;
    state.cache.clear_all().await;
    Ok(Json(MessageResponse {
        message: "Tasks, login challenges, email logs and task cache cleared".into(),
    }))
}
