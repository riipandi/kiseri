//! The MySQL dialect for `kiseri` and, behind the default `driver` feature, its driver on
//! `mysql_async` with a pool on `deadpool`, on tokio.
//!
//! [`MysqlDialect`] compiles MySQL SQL: backtick identifiers, `?` placeholders, and `\` and `'`
//! doubled in a text value that is written into the SQL (a column default). It refuses the
//! clauses MySQL cannot run (`returning`, `on conflict`, `full join`, `filter (where ..)`, a
//! `materialized` common table expression, and the rest of the list in
//! [`Clause`](kiseri::query_compiler::Clause)) when the query compiles, and not when the server
//! rejects it. `MysqlDialect::compile_only()` has no driver and only compiles:
//!
//! ```
//! use kiseri::Kiseri;
//! use kiseri_mysql::MysqlDialect;
//!
//! # fn main() -> kiseri::Result<()> {
//! let db = Kiseri::new(MysqlDialect::compile_only());
//! let query = db.select_from("wizard").select_all().and_where("house_id", "=", 1).compile()?;
//! assert_eq!(query.sql, "select * from `wizard` where `house_id` = ?");
//! # Ok(())
//! # }
//! ```
//!
//! MySQL has no DDL inside a transaction: each statement of a migration commits on its own, so a
//! migration that fails halfway leaves what it had already run. The migrator takes its lock with
//! `get_lock`, which belongs to the session.
//!
//! `MysqlDriver` (feature `driver`) opens the connections, binds the parameters, runs the SQL, and
//! decodes the rows; `MysqlDialect::new(driver)` joins it to the dialect. Build the driver inside a
//! tokio runtime with `MysqlDriver::connect("mysql://user:password@host/database")`. It connects to
//! MySQL only: a MariaDB server is refused until v0.4.0. The features `json`, `uuid`, and `jiff` add
//! the matching `Value` conversions, and `tls` adds TLS 1.2 and 1.3 (`require_ssl=true` in the
//! connection string). With `default-features = false` the crate is the dialect alone and builds no client.
//!
//! Since v0.3.0.

// docs.rs builds with `--cfg docsrs` on nightly, which labels each item with the feature it needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "driver")]
mod bind;
#[cfg(feature = "driver")]
mod builder;
#[cfg(feature = "driver")]
mod decode;
mod dialect;
#[cfg(feature = "driver")]
mod driver;
#[cfg(feature = "driver")]
mod error;
#[cfg(feature = "driver")]
mod pool;
#[cfg(test)]
mod test_driver;

#[cfg(feature = "driver")]
pub use builder::MysqlDriverBuilder;
pub use dialect::{MysqlAdapter, MysqlDialect, MysqlIntrospector, MysqlQueryCompiler};
#[cfg(feature = "driver")]
pub use driver::MysqlDriver;
#[cfg(feature = "driver")]
pub use error::MysqlError;
