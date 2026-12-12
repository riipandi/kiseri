//! The dialects, as in Kysely's `dialect/` folder: each holds a query compiler and an adapter.
//! The drivers live in the driver crates.
//!
//! Since v0.1.0.

// Kept as `dialect.rs` to mirror Kysely's file layout.
#[allow(clippy::module_inception)]
mod dialect;
mod dialect_adapter;
pub mod postgres;
pub mod sqlite;

pub use dialect::Dialect;
pub use dialect_adapter::DialectAdapter;
