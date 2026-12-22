//! The [`Dialect`] and [`DialectAdapter`] traits. A database's dialect lives in its driver crate
//! (`kiseri-sqlite`, `kiseri-postgres`).
//!
//! Since v0.1.0.

// Kept as `dialect.rs` to mirror Kysely's file layout.
#[allow(clippy::module_inception)]
mod dialect;
mod dialect_adapter;

pub use dialect::Dialect;
pub use dialect_adapter::{DialectAdapter, MigrationLock, SavepointCommand};
