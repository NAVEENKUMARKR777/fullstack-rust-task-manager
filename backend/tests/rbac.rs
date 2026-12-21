//! Role-based access control and request validation.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test]
async fn protected_routes_require_a_token(pool: PgPool) {
    let app = TestApp::new(pool);
    assert_eq!(
        app.get("/tasks/view-my-tasks", None).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.get("/tasks", None).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.post("/tasks", None, json!({ "title": "x" }))
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let garbage = app.get("/tasks/view-my-tasks", Some("not.a.jwt")).await;
    assert_eq!(garbage.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn staff_cannot_create_assign_or_list_all(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let bond = app.login(BOND_EMAIL, BOND_PASSWORD).await;
    let ids = app.create_five_tasks(&admin).await;

    assert_eq!(
        app.create_task(&bond, "Nope", "low").await.status,
        StatusCode::FORBIDDEN
    );
    // 403 is decided before the body is even parsed.
    assert_eq!(
        app.post("/tasks", Some(&bond), json!({})).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.assign(&bond, &ids, BOND_EMAIL).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.get("/tasks", Some(&bond)).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.get("/users", Some(&bond)).await.status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test]
async fn staff_only_sees_own_tasks(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let ids = app.create_five_tasks(&admin).await;
    app.assign(&admin, &ids[..3], BOND_EMAIL).await;
    app.assign(&admin, &ids[3..], ADMIN_EMAIL).await;

    let bond = app.login(BOND_EMAIL, BOND_PASSWORD).await;
    let mine = app.get("/tasks/view-my-tasks", Some(&bond)).await;
    let tasks = mine.body["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 3);
    assert!(tasks.iter().all(|t| t["assigned_to"] == BOND_EMAIL));
}

#[sqlx::test]
async fn staff_can_only_change_status_of_own_task(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let ids = app.create_five_tasks(&admin).await;
    app.assign(&admin, &ids[..1], BOND_EMAIL).await;
    let bond = app.login(BOND_EMAIL, BOND_PASSWORD).await;

    let own = format!("/tasks/{}", ids[0]);
    let ok = app
        .patch(&own, Some(&bond), json!({ "status": "in_progress" }))
        .await;
    assert_eq!(ok.status, StatusCode::OK);
    assert_eq!(ok.body["status"], "in_progress");

    let rename = app
        .patch(&own, Some(&bond), json!({ "title": "Mine now" }))
        .await;
    assert_eq!(rename.status, StatusCode::FORBIDDEN);

    let other = format!("/tasks/{}", ids[1]);
    let not_mine = app
        .patch(&other, Some(&bond), json!({ "status": "done" }))
        .await;
    assert_eq!(not_mine.status, StatusCode::FORBIDDEN);

    let admin_edit = app
        .patch(
            &other,
            Some(&admin),
            json!({ "title": "Renamed", "priority": "high" }),
        )
        .await;
    assert_eq!(admin_edit.status, StatusCode::OK);
    assert_eq!(admin_edit.body["title"], "Renamed");
    assert_eq!(admin_edit.body["priority"], "high");
}

#[sqlx::test]
async fn task_input_is_validated(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;

    let blank = app
        .post("/tasks", Some(&admin), json!({ "title": "   " }))
        .await;
    assert_eq!(blank.status, StatusCode::BAD_REQUEST);

    let bad_priority = app
        .post(
            "/tasks",
            Some(&admin),
            json!({ "title": "x", "priority": "urgent" }),
        )
        .await;
    assert_eq!(bad_priority.status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_priority.body["error"]["code"], "bad_request");

    let too_long = app
        .post("/tasks", Some(&admin), json!({ "title": "x".repeat(201) }))
        .await;
    assert_eq!(too_long.status, StatusCode::BAD_REQUEST);

    let defaults = app
        .post("/tasks", Some(&admin), json!({ "title": "Defaults" }))
        .await;
    assert_eq!(defaults.status, StatusCode::CREATED);
    assert_eq!(defaults.body["status"], "todo");
    assert_eq!(defaults.body["priority"], "medium");
    assert_eq!(defaults.body["assigned_to"], serde_json::Value::Null);
}

#[sqlx::test]
async fn assignment_is_validated(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let ids = app.create_five_tasks(&admin).await;

    assert_eq!(
        app.assign(&admin, &[], BOND_EMAIL).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        app.assign(&admin, &ids[..1], "ghost@example.com")
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    // One unknown id fails the whole request; nothing is assigned.
    let mixed = vec![ids[0].clone(), Uuid::new_v4().to_string()];
    assert_eq!(
        app.assign(&admin, &mixed, BOND_EMAIL).await.status,
        StatusCode::NOT_FOUND
    );
    let bond = app.login(BOND_EMAIL, BOND_PASSWORD).await;
    let mine = app.get("/tasks/view-my-tasks", Some(&bond)).await;
    assert_eq!(mine.body["summary"]["total_assigned_tasks"], 0);

    // Duplicate ids are collapsed.
    let dupes = vec![ids[0].clone(), ids[0].clone()];
    let res = app.assign(&admin, &dupes, BOND_EMAIL).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["tasks"].as_array().unwrap().len(), 1);
}
