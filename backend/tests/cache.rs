//! view-my-tasks caching and invalidation.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;
use task_api::services::cache::TaskCache;
use uuid::Uuid;

async fn hit(app: &TestApp, token: &str) -> (bool, u64) {
    let res = app.get("/tasks/view-my-tasks", Some(token)).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    (
        res.body["cache"]["hit"].as_bool().unwrap(),
        res.body["summary"]["total_assigned_tasks"]
            .as_u64()
            .unwrap(),
    )
}

#[sqlx::test]
async fn second_call_is_a_cache_hit(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let bond = app.login(BOND_EMAIL, BOND_PASSWORD).await;
    assert_eq!(hit(&app, &bond).await, (false, 0));
    assert_eq!(hit(&app, &bond).await, (true, 0));
}

#[sqlx::test]
async fn cache_is_per_user(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let bond = app.login(BOND_EMAIL, BOND_PASSWORD).await;
    assert!(!hit(&app, &bond).await.0);
    // Bond's warm cache does not make Admin's first call a hit.
    assert!(!hit(&app, &admin).await.0);
}

#[sqlx::test]
async fn assignment_invalidates_the_assignee_cache(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let bond = app.login(BOND_EMAIL, BOND_PASSWORD).await;
    let ids = app.create_five_tasks(&admin).await;

    app.assign(&admin, &ids[..2], BOND_EMAIL).await;
    assert_eq!(hit(&app, &bond).await, (false, 2));
    assert_eq!(hit(&app, &bond).await, (true, 2));

    app.assign(&admin, &ids[2..3], BOND_EMAIL).await;
    assert_eq!(
        hit(&app, &bond).await,
        (false, 3),
        "stale cache after assignment"
    );
    assert_eq!(hit(&app, &bond).await, (true, 3));
}

#[sqlx::test]
async fn reassignment_invalidates_the_previous_assignee_cache(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let bond = app.login(BOND_EMAIL, BOND_PASSWORD).await;
    let ids = app.create_five_tasks(&admin).await;

    app.assign(&admin, &ids[..3], BOND_EMAIL).await;
    assert_eq!(hit(&app, &bond).await, (false, 3));
    assert_eq!(hit(&app, &bond).await, (true, 3));

    // Moving a task away from Bond must refresh Bond's list too.
    app.assign(&admin, &ids[..1], ADMIN_EMAIL).await;
    assert_eq!(hit(&app, &bond).await, (false, 2));
}

#[sqlx::test]
async fn task_update_invalidates_the_assignee_cache(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let bond = app.login(BOND_EMAIL, BOND_PASSWORD).await;
    let ids = app.create_five_tasks(&admin).await;
    app.assign(&admin, &ids[..3], BOND_EMAIL).await;
    hit(&app, &bond).await;
    assert!(hit(&app, &bond).await.0);

    let res = app
        .patch(
            &format!("/tasks/{}", ids[0]),
            Some(&admin),
            json!({ "status": "done" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);

    let after = app.get("/tasks/view-my-tasks", Some(&bond)).await;
    assert_eq!(after.body["cache"]["hit"], false);
    let updated = after.body["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == ids[0].as_str())
        .unwrap();
    assert_eq!(updated["status"], "done");
}

#[sqlx::test]
async fn dev_reset_clears_tasks_and_cache(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let bond = app.login(BOND_EMAIL, BOND_PASSWORD).await;
    let ids = app.create_five_tasks(&admin).await;
    app.assign(&admin, &ids[..3], BOND_EMAIL).await;
    hit(&app, &bond).await;

    let reset = app
        .call(axum::http::Method::POST, "/dev/reset", None, None)
        .await;
    assert_eq!(reset.status, StatusCode::OK);
    assert_eq!(hit(&app, &bond).await, (false, 0));
}

/// Exercises the real Redis backend when `REDIS_URL` is set (as it is in the
/// docker compose test profile); skipped otherwise.
#[tokio::test]
async fn redis_cache_roundtrip_when_available() {
    let Ok(url) = std::env::var("REDIS_URL") else {
        eprintln!("REDIS_URL not set; skipping Redis test");
        return;
    };
    let cache = TaskCache::connect_redis(&url, 60)
        .await
        .expect("connect to redis");
    let user = Uuid::new_v4();

    assert_eq!(cache.get::<Vec<String>>(user).await, None);
    cache.set(user, &vec!["a".to_owned()]).await;
    assert_eq!(
        cache.get::<Vec<String>>(user).await,
        Some(vec!["a".to_owned()])
    );
    cache.invalidate([user]).await;
    assert_eq!(cache.get::<Vec<String>>(user).await, None);
}
