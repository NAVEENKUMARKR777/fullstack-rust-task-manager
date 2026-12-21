//! Data access. Every SQL statement in the application lives in this module.
//!
//! Functions take `impl PgExecutor` so they work both with the pool and
//! inside a transaction (`&mut *tx`). Queries are checked at runtime
//! (`query_as::<_, T>`), so building the crate needs no live database.

pub mod challenges;
pub mod email_logs;
pub mod tasks;
pub mod users;
