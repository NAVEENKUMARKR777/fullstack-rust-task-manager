//! Email-based two-factor login challenges.
//!
//! * The 6-digit code comes from the OS CSPRNG.
//! * Only `HMAC-SHA256(OTP_PEPPER, challenge_id ":" code)` is stored. The
//!   server-side pepper means a leaked table cannot be brute-forced offline
//!   (a plain hash of a 6-digit code could), and binding the challenge id
//!   stops a hash from being replayed against another challenge.
//! * Verification locks the row, so a code can succeed at most once even under
//!   concurrent requests; it is rejected once consumed, expired, or after
//!   `MAX_ATTEMPTS` wrong guesses.

use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, Mac};
use rand::{rngs::OsRng, Rng};
use sha2::Sha256;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    models::User,
    repo,
    services::email,
    state::AppState,
};

pub const CODE_LENGTH: usize = 6;
pub const MAX_ATTEMPTS: i32 = 5;

type HmacSha256 = Hmac<Sha256>;

pub struct IssuedChallenge {
    pub id: Uuid,
    pub expires_at: DateTime<Utc>,
}

pub fn generate_code() -> String {
    format!("{:06}", OsRng.gen_range(0..1_000_000u32))
}

fn mac(pepper: &str, challenge_id: Uuid, code: &str) -> HmacSha256 {
    let mut mac =
        HmacSha256::new_from_slice(pepper.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(challenge_id.as_bytes());
    mac.update(b":");
    mac.update(code.as_bytes());
    mac
}

pub fn hash_code(pepper: &str, challenge_id: Uuid, code: &str) -> String {
    hex::encode(mac(pepper, challenge_id, code).finalize().into_bytes())
}

/// Constant-time comparison against the stored hex digest.
pub fn verify_code(pepper: &str, challenge_id: Uuid, code: &str, stored_hash: &str) -> bool {
    match hex::decode(stored_hash) {
        Ok(expected) => mac(pepper, challenge_id, code)
            .verify_slice(&expected)
            .is_ok(),
        Err(_) => false,
    }
}

pub fn is_well_formed(code: &str) -> bool {
    code.len() == CODE_LENGTH && code.bytes().all(|b| b.is_ascii_digit())
}

/// Pulls the code out of a verification email body (dev mailbox convenience).
pub fn extract_code(body: &str) -> Option<String> {
    body.split(|c: char| !c.is_ascii_digit())
        .find(|run| run.len() == CODE_LENGTH)
        .map(str::to_owned)
}

/// Creates a challenge for a user whose password was already verified and
/// emails them the code. The insert and the email record share a transaction.
pub async fn issue_challenge(state: &AppState, user: &User) -> AppResult<IssuedChallenge> {
    let config = &state.config;
    let id = Uuid::new_v4();
    let code = generate_code();
    let code_hash = hash_code(&config.otp_pepper, id, &code);
    let expires_at = Utc::now() + Duration::seconds(config.otp_ttl_seconds);

    let mut tx = state.db.begin().await?;
    repo::challenges::insert(&mut *tx, id, user.id, &code_hash, expires_at).await?;
    email::send_verification_code(
        &mut *tx,
        user,
        &code,
        config.otp_ttl_seconds,
        config.is_development(),
    )
    .await?;
    tx.commit().await?;

    Ok(IssuedChallenge { id, expires_at })
}

/// Checks the code and consumes the challenge. Returns the user id on success.
pub async fn verify_challenge(state: &AppState, challenge_id: Uuid, code: &str) -> AppResult<Uuid> {
    let code = code.trim();
    if !is_well_formed(code) {
        return Err(AppError::BadRequest(format!(
            "Verification code must be {CODE_LENGTH} digits"
        )));
    }

    let mut tx = state.db.begin().await?;
    let challenge = repo::challenges::find_for_update(&mut *tx, challenge_id)
        .await?
        .ok_or_else(|| AppError::Unauthorized("Unknown login challenge".into()))?;

    // Early returns drop `tx`, which rolls back and releases the row lock.
    if challenge.consumed_at.is_some() {
        return Err(AppError::Unauthorized(
            "Verification code has already been used".into(),
        ));
    }
    if challenge.expires_at <= Utc::now() {
        return Err(AppError::Unauthorized(
            "Verification code has expired".into(),
        ));
    }
    if challenge.attempts >= MAX_ATTEMPTS {
        return Err(AppError::TooManyRequests(
            "Too many incorrect attempts; please log in again".into(),
        ));
    }

    if !verify_code(
        &state.config.otp_pepper,
        challenge.id,
        code,
        &challenge.code_hash,
    ) {
        repo::challenges::increment_attempts(&mut *tx, challenge.id).await?;
        tx.commit().await?;
        return Err(AppError::Unauthorized("Incorrect verification code".into()));
    }

    repo::challenges::mark_consumed(&mut *tx, challenge.id).await?;
    tx.commit().await?;
    Ok(challenge.user_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_codes_are_six_digits() {
        for _ in 0..200 {
            assert!(is_well_formed(&generate_code()));
        }
    }

    #[test]
    fn hash_verifies_only_the_right_code_and_challenge() {
        let id = Uuid::new_v4();
        let hash = hash_code("pepper", id, "123456");
        assert_ne!(hash, "123456", "code must not be stored in plain text");
        assert!(verify_code("pepper", id, "123456", &hash));
        assert!(!verify_code("pepper", id, "654321", &hash));
        assert!(!verify_code("pepper", Uuid::new_v4(), "123456", &hash));
        assert!(!verify_code("other-pepper", id, "123456", &hash));
        assert!(!verify_code("pepper", id, "123456", "not-hex"));
    }

    #[test]
    fn rejects_malformed_codes() {
        assert!(!is_well_formed("12345"));
        assert!(!is_well_formed("1234567"));
        assert!(!is_well_formed("12a456"));
    }

    #[test]
    fn extracts_code_from_email_body() {
        let body = "Hi James Bond,\n\nYour verification code is: 004217\n\nIt expires in 5 minutes";
        assert_eq!(extract_code(body).as_deref(), Some("004217"));
        assert_eq!(extract_code("no code here"), None);
    }
}
