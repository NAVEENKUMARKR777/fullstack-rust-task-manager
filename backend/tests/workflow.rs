//! The assessment's required end-to-end workflow, steps 1-11.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn full_validation_workflow(pool: PgPool) {
    let app = TestApp::new(pool);

    // 1. Create Admin and James Bond.
    let seeded = app
        .call(axum::http::Method::POST, "/seed/users", None, None)
        .await;
    assert_eq!(seeded.status, StatusCode::OK);
    let emails: Vec<&str> = seeded.body["users"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["email"].as_str().unwrap())
        .collect();
    assert!(emails.contains(&ADMIN_EMAIL) && emails.contains(&BOND_EMAIL));
    assert!(
        seeded.body["users"][0].get("hashed_password").is_none(),
        "password hashes must never be returned"
    );

    // 2-4. Admin logs in with 2FA.
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;

    // 5. Admin creates exactly five tasks.
    let ids = app.create_five_tasks(&admin).await;
    let all = app.get("/tasks", Some(&admin)).await;
    assert_eq!(all.body.as_array().unwrap().len(), 5);

    // 6. Assign exactly three (high, medium, low) to James Bond.
    let assigned = app.assign(&admin, &ids[..3], BOND_EMAIL).await;
    assert_eq!(assigned.status, StatusCode::OK, "{:?}", assigned.body);
    assert_eq!(assigned.body["tasks"].as_array().unwrap().len(), 3);

    // 7-8. James Bond logs in with 2FA.
    let bond = app.login(BOND_EMAIL, BOND_PASSWORD).await;

    // 9. James Bond cannot create a task.
    let forbidden = app.create_task(&bond, "Rogue task", "high").await;
    assert_eq!(forbidden.status, StatusCode::FORBIDDEN);
    assert_eq!(forbidden.body["error"]["code"], "forbidden");

    // 10. James Bond sees exactly his three tasks, from the database.
    let first = app.get("/tasks/view-my-tasks", Some(&bond)).await;
    assert_eq!(first.status, StatusCode::OK);
    let body = &first.body;
    assert_eq!(body["user"]["email"], BOND_EMAIL);
    assert_eq!(body["user"]["role"], "staff");
    assert_eq!(body["summary"]["total_assigned_tasks"], 3);
    assert_eq!(body["cache"]["hit"], false);
    let tasks = body["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 3);
    let priorities: Vec<&str> = tasks
        .iter()
        .map(|t| t["priority"].as_str().unwrap())
        .collect();
    assert_eq!(priorities, ["high", "medium", "low"]);
    for task in tasks {
        assert_eq!(task["assigned_to"], BOND_EMAIL);
        assert_eq!(task["status"], "todo");
        assert!(ids[..3].contains(&task["id"].as_str().unwrap().to_owned()));
    }

    // 11. The same call again is served from the cache.
    let second = app.get("/tasks/view-my-tasks", Some(&bond)).await;
    assert_eq!(second.body["cache"]["hit"], true);
    assert_eq!(second.body["tasks"], first.body["tasks"]);
    assert_eq!(second.body["summary"], json!({ "total_assigned_tasks": 3 }));
}

#[sqlx::test]
async fn admin_with_no_assignments_sees_empty_list(pool: PgPool) {
    let app = TestApp::new(pool);
    app.seed().await;
    let admin = app.login(ADMIN_EMAIL, ADMIN_PASSWORD).await;
    let res = app.get("/tasks/view-my-tasks", Some(&admin)).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["summary"]["total_assigned_tasks"], 0);
    assert_eq!(res.body["tasks"], json!([]));
}

#[sqlx::test]
async fn seeding_is_idempotent(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    app.seed().await;
    app.seed().await;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 2);
}
