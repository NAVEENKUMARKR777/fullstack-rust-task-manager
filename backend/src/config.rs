use std::{fmt::Display, str::FromStr};

use anyhow::{bail, Context};

/// Runtime configuration, read from environment variables.
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    /// When unset the API falls back to an in-process cache (single instance only).
    pub redis_url: Option<String>,
    pub jwt_secret: String,
    pub jwt_ttl_seconds: i64,
    /// Server-side secret mixed into the HMAC of one-time codes.
    pub otp_pepper: String,
    pub otp_ttl_seconds: i64,
    pub cache_ttl_seconds: u64,
    /// Most tasks that may exist (`MAX_TASKS`, default 5; 0 = unlimited).
    pub max_tasks: Option<i64>,
    /// Most tasks one user may have assigned (`MAX_TASKS_PER_ASSIGNEE`,
    /// default 3; 0 = unlimited).
    pub max_tasks_per_assignee: Option<i64>,
    pub app_env: String,
    pub port: u16,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let app_env = env_or("APP_ENV", "development");
        let is_dev = app_env == "development";

        Ok(Self {
            database_url: std::env::var("DATABASE_URL").context("DATABASE_URL must be set")?,
            redis_url: std::env::var("REDIS_URL")
                .ok()
                .filter(|v| !v.trim().is_empty()),
            jwt_secret: secret("JWT_SECRET", is_dev)?,
            jwt_ttl_seconds: parse_or("JWT_TTL_SECONDS", 3600)?,
            otp_pepper: secret("OTP_PEPPER", is_dev)?,
            otp_ttl_seconds: parse_or("OTP_TTL_SECONDS", 300)?,
            cache_ttl_seconds: parse_or("CACHE_TTL_SECONDS", 300)?,
            max_tasks: limit("MAX_TASKS", 5)?,
            max_tasks_per_assignee: limit("MAX_TASKS_PER_ASSIGNEE", 3)?,
            port: parse_or("PORT", 8080)?,
            app_env,
        })
    }

    /// Development mode mounts the seed and dev-mailbox endpoints.
    pub fn is_development(&self) -> bool {
        self.app_env == "development"
    }
}

fn env_or(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| default.to_owned())
}

fn parse_or<T>(name: &str, default: T) -> anyhow::Result<T>
where
    T: FromStr,
    T::Err: Display,
{
    match std::env::var(name) {
        Ok(raw) if !raw.trim().is_empty() => raw
            .trim()
            .parse()
            .map_err(|e| anyhow::anyhow!("{name} is invalid: {e}")),
        _ => Ok(default),
    }
}

/// A non-negative limit where 0 means "unlimited" (`None`).
fn limit(name: &str, default: i64) -> anyhow::Result<Option<i64>> {
    match parse_or(name, default)? {
        n if n < 0 => bail!("{name} must be 0 (unlimited) or a positive number"),
        0 => Ok(None),
        n => Ok(Some(n)),
    }
}

/// Secrets may fall back to an insecure placeholder in development only.
fn secret(name: &str, is_dev: bool) -> anyhow::Result<String> {
    match std::env::var(name) {
        Ok(v) if !v.trim().is_empty() => Ok(v),
        _ if is_dev => Ok(format!("dev-insecure-{}", name.to_lowercase())),
        _ => bail!("{name} must be set when APP_ENV is not 'development'"),
    }
}
