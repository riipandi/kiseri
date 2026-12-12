//! The contracts between kiseri and a database, as in Kysely's `driver/` folder.
//!
//! A [`Driver`] hands out [`DatabaseConnection`]s; a connection runs one [`CompiledQuery`] and
//! returns a [`QueryResult`]. Both traits are object-safe, so a program can pick a driver at run
//! time and hold an `Arc<dyn Driver>` (a boxed future per call, no generic methods).
//!
//! Since v0.1.0.

mod no_driver;

use std::future::Future;
use std::pin::Pin;

use futures_core::Stream;

pub(crate) use no_driver::NoDriver;

use crate::{CompiledQuery, Result, Row};

/// A boxed future, the return type of every async method of the driver traits.
///
/// Since v0.1.0.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A boxed stream, the return type of [`DatabaseConnection::stream_query`].
///
/// Since v0.1.0.
pub type BoxStream<'a, T> = Pin<Box<dyn Stream<Item = T> + Send + 'a>>;

/// What running a query returns (Kysely's `QueryResult`, without `numChangedRows`, which only
/// MySQL reports).
///
/// Since v0.1.0.
#[derive(Clone, Debug, Default)]
pub struct QueryResult {
    /// The rows the query returned: a `select`, or a write with `returning`.
    pub rows: Vec<Row>,
    /// The rows an `insert`, `update`, or `delete` changed; `None` when the driver cannot say.
    pub num_affected_rows: Option<u64>,
    /// The row id of the last inserted row, for databases that report one (SQLite's `rowid`).
    pub insert_id: Option<i64>,
}

/// Hands out connections to one database (Kysely's `Driver`).
///
/// `acquire_connection` waits for a free connection, and a driver that owns a single connection
/// (SQLite) fails the wait with [`Error::ConnectionBusy`](crate::Error::ConnectionBusy) after its
/// own timeout: `kiseri` has no timer, so no timeout can live in core. A driver that pools
/// connections waits the same way for the pool.
///
/// A connection that is dropped without `release_connection` (a cancelled query drops its
/// future) must still become available again, so a driver ties availability to the connection
/// value, not only to the release call.
///
/// Since v0.1.0.
pub trait Driver: Send + Sync {
    /// Waits for a connection and returns it.
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>>;

    /// Gives the connection back after the executor is done with it.
    fn release_connection(&self, connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>>;
}

/// One database connection (Kysely's `DatabaseConnection`).
///
/// Since v0.1.0.
pub trait DatabaseConnection: Send {
    /// Runs `query` and returns all its rows and its counts.
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>>;

    /// Runs `query` and yields its rows in chunks of at most `chunk_size`, each chunk a
    /// [`QueryResult`], as Kysely's `streamQuery` does. The connection stays busy until the
    /// stream ends or is dropped.
    fn stream_query<'a>(
        &'a mut self,
        query: &'a CompiledQuery,
        chunk_size: usize,
    ) -> BoxStream<'a, Result<QueryResult>>;
}
