use std::time::Duration;

use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use task_api::{build_app, services::cache::TaskCache, AppState, Config};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("task_api=info,tower_http=info")),
        )
        .init();

    let config = Config::from_env()?;

    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
        .context("could not connect to PostgreSQL")?;

    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .context("database migration failed")?;
    tracing::info!("database migrations applied");

    let cache = match &config.redis_url {
        Some(url) => TaskCache::connect_redis(url, config.cache_ttl_seconds)
            .await
            .context("could not connect to Redis")?,
        None => {
            tracing::warn!(
                "REDIS_URL not set: using an in-memory cache (per process, not shared between instances)"
            );
            TaskCache::in_memory(config.cache_ttl_seconds)
        }
    };
    tracing::info!(backend = cache.backend_name(), "task cache ready");

    if config.is_development() {
        tracing::warn!("APP_ENV=development: /seed/* and /dev/* endpoints are enabled");
    }

    let addr = ("0.0.0.0", config.port);
    let state = AppState::new(db, cache, config);
    let listener = TcpListener::bind(addr).await?;
    tracing::info!("listening on http://{}", listener.local_addr()?);

    axum::serve(listener, build_app(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutting down");
}
