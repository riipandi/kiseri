//! The PostgreSQL dialect for `kiseri` and, behind the default `driver` feature, its driver on
//! `tokio-postgres` with a pool on `deadpool`, on the async runtime of your choice.
//!
//! [`PostgresDialect`] compiles Postgres SQL, and `PostgresDriver` (feature `driver`) binds the
//! parameters, runs the SQL, and decodes the rows. `PostgresDialect::new(driver)` joins them;
//! `PostgresDialect::compile_only()` has no driver and only compiles:
//!
//! ```
//! use kiseri::Kiseri;
//! use kiseri_postgres::PostgresDialect;
//!
//! # fn main() -> kiseri::Result<()> {
//! let db = Kiseri::new(PostgresDialect::compile_only());
//! let query = db.select_from("wizard").select_all().and_where("house_id", "=", 1).compile()?;
//! assert_eq!(query.sql, r#"select * from "wizard" where "house_id" = $1"#);
//! # Ok(())
//! # }
//! ```
//!
//! With `default-features = false` the crate is the dialect alone and builds no database client.
//!
//! Values bind by the type the server reports for each parameter, so an `i64` reaches an `int2`,
//! `int4`, or `int8` column (with a range check) and an `f64` reaches `float4`, `float8`, or
//! `numeric`. Results decode in binary by column type; a column type with no `Value` (an array,
//! an interval, a network address) is an [`Error::Decode`](kiseri::Error::Decode) that names the
//! column: cast it to `text` in the query, or leave it out.
//!
//! The features `json`, `uuid`, and `jiff` bind and decode the matching `Value` variants as the
//! native Postgres types (`json` and `jsonb`, `uuid`, `date`, `time`, `timestamp`, and
//! `timestamptz`).
//!
//! The feature `neon` connects to [Neon](https://neon.com) with TLS built in, and knows its pooled
//! endpoint. Behind any other pooler in transaction mode, such as PgBouncer, call
//! `PostgresDriverBuilder::transaction_pooler`.
//!
//! Since v0.1.0.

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
#[cfg(feature = "neon")]
mod neon;
#[cfg(feature = "driver")]
mod pool;
#[cfg(feature = "driver")]
mod runtime;
#[cfg(feature = "driver")]
mod statement_cache;

#[cfg(feature = "driver")]
pub use builder::PostgresDriverBuilder;
pub mod helpers;

pub use dialect::{PostgresAdapter, PostgresDialect, PostgresIntrospector, PostgresQueryCompiler};
#[cfg(feature = "driver")]
pub use driver::PostgresDriver;
#[cfg(feature = "driver")]
pub use error::PostgresError;
#[cfg(feature = "runtime-smol")]
pub use runtime::SmolRuntime;
#[cfg(feature = "runtime-tokio")]
pub use runtime::TokioRuntime;
#[cfg(feature = "driver")]
pub use runtime::{Runtime, Socket, TcpOptions};
