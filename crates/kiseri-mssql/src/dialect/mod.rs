//! The SQL Server dialect: its query compiler, adapter, introspector, and the [`MssqlDialect`] that
//! ties them to a driver.
//!
//! Since v0.7.0.

mod mssql_adapter;
mod mssql_dialect;
mod mssql_introspector;
mod mssql_query_compiler;

pub use mssql_adapter::MssqlAdapter;
pub use mssql_dialect::MssqlDialect;
pub use mssql_introspector::MssqlIntrospector;
pub use mssql_query_compiler::MssqlQueryCompiler;
