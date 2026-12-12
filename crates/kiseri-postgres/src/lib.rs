//! The PostgreSQL driver for `kiseri`, on `tokio-postgres` with a `deadpool-postgres` pool.
//! Queries compile with `kiseri`'s Postgres compiler; this crate binds the parameters, runs the
//! SQL, and decodes the rows.
//!
//! ```no_run
//! # async fn run() -> kiseri::Result<()> {
//! use kiseri::Kiseri;
//! use kiseri::dialect::postgres::PostgresDialect;
//! use kiseri_postgres::PostgresDriver;
//!
//! let driver = PostgresDriver::connect("postgres://kiseri:kiseri@localhost:5432/kiseri_test")?;
//! let db = Kiseri::new(PostgresDialect::new(driver));
//! let wizards = db.select_from("wizard").select_all().where_("house_id", "=", 1).execute().await?;
//! # let _ = wizards;
//! # Ok(())
//! # }
//! ```
//!
//! Values bind by the type the server reports for each parameter, so an `i64` reaches an `int2`,
//! `int4`, or `int8` column (with a range check) and an `f64` reaches `float4`, `float8`, or
//! `numeric`. Results decode in binary by column type; a column type with no `Value` (an array,
//! an interval, a network address) is an [`Error::Decode`](kiseri::Error::Decode) that names the
//! column. The builders cannot select an expression yet, so leave such a column out of `select`
//! or expose it as text through a view.
//!
//! The features `json`, `uuid`, and `jiff` bind and decode the matching `Value` variants as the
//! native Postgres types (`json` and `jsonb`, `uuid`, `date`, `time`, `timestamp`, and
//! `timestamptz`).
//!
//! Since v0.1.0.

mod bind;
mod decode;
mod driver;
mod error;

pub use driver::PostgresDriver;
pub use error::PostgresError;
