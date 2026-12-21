//! The DuckDB dialect for `kiseri` and, behind the default `driver` feature, its driver on
//! `duckdb-rs`.
//!
//! [`DuckdbDialect`] compiles DuckDB SQL, and `DuckdbDriver` (feature `driver`) runs it on one
//! connection owned by a dedicated thread, with no async runtime. `DuckdbDialect::new(driver)`
//! joins them; `DuckdbDialect::compile_only()` has no driver and only compiles:
//!
//! ```
//! use kiseri::Kiseri;
//! use kiseri_duckdb::DuckdbDialect;
//!
//! # fn main() -> kiseri::Result<()> {
//! let db = Kiseri::new(DuckdbDialect::compile_only());
//! let query = db
//!     .select_from("wizard")
//!     .select_all()
//!     .and_where("last_name", "=", "Granger")
//!     .compile()?;
//! assert_eq!(query.sql, r#"select * from "wizard" where "last_name" = $1"#);
//! # Ok(())
//! # }
//! ```
//!
//! DuckDB's SQL is close to Postgres's, so the compiler writes the default text and refuses what
//! DuckDB cannot run. It has no `auto_increment`: key a table from a sequence with
//! `default_to(sql::raw("nextval('wizard_id')"))`.
//!
//! With `default-features = false` the crate is the dialect alone and does not build DuckDB.
//! Features `json`, `uuid`, and `jiff` forward to the features of `kiseri` that add the matching
//! [`Value`](kiseri::Value) variants. JSON and UUID values bind as text, and DuckDB reads them back
//! as text; dates, times, and timestamps need `jiff`, in both directions.

// docs.rs builds with `--cfg docsrs` on nightly, which labels each item with the feature it needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "driver")]
mod channel;
mod dialect;
#[cfg(feature = "driver")]
mod driver;
#[cfg(feature = "driver")]
mod error;
#[cfg(feature = "driver")]
mod oneshot;
#[cfg(feature = "driver")]
mod scan;
#[cfg(feature = "driver")]
mod sync;
#[cfg(feature = "driver")]
mod value;
#[cfg(feature = "driver")]
mod worker;

pub use dialect::{DuckdbAdapter, DuckdbDialect, DuckdbIntrospector, DuckdbQueryCompiler};
#[cfg(feature = "driver")]
pub use driver::{DuckdbDriver, DuckdbDriverBuilder};
