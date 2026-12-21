//! Login and email 2FA rules.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;
use task_api::services::two_factor::MAX_ATTEMPTS;
use uuid::Uuid;

/// A valid code that is guaranteed to differ from `code`.
fn wrong_code(code: &str) -> String {
    if code == "000000" { "111111" } else { "000000" }.to_owned()
}

#[sqlx::test]
async fn login_returns_a_challenge_not_a_token(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;

    let res = app
        .post(
            "/auth/login",
            None,
            json!({ "email": ADMIN_EMAIL, "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(res.body["login_challenge_id"].is_string());
    assert!(res.body.get("access_token").is_none());
    assert!(res.body.get("token").is_none());

    let email = app.get("/dev/email-logs/latest", None).await;
    assert_eq!(email.body["to_email"], ADMIN_EMAIL);
    assert_eq!(email.body["verification_code"].as_str().unwrap().len(), 6);
}

#[sqlx::test]
async fn email_lookup_is_case_insensitive(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let res = app
        .post(
            "/auth/login",
            None,
            json!({ "email": "  Admin@Example.COM ", "password": ADMIN_PASSWORD }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
}

#[sqlx::test]
async fn bad_credentials_are_rejected_without_a_challenge(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    app.seed().await;

    for (email, password) in [
        (ADMIN_EMAIL, "wrong"),
        ("nobody@example.com", ADMIN_PASSWORD),
    ] {
        let res = app
            .post(
                "/auth/login",
                None,
                json!({ "email": email, "password": password }),
            )
            .await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED);
        // Same message either way: no user enumeration.
        assert_eq!(res.body["error"]["message"], "Invalid email or password");
    }
    let challenges: i64 = sqlx::query_scalar("SELECT count(*) FROM login_challenges")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(challenges, 0);
}

#[sqlx::test]
async fn correct_code_returns_jwt(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let challenge = app.start_login(BOND_EMAIL, BOND_PASSWORD).await;
    let code = app.latest_code(BOND_EMAIL).await;

    let res = app.verify(challenge, &code).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["token_type"], "Bearer");
    assert_eq!(res.body["user"]["email"], BOND_EMAIL);
    assert_eq!(res.body["user"]["role"], "staff");
    let token = res.body["access_token"].as_str().unwrap();
    assert_eq!(token.split('.').count(), 3, "should be a JWT");

    let me = app.get("/tasks/view-my-tasks", Some(token)).await;
    assert_eq!(me.status, StatusCode::OK);
}

#[sqlx::test]
async fn code_is_not_stored_in_plain_text(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    app.seed().await;
    let challenge = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let code = app.latest_code(ADMIN_EMAIL).await;

    let stored: String = sqlx::query_scalar("SELECT code_hash FROM login_challenges WHERE id = $1")
        .bind(challenge)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_ne!(stored, code);
    assert!(!stored.contains(&code));
    assert_eq!(stored.len(), 64, "hex-encoded HMAC-SHA256");
}

#[sqlx::test]
async fn incorrect_code_is_rejected(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let challenge = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let code = app.latest_code(ADMIN_EMAIL).await;

    let res = app.verify(challenge, &wrong_code(&code)).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.body["error"]["message"], "Incorrect verification code");
    assert!(res.body.get("access_token").is_none());

    // The right code still works afterwards (attempts remain).
    assert_eq!(app.verify(challenge, &code).await.status, StatusCode::OK);
}

#[sqlx::test]
async fn malformed_code_is_a_bad_request(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let challenge = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let res = app.verify(challenge, "12ab").await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn expired_code_is_rejected(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    app.seed().await;
    let challenge = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let code = app.latest_code(ADMIN_EMAIL).await;

    // Simulate the 5 minutes passing.
    sqlx::query(
        "UPDATE login_challenges SET expires_at = now() - interval '1 second' WHERE id = $1",
    )
    .bind(challenge)
    .execute(&pool)
    .await
    .unwrap();

    let res = app.verify(challenge, &code).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        res.body["error"]["message"],
        "Verification code has expired"
    );
}

#[sqlx::test]
async fn challenge_expires_five_minutes_after_login(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    app.seed().await;
    let challenge = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let seconds: f64 = sqlx::query_scalar(
        "SELECT EXTRACT(EPOCH FROM (expires_at - created_at))::float8 FROM login_challenges WHERE id = $1",
    )
    .bind(challenge)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!((seconds - 300.0).abs() < 2.0, "ttl was {seconds}s");
}

#[sqlx::test]
async fn reused_code_is_rejected(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let challenge = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let code = app.latest_code(ADMIN_EMAIL).await;

    assert_eq!(app.verify(challenge, &code).await.status, StatusCode::OK);
    let reused = app.verify(challenge, &code).await;
    assert_eq!(reused.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        reused.body["error"]["message"],
        "Verification code has already been used"
    );
}

#[sqlx::test]
async fn too_many_wrong_attempts_lock_the_challenge(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let challenge = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let code = app.latest_code(ADMIN_EMAIL).await;
    let wrong = wrong_code(&code);

    for _ in 0..MAX_ATTEMPTS {
        assert_eq!(
            app.verify(challenge, &wrong).await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    // Even the correct code is refused now.
    let res = app.verify(challenge, &code).await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test]
async fn unknown_challenge_is_rejected(pool: PgPool) {
    let app = TestApp::new(pool);
    let res = app.verify(Uuid::new_v4(), "123456").await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn code_from_one_challenge_does_not_unlock_another(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let first = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let first_code = app.latest_code(ADMIN_EMAIL).await;
    let second = app.start_login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let second_code = app.latest_code(ADMIN_EMAIL).await;

    if first_code != second_code {
        assert_eq!(
            app.verify(second, &first_code).await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(app.verify(first, &first_code).await.status, StatusCode::OK);
    assert_eq!(
        app.verify(second, &second_code).await.status,
        StatusCode::OK
    );
}
