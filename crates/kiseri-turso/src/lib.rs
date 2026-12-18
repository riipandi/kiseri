//! The Turso driver for `kiseri`, on the `turso` crate (Turso's Rust rewrite of SQLite), with no
//! async runtime and no C library.
//!
//! [`TursoDriver`] runs queries on one connection to an embedded database, a file or memory, owned
//! by a dedicated thread. The queries compile with `kiseri-sqlite`'s SQLite compiler, which this
//! crate builds with `default-features = false` (no `rusqlite`, no C library) and re-exports as
//! [`SqliteDialect`]:
//!
//! ```no_run
//! use kiseri::Kiseri;
//! use kiseri_turso::{SqliteDialect, TursoDriver};
//!
//! # async fn run() -> kiseri::Result<()> {
//! let driver = TursoDriver::in_memory().await?;
//! let db = Kiseri::new(SqliteDialect::new(driver));
//! let wizards = db.select_from("wizard").select_all().execute().await?;
//! # Ok(())
//! # }
//! ```
//!
//! `TursoDriver::builder(path)` also opens an encrypted file ([`encryption`](TursoDriverBuilder::encryption))
//! and a file in Turso's MVCC mode ([`mvcc`](TursoDriverBuilder::mvcc)).
//!
//! Feature `sync` adds [`TursoDriverBuilder::sync`], which makes the file a replica of a database on
//! Turso Cloud, and `TursoDriver::sync`, whose handle pushes and pulls changes (a pull gives up after
//! [`TursoDriverBuilder::pull_timeout`]). It pulls in `tokio`
//! (its `rt` and `time` features) for the engine's own timers, and `rustls` for TLS.
//!
//! The `turso` crate is a beta database engine, and this crate pins it to an exact pre-release.
//!
//! Features `json`, `uuid`, and `jiff` forward to the features of `kiseri` that add the matching
//! [`Value`](kiseri::Value) variants, and bind them as text or blobs the way `kiseri-sqlite` does
//! (JSON as text, UUID as a 16-byte blob, dates as ISO 8601 text, timestamps as RFC 3339 text in
//! UTC).
//!
//! Since v0.2.0.

// docs.rs builds with `--cfg docsrs` on nightly, which labels each item with the feature it needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

mod channel;
mod driver;
mod error;
mod oneshot;
mod scan;
mod sync;
#[cfg(feature = "sync")]
mod turso_sync;
mod worker;

pub use driver::{TursoDriver, TursoDriverBuilder};
#[cfg(feature = "sync")]
pub use turso_sync::{DatabaseSyncStats, TursoSync};

/// The dialect that compiles Turso's SQL, from `kiseri-sqlite`: `SqliteDialect::new(driver)` joins it
/// to a [`TursoDriver`], and `SqliteDialect::compile_only()` compiles without one.
///
/// Since v0.2.0.
#[doc(inline)]
pub use kiseri_sqlite::SqliteDialect;
