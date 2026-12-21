//! Business logic. Route handlers stay thin and delegate here; this layer
//! enforces the rules and talks to `crate::repo` and the cache.

pub mod auth;
pub mod cache;
pub mod email;
pub mod seed;
pub mod tasks;
pub mod two_factor;
