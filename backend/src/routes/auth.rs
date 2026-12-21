use axum::{extract::State, routing::post, Json, Router};

use crate::{
    dto::{LoginRequest, LoginResponse, TokenResponse, VerifyTwoFactorRequest},
    error::AppResult,
    extract::AppJson,
    services,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/login", post(login))
        .route("/auth/verify-2fa", post(verify_two_factor))
}

/// Validates credentials and emails a one-time code. Returns a challenge id, not a JWT.
async fn login(
    State(state): State<AppState>,
    AppJson(req): AppJson<LoginRequest>,
) -> AppResult<Json<LoginResponse>> {
    Ok(Json(services::auth::start_login(&state, req).await?))
}

/// Exchanges a valid challenge id + code for a JWT access token.
async fn verify_two_factor(
    State(state): State<AppState>,
    AppJson(req): AppJson<VerifyTwoFactorRequest>,
) -> AppResult<Json<TokenResponse>> {
    Ok(Json(services::auth::complete_login(&state, req).await?))
}
