//! The MySQL and MariaDB dialects: their query compiler, adapter, introspector, and the
//! [`MysqlDialect`] and [`MariadbDialect`] that tie them to a driver.
//!
//! Since v0.3.0.

mod any_mysql_dialect;
mod flavor;
mod mariadb_dialect;
mod mysql_adapter;
mod mysql_dialect;
mod mysql_introspector;
mod mysql_query_compiler;
mod parts;

pub use any_mysql_dialect::AnyMysqlDialect;
pub(crate) use flavor::Flavor;
pub use mariadb_dialect::MariadbDialect;
pub use mysql_adapter::MysqlAdapter;
pub use mysql_dialect::MysqlDialect;
pub use mysql_introspector::MysqlIntrospector;
pub use mysql_query_compiler::MysqlQueryCompiler;
