//! The SQLite driver for `kiseri`, on `rusqlite`. Queries compile with `kiseri`'s SQLite compiler.
//!
//! [`SqliteDriver`] owns one connection on a dedicated thread and needs no async runtime. Plug it
//! into the dialect from `kiseri`:
//!
//! ```no_run
//! use kiseri::Kiseri;
//! use kiseri::dialect::sqlite::SqliteDialect;
//! use kiseri_sqlite::SqliteDriver;
//!
//! # async fn run() -> kiseri::Result<()> {
//! let db = Kiseri::new(SqliteDialect::new(SqliteDriver::in_memory()?));
//! let wizards = db.select_from("wizard").select_all().execute().await?;
//! # Ok(())
//! # }
//! ```
//!
//! Features `json`, `uuid`, and `jiff` forward to the features of `kiseri` that add the matching
//! [`Value`](kiseri::Value) variants, and bind them as SQLite text or blobs (JSON as text, UUID as
//! a 16-byte blob, dates as ISO 8601 text, timestamps as RFC 3339 text in UTC).

// Compiles and runs the Rust blocks of the front page, so its example cannot drift from the API.
#[cfg(doctest)]
#[doc = include_str!("../../../README.md")]
struct FrontPageExample;

mod channel;
mod driver;
mod error;
mod oneshot;
mod sync;
mod worker;

pub use driver::SqliteDriver;
