//! The MySQL dialect: its query compiler, adapter, introspector, and the [`MysqlDialect`] that
//! ties them to a driver.
//!
//! Since v0.3.0.

mod flavor;
mod mysql_adapter;
mod mysql_dialect;
mod mysql_introspector;
mod mysql_query_compiler;

pub(crate) use flavor::Flavor;
pub use mysql_adapter::MysqlAdapter;
pub use mysql_dialect::MysqlDialect;
pub use mysql_introspector::MysqlIntrospector;
pub use mysql_query_compiler::MysqlQueryCompiler;
