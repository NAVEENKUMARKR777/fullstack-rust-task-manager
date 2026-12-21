//! "Exactly 5 tasks" / "exactly 3 assigned to James Bond": the API enforces
//! these as upper limits (MAX_TASKS=5, MAX_TASKS_PER_ASSIGNEE=3 by default).

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

async fn task_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM tasks")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn bond_task_count(app: &TestApp) -> u64 {
    let bond = app.login(BOND_EMAIL, BOND_PASSWORD).await;
    let res = app.get("/tasks/view-my-tasks", Some(&bond)).await;
    res.body["summary"]["total_assigned_tasks"]
        .as_u64()
        .unwrap()
}

#[sqlx::test]
async fn sixth_task_is_rejected(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    app.create_five_tasks(&admin).await;

    let sixth = app.create_task(&admin, "One too many", "low").await;
    assert_eq!(sixth.status, StatusCode::CONFLICT);
    assert_eq!(sixth.body["error"]["code"], "conflict");
    assert!(sixth.body["error"]["message"]
        .as_str()
        .unwrap()
        .contains("at most 5 tasks"));
    assert_eq!(task_count(&pool).await, 5);
}

#[sqlx::test]
async fn concurrent_creates_cannot_exceed_the_limit(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;

    // Fire 8 creates at once; the advisory lock must let exactly 5 through.
    let handles: Vec<_> = (0..8)
        .map(|i| {
            let (app, admin) = (app.clone(), admin.clone());
            tokio::spawn(async move { app.create_task(&admin, &format!("Task {i}"), "low").await })
        })
        .collect();
    let mut results = Vec::new();
    for handle in handles {
        results.push(handle.await.unwrap());
    }

    let created = results
        .iter()
        .filter(|r| r.status == StatusCode::CREATED)
        .count();
    let conflicts = results
        .iter()
        .filter(|r| r.status == StatusCode::CONFLICT)
        .count();
    assert_eq!((created, conflicts), (5, 3));
    assert_eq!(task_count(&pool).await, 5);
}

#[sqlx::test]
async fn fourth_task_for_the_same_user_is_rejected(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let ids = app.create_five_tasks(&admin).await;

    assert_eq!(
        app.assign(&admin, &ids[..3], BOND_EMAIL).await.status,
        StatusCode::OK
    );

    let fourth = app.assign(&admin, &ids[3..4], BOND_EMAIL).await;
    assert_eq!(fourth.status, StatusCode::CONFLICT);
    let message = fourth.body["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("James Bond can have at most 3"),
        "{message}"
    );
    assert_eq!(bond_task_count(&app).await, 3);
}

#[sqlx::test]
async fn oversized_batch_is_rejected_atomically(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let ids = app.create_five_tasks(&admin).await;

    let res = app.assign(&admin, &ids[..4], BOND_EMAIL).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(bond_task_count(&app).await, 0, "nothing may be assigned");
}

#[sqlx::test]
async fn reassigning_tasks_already_held_does_not_double_count(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let ids = app.create_five_tasks(&admin).await;

    assert_eq!(
        app.assign(&admin, &ids[..3], BOND_EMAIL).await.status,
        StatusCode::OK
    );
    // Same three again: still 3, so allowed.
    assert_eq!(
        app.assign(&admin, &ids[..3], BOND_EMAIL).await.status,
        StatusCode::OK
    );

    // Freeing a slot by moving one task away allows a different one in.
    assert_eq!(
        app.assign(&admin, &ids[..1], ADMIN_EMAIL).await.status,
        StatusCode::OK
    );
    assert_eq!(
        app.assign(&admin, &ids[3..4], BOND_EMAIL).await.status,
        StatusCode::OK
    );
    assert_eq!(bond_task_count(&app).await, 3);
}

#[sqlx::test]
async fn limits_are_reported_and_configurable(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let limits = app.get("/tasks/limits", Some(&admin)).await;
    assert_eq!(limits.status, StatusCode::OK);
    assert_eq!(
        limits.body,
        json!({ "max_tasks": 5, "max_tasks_per_assignee": 3 })
    );

    // 0 in the environment means unlimited (None here).
    let unlimited = TestApp::with_limits(pool.clone(), None, None);
    let admin = unlimited.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let ids = unlimited.create_five_tasks(&admin).await;
    let sixth = unlimited.create_task(&admin, "Sixth", "low").await;
    assert_eq!(sixth.status, StatusCode::CREATED);
    let mut all = ids.clone();
    all.push(sixth.body["id"].as_str().unwrap().to_owned());
    assert_eq!(
        unlimited.assign(&admin, &all, BOND_EMAIL).await.status,
        StatusCode::OK
    );
    let limits = unlimited.get("/tasks/limits", Some(&admin)).await;
    assert_eq!(
        limits.body,
        json!({ "max_tasks": null, "max_tasks_per_assignee": null })
    );
}
