//! The [`Dialect`] and [`DialectAdapter`] traits, and the Postgres dialect. Each other database has
//! its dialect in its driver crate (`kiseri-sqlite`).
//!
//! Since v0.1.0.

// Kept as `dialect.rs` to mirror Kysely's file layout.
#[allow(clippy::module_inception)]
mod dialect;
mod dialect_adapter;
pub mod postgres;

pub use dialect::Dialect;
pub use dialect_adapter::DialectAdapter;
