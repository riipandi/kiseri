//! The DuckDB dialect: its query compiler, adapter, introspector, and the [`DuckdbDialect`] that
//! ties them to a driver.
//!
//! Since v0.6.0.

mod duckdb_adapter;
mod duckdb_dialect;
mod duckdb_introspector;
mod duckdb_query_compiler;

pub use duckdb_adapter::DuckdbAdapter;
pub use duckdb_dialect::DuckdbDialect;
pub use duckdb_introspector::DuckdbIntrospector;
pub use duckdb_query_compiler::DuckdbQueryCompiler;
