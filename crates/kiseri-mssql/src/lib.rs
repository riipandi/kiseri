//! The SQL Server dialect for `kiseri` and, behind the default `driver` feature, its driver on
//! `tiberius` with a pool on `deadpool`, on tokio.
//!
//! [`MssqlDialect`] compiles T-SQL for SQL Server 2022 and 2025. `MssqlDialect::compile_only()`
//! has no driver and only compiles:
//!
//! ```
//! use kiseri::Kiseri;
//! use kiseri_mssql::MssqlDialect;
//!
//! # fn main() -> kiseri::Result<()> {
//! let db = Kiseri::new(MssqlDialect::compile_only());
//! let query = db
//!     .select_from("wizard")
//!     .select_all()
//!     .and_where("last_name", "=", "Granger")
//!     .order_by("first_name")
//!     .limit(5)
//!     .compile()?;
//! assert_eq!(
//!     query.sql,
//!     "select * from [wizard] where [last_name] = @P1 order by [first_name] offset 0 rows fetch next @P2 rows only"
//! );
//! # Ok(())
//! # }
//! ```
//!
//! The compiler keeps one API across databases where T-SQL spells a form differently: `limit` and
//! `offset` become `offset .. rows fetch next .. rows only` (with `order by (select null)` when the
//! query has no `order by`, or `order by 1` in a set operation or a `select distinct`), and `returning` becomes `output inserted.<column>` (`deleted.` in a
//! delete). It refuses what SQL Server has no syntax for, such as `on conflict`, row locks, and
//! `create table if not exists`, when the query compiles.
//!
//! `MssqlDriver` (feature `driver`) opens the connections, binds the parameters, runs the SQL, and
//! decodes the rows; `MssqlDialect::new(driver)` joins it to the dialect. Build the driver inside
//! a tokio runtime with `MssqlDriver::connect("mssql://user:password@host/database")`; an ADO
//! string (`server=tcp:host,1433;user id=..;password=..`) works too:
//!
//! ```no_run
//! use kiseri::Kiseri;
//! # #[cfg(feature = "driver")]
//! use kiseri_mssql::{MssqlDialect, MssqlDriver};
//!
//! # #[cfg(feature = "driver")]
//! # fn run() -> kiseri::Result<()> {
//! let driver = MssqlDriver::connect("mssql://harry:password@localhost:1433/hogwarts?trust_server_certificate=true")?;
//! let db = Kiseri::new(MssqlDialect::new(driver));
//! # let _ = db;
//! # Ok(())
//! # }
//! ```
//!
//! The features `json`, `uuid`, and `jiff` add the matching `Value` conversions. With
//! `default-features = false` the crate is the dialect alone and builds no client.
//!
//! Since v0.7.0.

// docs.rs builds with `--cfg docsrs` on nightly, which labels each item with the feature it needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "driver")]
mod bind;
#[cfg(feature = "driver")]
mod builder;
#[cfg(all(feature = "driver", feature = "jiff"))]
mod civil;
#[cfg(feature = "driver")]
mod config;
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
pub use builder::MssqlDriverBuilder;
pub use dialect::{MssqlAdapter, MssqlDialect, MssqlIntrospector, MssqlQueryCompiler};
#[cfg(feature = "driver")]
pub use driver::MssqlDriver;
#[cfg(feature = "driver")]
pub use error::MssqlError;
