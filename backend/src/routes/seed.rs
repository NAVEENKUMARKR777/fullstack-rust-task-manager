use axum::{extract::State, routing::post, Json, Router};

use crate::{
    dto::{SeedResponse, UserResponse},
    error::AppResult,
    services,
    state::AppState,
};

/// Development only (mounted when `APP_ENV=development`).
pub fn router() -> Router<AppState> {
    Router::new().route("/seed/users", post(seed_users))
}

/// Creates Admin and James Bond. Idempotent.
async fn seed_users(State(state): State<AppState>) -> AppResult<Json<SeedResponse>> {
    let users = services::seed::seed_demo_users(&state).await?;
    Ok(Json(SeedResponse {
        message: "Demo users are ready".into(),
        users: users.iter().map(UserResponse::from).collect(),
    }))
}
