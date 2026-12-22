//! The MySQL and MariaDB dialects for `kiseri` and, behind the default `driver` feature, their
//! driver on `mysql_async` with a pool on `deadpool`, on tokio.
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
//! [`MariadbDialect`] is the same compiler core, adapter, and introspector for MariaDB, with its
//! differences: `returning` on an insert and a delete (an update refuses it), `create index if not
//! exists`, and no lateral join and no JSON path (`->` and `->>`). The two share one driver, and
//! [`connect`] (feature `driver`) opens it, reads the server's flavor from the first connection, and
//! returns the matching dialect as an [`AnyMysqlDialect`]:
//!
//! ```no_run
//! use kiseri::Kiseri;
//!
//! # #[cfg(feature = "driver")]
//! # async fn run() -> kiseri::Result<()> {
//! let db = Kiseri::new(kiseri_mysql::connect("mysql://user:password@host/database").await?);
//! # Ok(())
//! # }
//! ```
//!
//! To pick the flavor yourself, pass a [`MysqlDriver`] to [`MysqlDialect::new`] or
//! [`MariadbDialect::new`]; a pick that does not match the server only logs a `tracing` warning.
//!
//! MySQL has no DDL inside a transaction: each statement of a migration commits on its own, so a
//! migration that fails halfway leaves what it had already run. The migrator takes its lock with
//! `get_lock`, which belongs to the session.
//!
//! `MysqlDriver` (feature `driver`) opens the connections, binds the parameters, runs the SQL, and
//! decodes the rows; `MysqlDialect::new(driver)` joins it to the dialect. Build the driver inside a
//! tokio runtime with `MysqlDriver::connect("mysql://user:password@host/database")`; a `mariadb://`
//! URL is read as `mysql://`. The features `json`, `uuid`, and `jiff` add the matching `Value`
//! conversions, and `tls` adds TLS 1.2 and 1.3 (`require_ssl=true` in the connection string). A
//! connection that asks for TLS makes `ring` the process's default `rustls` provider when the
//! application has not installed one, so a program that links `kiseri-mssql` too, which brings
//! `aws-lc-rs`, does not panic; call `rustls::crypto::CryptoProvider::install_default` first to
//! pick another. With `default-features = false` the crate is the dialects alone and builds no
//! client.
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
pub use dialect::{AnyMysqlDialect, MariadbDialect, MysqlAdapter, MysqlDialect, MysqlIntrospector, MysqlQueryCompiler};
#[cfg(feature = "driver")]
pub use driver::MysqlDriver;
#[cfg(feature = "driver")]
pub use error::MysqlError;

/// Opens a [`MysqlDriver`] for `url` and returns the dialect that matches the server: it connects
/// once, reads the flavor from the server's version, and answers [`AnyMysqlDialect::Mysql`] or
/// [`AnyMysqlDialect::Mariadb`] with the driver inside. The pool keeps the connection it opened.
/// Pass the result to `Kiseri::new`.
///
/// Unlike [`MysqlDriver::connect`], which connects on first use, this waits for the server, so a
/// wrong host or password fails here. Call it inside a tokio runtime.
///
/// # Errors
///
/// [`Error::Driver`](kiseri::Error::Driver) when the URL does not parse, no tokio runtime is
/// running, or the server cannot be reached; a server error (a wrong password, an unknown
/// database) is [`Error::Database`](kiseri::Error::Database).
///
/// Since v0.4.0.
#[cfg(feature = "driver")]
#[cfg_attr(docsrs, doc(cfg(feature = "driver")))]
pub async fn connect(url: &str) -> kiseri::Result<AnyMysqlDialect> {
    connect_with(MysqlDriver::builder(url)).await
}

/// [`connect`] for a driver the caller configured: it builds `builder`, connects once, reads the
/// server's flavor, and returns the matching dialect. Use it to set the pool, the statement
/// cache, or the root certificates of a server whose certificate a private authority signed
/// ([`MysqlDriverBuilder::root_certificate`]).
///
/// # Errors
///
/// What [`MysqlDriverBuilder::build`] and [`connect`] return.
///
/// Since v0.5.0.
#[cfg(feature = "driver")]
#[cfg_attr(docsrs, doc(cfg(feature = "driver")))]
pub async fn connect_with(builder: MysqlDriverBuilder) -> kiseri::Result<AnyMysqlDialect> {
    let driver = builder.build()?;
    Ok(match driver.detect_flavor().await? {
        dialect::Flavor::Mysql => AnyMysqlDialect::Mysql(MysqlDialect::new(driver)),
        dialect::Flavor::Mariadb => AnyMysqlDialect::Mariadb(MariadbDialect::new(driver)),
    })
}
