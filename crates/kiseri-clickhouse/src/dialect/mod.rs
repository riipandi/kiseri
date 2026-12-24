//! The ClickHouse dialect: its query compiler, adapter, introspector, and the
//! [`ClickhouseDialect`] that ties them to a driver.
//!
//! Since v0.9.0.

mod clickhouse_adapter;
mod clickhouse_dialect;
mod clickhouse_introspector;
mod clickhouse_query_compiler;

pub use clickhouse_adapter::ClickhouseAdapter;
pub use clickhouse_dialect::ClickhouseDialect;
pub use clickhouse_introspector::ClickhouseIntrospector;
pub use clickhouse_query_compiler::ClickhouseQueryCompiler;
#[cfg(feature = "driver")]
pub(crate) use clickhouse_query_compiler::parameter_type;
