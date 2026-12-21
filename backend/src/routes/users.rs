use axum::{extract::State, routing::get, Json, Router};

use crate::{auth::AdminUser, dto::UserResponse, error::AppResult, repo, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new().route("/users", get(list_users))
}

/// Admin only: used by the frontend to pick an assignee.
async fn list_users(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
) -> AppResult<Json<Vec<UserResponse>>> {
    let users = repo::users::list(&state.db).await?;
    Ok(Json(users.iter().map(UserResponse::from).collect()))
}
