use crate::{
    auth::{jwt, password},
    dto::{LoginRequest, LoginResponse, TokenResponse, UserResponse, VerifyTwoFactorRequest},
    error::{AppError, AppResult},
    repo,
    services::two_factor,
    state::AppState,
};

pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

/// Step 1: check email + password, then start a 2FA challenge. No token yet.
pub async fn start_login(state: &AppState, req: LoginRequest) -> AppResult<LoginResponse> {
    let email = normalize_email(&req.email);
    if email.is_empty() || req.password.is_empty() {
        return Err(AppError::BadRequest(
            "Email and password are required".into(),
        ));
    }

    let user = repo::users::find_by_email(&state.db, &email).await?;
    let stored_hash = user.as_ref().map(|u| u.hashed_password.clone());
    let password_ok = password::verify_password(req.password, stored_hash).await?;

    // One message for both cases, so the API does not reveal which emails exist.
    let user = match user {
        Some(user) if password_ok => user,
        _ => return Err(AppError::Unauthorized("Invalid email or password".into())),
    };

    let challenge = two_factor::issue_challenge(state, &user).await?;
    Ok(LoginResponse {
        login_challenge_id: challenge.id,
        expires_at: challenge.expires_at,
        message: "A verification code was sent to your email. Submit it to /auth/verify-2fa."
            .into(),
    })
}

/// Step 2: verify the emailed code and issue the JWT.
pub async fn complete_login(
    state: &AppState,
    req: VerifyTwoFactorRequest,
) -> AppResult<TokenResponse> {
    let user_id = two_factor::verify_challenge(state, req.login_challenge_id, &req.code).await?;
    let user = repo::users::find_by_id(&state.db, user_id)
        .await?
        .ok_or_else(|| AppError::Unauthorized("User no longer exists".into()))?;

    let ttl = state.config.jwt_ttl_seconds;
    let access_token = jwt::issue(&state.config.jwt_secret, &user, ttl)?;
    Ok(TokenResponse {
        access_token,
        token_type: "Bearer",
        expires_in: ttl,
        user: UserResponse::from(&user),
    })
}
