//! Test harness: drives the real router in-process against a fresh database
//! (provided per test by `#[sqlx::test]`) with the in-memory cache.
#![allow(dead_code)]

use axum::{
    body::Body,
    http::{
        header::{AUTHORIZATION, CONTENT_TYPE},
        Method, Request, StatusCode,
    },
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use task_api::{build_app, services::cache::TaskCache, AppState, Config};
use tower::ServiceExt;
use uuid::Uuid;

pub const ADMIN_EMAIL: &str = "admin@example.com";
pub const ADMIN_PASSWORD: &str = "Admin@12345";
pub const BOND_EMAIL: &str = "jamesbond@example.com";
pub const BOND_PASSWORD: &str = "Bond@007007";

#[derive(Clone)]
pub struct TestApp {
    pub router: Router,
    pub pool: PgPool,
}

pub struct Response {
    pub status: StatusCode,
    pub body: Value,
}

impl TestApp {
    /// Uses the production default limits: 5 tasks, 3 per assignee.
    pub fn new(pool: PgPool) -> Self {
        Self::with_limits(pool, Some(5), Some(3))
    }

    pub fn with_limits(
        pool: PgPool,
        max_tasks: Option<i64>,
        max_tasks_per_assignee: Option<i64>,
    ) -> Self {
        let config = Config {
            max_tasks,
            max_tasks_per_assignee,
            database_url: String::new(),
            redis_url: None,
            jwt_secret: "test-jwt-secret".into(),
            jwt_ttl_seconds: 3600,
            otp_pepper: "test-otp-pepper".into(),
            otp_ttl_seconds: 300,
            cache_ttl_seconds: 300,
            app_env: "development".into(),
            port: 0,
        };
        let state = AppState::new(pool.clone(), TaskCache::in_memory(300), config);
        Self {
            router: build_app(state),
            pool,
        }
    }

    pub async fn call(
        &self,
        method: Method,
        uri: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> Response {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            builder = builder.header(AUTHORIZATION, format!("Bearer {token}"));
        }
        let request = match body {
            Some(body) => builder
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string())),
            None => builder.body(Body::empty()),
        }
        .unwrap();

        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
        };
        Response { status, body }
    }

    pub async fn get(&self, uri: &str, token: Option<&str>) -> Response {
        self.call(Method::GET, uri, token, None).await
    }

    pub async fn post(&self, uri: &str, token: Option<&str>, body: Value) -> Response {
        self.call(Method::POST, uri, token, Some(body)).await
    }

    pub async fn patch(&self, uri: &str, token: Option<&str>, body: Value) -> Response {
        self.call(Method::PATCH, uri, token, Some(body)).await
    }

    pub async fn seed(&self) {
        let res = self.call(Method::POST, "/seed/users", None, None).await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    }

    /// Step 1 of login; returns the challenge id.
    pub async fn start_login(&self, email: &str, password: &str) -> Uuid {
        let res = self
            .post(
                "/auth/login",
                None,
                json!({ "email": email, "password": password }),
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
        res.body["login_challenge_id"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap()
    }

    /// Reads the code from the dev mailbox.
    pub async fn latest_code(&self, email: &str) -> String {
        let res = self
            .get(&format!("/dev/email-logs/latest?email={email}"), None)
            .await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
        res.body["verification_code"].as_str().unwrap().to_owned()
    }

    pub async fn verify(&self, challenge_id: Uuid, code: &str) -> Response {
        self.post(
            "/auth/verify-2fa",
            None,
            json!({ "login_challenge_id": challenge_id, "code": code }),
        )
        .await
    }

    /// Full login + 2FA; returns the JWT.
    pub async fn login(&self, email: &str, password: &str) -> String {
        let challenge = self.start_login(email, password).await;
        let code = self.latest_code(email).await;
        let res = self.verify(challenge, &code).await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
        res.body["access_token"].as_str().unwrap().to_owned()
    }

    pub async fn create_task(&self, token: &str, title: &str, priority: &str) -> Response {
        self.post(
            "/tasks",
            Some(token),
            json!({ "title": title, "description": format!("{title} details"), "priority": priority }),
        )
        .await
    }

    /// Admin creates five tasks; returns their ids in creation order.
    pub async fn create_five_tasks(&self, admin_token: &str) -> Vec<String> {
        let specs = [
            ("Infiltrate the casino", "high"),
            ("Recover the microfilm", "medium"),
            ("Report to M", "low"),
            ("Service the Aston Martin", "medium"),
            ("Update gadget inventory", "low"),
        ];
        let mut ids = Vec::new();
        for (title, priority) in specs {
            let res = self.create_task(admin_token, title, priority).await;
            assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
            ids.push(res.body["id"].as_str().unwrap().to_owned());
        }
        ids
    }

    pub async fn assign(&self, admin_token: &str, task_ids: &[String], email: &str) -> Response {
        self.post(
            "/tasks/assign",
            Some(admin_token),
            json!({ "task_ids": task_ids, "assignee_email": email }),
        )
        .await
    }
}
