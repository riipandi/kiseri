//! The SQLite dialect for `kiseri` and, behind the default `driver` feature, its driver on
//! `rusqlite`.
//!
//! [`SqliteDialect`] compiles SQLite SQL, and `SqliteDriver` (feature `driver`) runs it on one
//! connection owned by a dedicated thread, with no async runtime. `SqliteDialect::new(driver)`
//! joins them; `SqliteDialect::compile_only()` has no driver and only compiles:
//!
//! ```
//! use kiseri::Kiseri;
//! use kiseri_sqlite::SqliteDialect;
//!
//! # fn main() -> kiseri::Result<()> {
//! let db = Kiseri::new(SqliteDialect::compile_only());
//! let query = db.select_from("wizard").select_all().compile()?;
//! assert_eq!(query.sql, r#"select * from "wizard""#);
//! # Ok(())
//! # }
//! ```
//!
//! With `default-features = false` the crate is the dialect alone and does not build `rusqlite`;
//! a driver crate for another SQLite-family database builds on the same compiler.
//!
//! Features `json`, `uuid`, and `jiff` forward to the features of `kiseri` that add the matching
//! [`Value`](kiseri::Value) variants, and bind them as SQLite text or blobs (JSON as text, UUID as
//! a 16-byte blob, dates as ISO 8601 text, timestamps as RFC 3339 text in UTC).

// Compiles and runs the Rust blocks of the front page, so its example cannot drift from the API.
#[cfg(all(doctest, feature = "driver"))]
#[doc = include_str!("../../../README.md")]
struct FrontPageExample;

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
mod sync;
#[cfg(feature = "driver")]
mod worker;

pub use dialect::{SqliteAdapter, SqliteDialect, SqliteIntrospector, SqliteQueryCompiler};
#[cfg(feature = "driver")]
pub use driver::SqliteDriver;
