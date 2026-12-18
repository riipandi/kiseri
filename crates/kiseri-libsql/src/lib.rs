//! The libSQL driver for `kiseri`, on the `libsql` crate, for a remote libSQL database: a
//! `libsql-server` (`sqld`) or a database hosted on Turso Cloud. Queries compile with the SQLite
//! compiler of `kiseri-sqlite`, built without its driver.
//!
//! [`LibsqlDriver`] keeps a bounded pool of connections, each one a stream of HTTP requests, and runs
//! on tokio, because `libsql` needs a tokio runtime. [`LibsqlDialect`] joins it to `kiseri`:
//!
//! ```no_run
//! use kiseri::Kiseri;
//! use kiseri_libsql::{LibsqlDialect, LibsqlDriver};
//!
//! # async fn run() -> kiseri::Result<()> {
//! let driver = LibsqlDriver::connect("http://127.0.0.1:8080", "").await?;
//! let db = Kiseri::new(LibsqlDialect::new(driver));
//! let wizards = db.select_from("wizard").select_all().execute().await?;
//! # Ok(())
//! # }
//! ```
//!
//! `connect` and the builder open `http://` URLs. For `https://` (Turso Cloud), build the
//! `libsql::Database` with a TLS connector of your choice and pass it to
//! [`LibsqlDriver::with_database`]: the crate brings no TLS stack, because the one `libsql` 0.10.0
//! ships is old.
//!
//! A [`kiseri::migration::Migrator`] on this dialect serializes runs with the row of a
//! `kiseri_migration_lock` table, because a stream holds no session lock. The lock is a lease of 60
//! seconds that the migrator renews at the start of every migration; a run that dies leaves its
//! lock, and the next run takes it over after the lease lapses. A run whose lock was taken over stops
//! with [`kiseri::migration::MigrationError::LockLost`].
//!
//! The crate uses `libsql` for remote access only: its embedded and replica modes build a C copy of
//! SQLite that cannot link with `rusqlite`, which `kiseri-sqlite` uses.
//!
//! Features `json`, `uuid`, and `jiff` forward to the features of `kiseri` that add the matching
//! [`Value`](kiseri::Value) variants, and bind them as text or blobs the way `kiseri-sqlite` does
//! (JSON as text, UUID as a 16-byte blob, dates as ISO 8601 text, timestamps as RFC 3339 text in
//! UTC).
//!
//! Since v0.2.0.

// docs.rs builds with `--cfg docsrs` on nightly, which labels each item with the feature it needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

mod dialect;
mod driver;
mod error;
mod scan;
mod value;

pub use dialect::LibsqlDialect;
pub use driver::{LibsqlDriver, LibsqlDriverBuilder};
