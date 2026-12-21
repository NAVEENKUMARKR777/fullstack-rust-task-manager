//! Task management API.
//!
//! Layers: `routes` (HTTP) -> `services` (business rules) -> `repo` (SQL).
//! `models` are database rows; `dto` is the JSON contract.

pub mod auth;
pub mod config;
pub mod dto;
pub mod error;
pub mod extract;
pub mod models;
pub mod repo;
pub mod routes;
pub mod services;
pub mod state;

use axum::Router;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

pub use config::Config;
pub use state::AppState;

/// Builds the full router. Shared by `main` and the integration tests.
pub fn build_app(state: AppState) -> Router {
    let mut router = Router::new()
        .merge(routes::health::router())
        .merge(routes::auth::router())
        .merge(routes::tasks::router())
        .merge(routes::users::router());

    if state.config.is_development() {
        router = router
            .merge(routes::seed::router())
            .merge(routes::dev::router());
    }

    router
        .layer(TraceLayer::new_for_http())
        // Local development: the frontend proxies /api, but direct calls from
        // other origins (e.g. `npm run dev` without proxy) are allowed too.
        .layer(CorsLayer::permissive())
        .with_state(state)
}
