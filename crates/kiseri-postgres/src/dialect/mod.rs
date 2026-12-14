//! The Postgres dialect: its query compiler, adapter, introspector, and the [`PostgresDialect`]
//! that ties them to a driver.
//!
//! Since v0.1.0.

mod postgres_adapter;
mod postgres_dialect;
mod postgres_introspector;
mod postgres_query_compiler;

pub use postgres_adapter::PostgresAdapter;
pub use postgres_dialect::PostgresDialect;
pub use postgres_introspector::PostgresIntrospector;
pub use postgres_query_compiler::PostgresQueryCompiler;
