use std::sync::Arc;

use sqlx::PgPool;

use crate::{config::Config, services::cache::TaskCache};

/// Shared application state; cheap to clone (everything inside is reference counted).
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cache: TaskCache,
    pub config: Arc<Config>,
}

impl AppState {
    pub fn new(db: PgPool, cache: TaskCache, config: Config) -> Self {
        Self {
            db,
            cache,
            config: Arc::new(config),
        }
    }
}
