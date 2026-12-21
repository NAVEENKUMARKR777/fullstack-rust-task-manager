//! Per-user cache for the view-my-tasks payload.
//!
//! Redis is used in every real deployment (docker compose). The in-memory
//! variant exists for tests and for running without Redis; its limitation is
//! that it is per process, so several API instances would not share it and
//! could not invalidate each other's entries.
//!
//! The cache is an optimisation, never a source of truth: any Redis error is
//! logged and treated as a miss so the request falls back to the database.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, PoisonError, RwLock},
    time::{Duration, Instant},
};

use redis::{aio::ConnectionManager, AsyncCommands};
use serde::{de::DeserializeOwned, Serialize};
use uuid::Uuid;

const KEY_PREFIX: &str = "tasks:user:";

type MemoryStore = Arc<RwLock<HashMap<String, (Instant, String)>>>;

#[derive(Clone)]
pub enum TaskCache {
    Redis {
        conn: Box<ConnectionManager>,
        ttl_seconds: u64,
    },
    Memory {
        entries: MemoryStore,
        ttl: Duration,
    },
}

impl TaskCache {
    pub async fn connect_redis(url: &str, ttl_seconds: u64) -> anyhow::Result<Self> {
        let client = redis::Client::open(url)?;
        let conn = ConnectionManager::new(client).await?;
        Ok(Self::Redis {
            conn: Box::new(conn),
            ttl_seconds,
        })
    }

    pub fn in_memory(ttl_seconds: u64) -> Self {
        Self::Memory {
            entries: Arc::default(),
            ttl: Duration::from_secs(ttl_seconds),
        }
    }

    pub fn backend_name(&self) -> &'static str {
        match self {
            Self::Redis { .. } => "redis",
            Self::Memory { .. } => "in-memory",
        }
    }

    pub fn key(user_id: Uuid) -> String {
        format!("{KEY_PREFIX}{user_id}")
    }

    pub async fn get<T: DeserializeOwned>(&self, user_id: Uuid) -> Option<T> {
        let key = Self::key(user_id);
        let raw = match self {
            Self::Redis { conn, .. } => {
                let mut conn = ConnectionManager::clone(conn);
                match conn.get::<_, Option<String>>(&key).await {
                    Ok(value) => value,
                    Err(e) => {
                        tracing::warn!(error = %e, %key, "cache read failed; treating as miss");
                        None
                    }
                }
            }
            Self::Memory { entries, .. } => {
                let entries = entries.read().unwrap_or_else(PoisonError::into_inner);
                entries
                    .get(&key)
                    .filter(|(expires_at, _)| *expires_at > Instant::now())
                    .map(|(_, value)| value.clone())
            }
        }?;

        match serde_json::from_str(&raw) {
            Ok(value) => Some(value),
            Err(e) => {
                tracing::warn!(error = %e, %key, "cached value is unreadable; treating as miss");
                None
            }
        }
    }

    pub async fn set<T: Serialize>(&self, user_id: Uuid, value: &T) {
        let key = Self::key(user_id);
        let raw = match serde_json::to_string(value) {
            Ok(raw) => raw,
            Err(e) => {
                tracing::warn!(error = %e, "could not serialize cache value");
                return;
            }
        };
        match self {
            Self::Redis { conn, ttl_seconds } => {
                let mut conn = ConnectionManager::clone(conn);
                if let Err(e) = conn.set_ex::<_, _, ()>(&key, raw, *ttl_seconds).await {
                    tracing::warn!(error = %e, %key, "cache write failed");
                }
            }
            Self::Memory { entries, ttl } => {
                let mut entries = entries.write().unwrap_or_else(PoisonError::into_inner);
                entries.insert(key, (Instant::now() + *ttl, raw));
            }
        }
    }

    /// Drops the cached task lists of the given users.
    pub async fn invalidate(&self, user_ids: impl IntoIterator<Item = Uuid>) {
        let keys: Vec<String> = user_ids
            .into_iter()
            .collect::<HashSet<_>>()
            .into_iter()
            .map(Self::key)
            .collect();
        if keys.is_empty() {
            return;
        }
        tracing::debug!(?keys, "invalidating task cache");
        match self {
            Self::Redis { conn, .. } => {
                let mut conn = ConnectionManager::clone(conn);
                if let Err(e) = conn.del::<_, ()>(&keys).await {
                    tracing::warn!(error = %e, ?keys, "cache invalidation failed; entries expire by TTL");
                }
            }
            Self::Memory { entries, .. } => {
                let mut entries = entries.write().unwrap_or_else(PoisonError::into_inner);
                for key in &keys {
                    entries.remove(key);
                }
            }
        }
    }

    /// Drops every cached task list (used by the dev reset endpoint).
    pub async fn clear_all(&self) {
        match self {
            Self::Redis { conn, .. } => {
                let mut conn = ConnectionManager::clone(conn);
                let keys: Vec<String> = match redis::cmd("KEYS")
                    .arg(format!("{KEY_PREFIX}*"))
                    .query_async(&mut conn)
                    .await
                {
                    Ok(keys) => keys,
                    Err(e) => {
                        tracing::warn!(error = %e, "could not list cache keys");
                        return;
                    }
                };
                if !keys.is_empty() {
                    if let Err(e) = conn.del::<_, ()>(&keys).await {
                        tracing::warn!(error = %e, "could not clear cache");
                    }
                }
            }
            Self::Memory { entries, .. } => {
                entries
                    .write()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn memory_cache_set_get_invalidate() {
        let cache = TaskCache::in_memory(60);
        let user = Uuid::new_v4();
        assert_eq!(cache.get::<Vec<u32>>(user).await, None);

        cache.set(user, &vec![1, 2, 3]).await;
        assert_eq!(cache.get::<Vec<u32>>(user).await, Some(vec![1, 2, 3]));

        cache.invalidate([user]).await;
        assert_eq!(cache.get::<Vec<u32>>(user).await, None);
    }

    #[tokio::test]
    async fn memory_cache_entries_expire() {
        let cache = TaskCache::in_memory(0);
        let user = Uuid::new_v4();
        cache.set(user, &1u32).await;
        assert_eq!(cache.get::<u32>(user).await, None);
    }

    #[tokio::test]
    async fn invalidation_is_per_user() {
        let cache = TaskCache::in_memory(60);
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        cache.set(a, &"a").await;
        cache.set(b, &"b").await;
        cache.invalidate([a]).await;
        assert_eq!(cache.get::<String>(a).await, None);
        assert_eq!(cache.get::<String>(b).await, Some("b".to_owned()));
    }
}
