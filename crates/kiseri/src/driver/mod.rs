//! The contracts between Kiseri and a database, as in Kysely's `driver/` folder.
//!
//! A [`Driver`] hands out [`DatabaseConnection`]s; a connection runs one [`CompiledQuery`] and
//! returns a [`QueryResult`]. Both traits are object-safe, so a program can pick a driver at run
//! time and hold an `Arc<dyn Driver>` (a boxed future per call, no generic methods).
//!
//! Since v0.1.0.

mod no_driver;

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use futures_core::Stream;

pub use no_driver::NoDriver;

use crate::{CompiledQuery, Result, Row};

/// A boxed future, the return type of every async method of the driver traits.
///
/// Since v0.1.0.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A boxed stream, the return type of [`DatabaseConnection::stream_query`].
///
/// Since v0.1.0.
pub type BoxStream<'a, T> = Pin<Box<dyn Stream<Item = T> + Send + 'a>>;

/// What happens to a running query when the future or stream that runs it is dropped (Kysely's
/// `inflightQueryAbortStrategy`).
///
/// A dialect sets the default (`CancelQuery`), and a builder's `cancel_strategy` overrides it for
/// one query. SQLite has no session to kill, so `KillSession` behaves like `CancelQuery` there.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CancelStrategy {
    /// Stop waiting and let the query finish on the server. The connection is not reused until it
    /// has.
    IgnoreQuery,
    /// Ask the database to stop the query (`pg_cancel_backend` on Postgres, `sqlite3_interrupt`
    /// on SQLite). Writes may still commit: cancellation is best effort.
    #[default]
    CancelQuery,
    /// End the database session the query runs in (`pg_terminate_backend` on Postgres), with its
    /// transaction and locks. The connection does not return to the pool.
    KillSession,
}

/// The isolation level a transaction starts with. Postgres rejects `Snapshot`, SQLite ignores the
/// setting, as in Kysely.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IsolationLevel {
    /// `read uncommitted`
    ReadUncommitted,
    /// `read committed`
    ReadCommitted,
    /// `repeatable read`
    RepeatableRead,
    /// `serializable`
    Serializable,
    /// `snapshot`
    Snapshot,
}

impl fmt::Display for IsolationLevel {
    /// The SQL spelling, in lower case.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ReadUncommitted => "read uncommitted",
            Self::ReadCommitted => "read committed",
            Self::RepeatableRead => "repeatable read",
            Self::Serializable => "serializable",
            Self::Snapshot => "snapshot",
        })
    }
}

/// Whether a transaction may write. SQLite ignores the setting, as in Kysely.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccessMode {
    /// `read only`
    ReadOnly,
    /// `read write`
    ReadWrite,
}

impl fmt::Display for AccessMode {
    /// The SQL spelling, in lower case.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ReadOnly => "read only",
            Self::ReadWrite => "read write",
        })
    }
}

/// What `begin_transaction` is asked to start (Kysely's `TransactionSettings`).
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TransactionSettings {
    /// The isolation level, or the database's default.
    pub isolation_level: Option<IsolationLevel>,
    /// The access mode, or the database's default.
    pub access_mode: Option<AccessMode>,
}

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
    /// The row id of an inserted row, for databases that report one: SQLite's `rowid` of the last row,
    /// MySQL's auto-increment value of the first row of the statement.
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

    /// Whether a connection is one database session for as long as it is held, so a session lock or
    /// a temporary table made by one statement is there for the next. False for a driver behind a
    /// pooler that moves a connection to another session between transactions; a
    /// [`Migrator`](crate::Migrator) then refuses to run, because it cannot hold its lock, unless
    /// the dialect's lock
    /// [needs no session](crate::dialect::DialectAdapter::migration_lock_needs_session). A driver
    /// that wraps another one returns what that one does.
    ///
    /// Since v0.8.0.
    fn keeps_session(&self) -> bool {
        true
    }
}

/// One database connection (Kysely's `DatabaseConnection`, with the transaction commands of its
/// `Driver` moved onto the connection that runs them).
///
/// Transactions: the executor calls `begin_transaction`, runs the queries, and ends with
/// `commit_transaction` or `rollback_transaction`. A connection that is dropped while a
/// transaction is open must roll it back before anyone else uses the connection, as `Drop` cannot
/// await: SQLite queues the rollback on its worker, Postgres hands the pooled connection to a
/// task that rolls back first. Set the "in a transaction" mark before the `BEGIN` is sent, so a
/// `begin_transaction` future that is dropped half-way still gets cleaned up.
///
/// Since v0.1.0.
pub trait DatabaseConnection: Send {
    /// Runs `query` and returns all its rows and its counts.
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>>;

    /// Runs `query` and yields its rows in chunks of at most `chunk_size`, each chunk a
    /// [`QueryResult`], as Kysely's `streamQuery` does. A statement that returns no rows
    /// yields one chunk with no rows and its `num_affected_rows`, which Kysely does not. The
    /// connection stays busy until the stream ends or is dropped.
    fn stream_query<'a>(
        &'a mut self,
        query: &'a CompiledQuery,
        chunk_size: usize,
    ) -> BoxStream<'a, Result<QueryResult>>;

    /// Starts a transaction with `settings`. A database without the settings ignores them.
    fn begin_transaction(&mut self, settings: TransactionSettings) -> BoxFuture<'_, Result<()>>;

    /// Commits the open transaction. When the database ended it on its own (an earlier error
    /// rolled it back), returns [`Error::TransactionAborted`](crate::Error::TransactionAborted)
    /// instead of committing, as Kysely does.
    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>>;

    /// Rolls the open transaction back.
    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>>;

    /// Called before each query with the strategy that applies if the query is dropped, so a
    /// driver can prepare what that strategy needs (Postgres reads the backend process id
    /// once per connection, for the strategies that cancel).
    fn before_query(&mut self, strategy: CancelStrategy) -> BoxFuture<'_, Result<()>> {
        let _ = strategy;
        Box::pin(std::future::ready(Ok(())))
    }

    /// Called instead of `release_connection` when the future or stream that was running a query
    /// is dropped before it finished, and takes the connection with it. It cannot wait: start the
    /// cancellation the `strategy` asks for, and keep the connection out of use until that is
    /// done (a late cancel must not hit the next caller's query). The default drops the
    /// connection, which is `IgnoreQuery` for a driver that frees a dropped connection.
    fn abort_query(self: Box<Self>, strategy: CancelStrategy) {
        let _ = strategy;
    }

    /// Whether the database ended the open transaction on its own after a failed statement
    /// (SQLite rolls back after some errors). The executor then marks the transaction aborted.
    fn transaction_ended(&self) -> bool {
        false
    }
}
