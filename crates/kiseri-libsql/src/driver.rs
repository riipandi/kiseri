//! The libSQL driver: a bounded pool of connections to a remote database, on tokio.
//!
//! A remote `libsql::Connection` is one Hrana stream over HTTP, shared by its clones and kept
//! alive by the server for 10 seconds at a time. The crate has no pool, no timeout, and no cancel,
//! so the driver adds them: a semaphore bounds the connections, a pooled connection that sat idle
//! is reset before use, every request has a deadline, and a connection that may be in an unknown
//! state (a future dropped mid-call, a stream the server ended) is discarded instead of returned.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use futures_core::Stream;
use kiseri::driver::{
    BoxFuture, BoxStream, CancelStrategy, DatabaseConnection, Driver, QueryResult, TransactionSettings,
};
use kiseri::{CompiledQuery, Error, Result, Row};
use libsql::params::Params;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::timeout;

use crate::error::{Mapped, map_error, multiple_statements};
use crate::scan::has_second_statement;
use crate::value::{from_sql, to_sql_all};

const DEFAULT_MAX_SIZE: usize = 4;
const DEFAULT_WAIT_TIMEOUT: Duration = Duration::from_secs(5);
const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// The server forgets a stream that sent no request for 10 seconds, and every later call on it
/// fails until `reset`. A pooled connection idle for longer than this is reset before use, with a
/// second of margin.
const IDLE_RESET_AFTER: Duration = Duration::from_secs(9);
/// How long opening a TCP connection may take for the default plain-HTTP connector.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn driver_error(kind: std::io::ErrorKind, message: impl Into<String>) -> Error {
    Error::Driver(Arc::new(std::io::Error::new(kind, message.into())))
}

fn timed_out(limit: Duration) -> Error {
    driver_error(
        std::io::ErrorKind::TimedOut,
        format!("the request did not finish within {limit:?}; the connection was discarded"),
    )
}

/// A connection that sat idle in the pool.
struct Idle {
    connection: libsql::Connection,
    since: Instant,
}

struct Shared {
    database: libsql::Database,
    permits: Arc<Semaphore>,
    idle: Mutex<Vec<Idle>>,
    wait_timeout: Duration,
    request_timeout: Duration,
}

/// The libSQL driver: a bounded pool of connections to a remote database over HTTP.
///
/// Cloning shares the pool. At most [`max_size`](LibsqlDriverBuilder::max_size) connections run at
/// once (4 by default); a caller that finds them all busy waits for one and gets
/// [`Error::ConnectionBusy`] when the [wait timeout](LibsqlDriverBuilder::wait_timeout) (5 seconds by
/// default) passes first. Each request is bounded by the
/// [request timeout](LibsqlDriverBuilder::request_timeout) (30 seconds by default), because
/// `libsql` sets none.
///
/// `libsql` needs a tokio runtime: every call must run under one.
///
/// libSQL differs from SQLite in ways that reach a caller:
///
/// - Every statement is an HTTP request, and a read takes two (a `describe`, then the cursor), so a
///   remote database costs a round trip per call. Transactions wait on the network, and the server
///   ends a transaction that sits idle: a stream that sent no request for 10 seconds expires, and
///   another connection that wants the write lock can end a transaction older than 5 seconds. Both
///   come back as [`Error::TransactionAborted`] at the next call.
/// - A statement is parsed by the client first, so `create temp table`, `vacuum`, and unknown
///   `pragma`s fail, and a connection holds no state of its own: a `temp` table does not survive.
/// - The server sends the primary result code only, so `DatabaseError::code` is `None` and `kind`
///   is read from the message.
/// - A query whose future or stream is dropped mid-flight discards its connection, and the server
///   stops the statement when the connection goes away. `CancelStrategy::IgnoreQuery` cannot let it
///   finish, and `KillSession` is the same as `CancelQuery`.
/// - The isolation level and access mode of a transaction are ignored, as in `kiseri-sqlite`.
///
/// Since v0.2.0.
#[derive(Clone)]
pub struct LibsqlDriver {
    shared: Arc<Shared>,
}

impl LibsqlDriver {
    /// Opens a driver for the database at `url` with the defaults; `auth_token` may be empty for a
    /// server that checks none. `url` must be `http://`: for `https://` or `libsql://`, build the
    /// `libsql::Database` with a TLS connector and pass it to [`with_database`](Self::with_database).
    ///
    /// Since v0.2.0.
    pub async fn connect(url: impl Into<String>, auth_token: impl Into<String>) -> Result<Self> {
        Self::builder(url).auth_token(auth_token).build().await
    }

    /// Starts a builder for the database at `url`.
    ///
    /// Since v0.2.0.
    pub fn builder(url: impl Into<String>) -> LibsqlDriverBuilder {
        LibsqlDriverBuilder::new(Source::Remote {
            url: url.into(),
            auth_token: String::new(),
        })
    }

    /// Starts a builder over a `libsql::Database` you built, which is how a TLS connector (or a
    /// namespace) reaches the driver. Build it with `libsql::Builder::new_remote(url, token)` from
    /// `libsql` `=0.10.0` with its default features off and `remote` on.
    ///
    /// ```no_run
    /// # async fn run() -> kiseri::Result<()> {
    /// use kiseri_libsql::LibsqlDriver;
    ///
    /// // `https_connector` is a `tower::Service<http::Uri>`, for example `hyper_rustls`'s
    /// // `HttpsConnector` over `hyper` 0.14's `HttpConnector`.
    /// # let https_connector = hyper::client::HttpConnector::new();
    /// let token = std::env::var("TURSO_AUTH_TOKEN").expect("a Turso auth token");
    /// let database = libsql::Builder::new_remote("https://hogwarts-albus.turso.io".to_owned(), token)
    ///     .connector(https_connector)
    ///     .build()
    ///     .await
    ///     .map_err(|error| kiseri::Error::Driver(std::sync::Arc::new(error)))?;
    /// let driver = LibsqlDriver::with_database(database).build().await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// Since v0.2.0.
    pub fn with_database(database: libsql::Database) -> LibsqlDriverBuilder {
        LibsqlDriverBuilder::new(Source::Database(database))
    }
}

impl fmt::Debug for LibsqlDriver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibsqlDriver")
            .field("wait_timeout", &self.shared.wait_timeout)
            .field("request_timeout", &self.shared.request_timeout)
            .finish_non_exhaustive()
    }
}

enum Source {
    Remote { url: String, auth_token: String },
    Database(libsql::Database),
}

/// Builds a [`LibsqlDriver`]. Get one from [`LibsqlDriver::builder`] or
/// [`LibsqlDriver::with_database`].
///
/// Since v0.2.0.
pub struct LibsqlDriverBuilder {
    source: Source,
    max_size: usize,
    wait_timeout: Duration,
    request_timeout: Duration,
}

impl LibsqlDriverBuilder {
    fn new(source: Source) -> Self {
        Self {
            source,
            max_size: DEFAULT_MAX_SIZE,
            wait_timeout: DEFAULT_WAIT_TIMEOUT,
            request_timeout: DEFAULT_REQUEST_TIMEOUT,
        }
    }

    /// Sets the token sent as `Authorization: Bearer` with every request. It is a secret: the
    /// builder's `Debug` output leaves it and the URL out, and no error of this crate carries them.
    /// It has no effect on a builder from [`LibsqlDriver::with_database`], whose database holds its
    /// own.
    ///
    /// Since v0.2.0.
    pub fn auth_token(mut self, token: impl Into<String>) -> Self {
        if let Source::Remote { auth_token, .. } = &mut self.source {
            *auth_token = token.into();
        }
        self
    }

    /// Sets how many connections the pool opens at most. The default is 4. Zero is refused by
    /// [`build`](Self::build).
    ///
    /// Since v0.2.0.
    pub fn max_size(mut self, max_size: usize) -> Self {
        self.max_size = max_size;
        self
    }

    /// Sets how long a caller waits for a free connection before getting [`Error::ConnectionBusy`].
    /// The default is 5 seconds. A timeout too large to add to the current time, such as
    /// `Duration::MAX`, means no bound.
    ///
    /// Since v0.2.0.
    pub fn wait_timeout(mut self, timeout: Duration) -> Self {
        self.wait_timeout = timeout;
        self
    }

    /// Sets how long one request may take, a read's rows included, before the call fails with an
    /// [`Error::Driver`] and its connection is discarded. The default is 30 seconds. A timeout too
    /// large to add to the current time, such as `Duration::MAX`, means no bound.
    ///
    /// Since v0.2.0.
    pub fn request_timeout(mut self, timeout: Duration) -> Self {
        self.request_timeout = timeout;
        self
    }

    /// Builds the driver. This opens no connection: the first request does.
    ///
    /// Since v0.2.0.
    pub async fn build(self) -> Result<LibsqlDriver> {
        if self.max_size == 0 {
            return Err(driver_error(
                std::io::ErrorKind::InvalidInput,
                "the pool needs a max_size of at least 1",
            ));
        }
        let database = match self.source {
            Source::Database(database) => database,
            Source::Remote { url, auth_token } => plain_http_database(url, auth_token).await?,
        };
        Ok(LibsqlDriver {
            shared: Arc::new(Shared {
                database,
                permits: Arc::new(Semaphore::new(self.max_size)),
                idle: Mutex::new(Vec::new()),
                wait_timeout: self.wait_timeout,
                request_timeout: self.request_timeout,
            }),
        })
    }
}

impl fmt::Debug for LibsqlDriverBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibsqlDriverBuilder")
            .field("max_size", &self.max_size)
            .field("wait_timeout", &self.wait_timeout)
            .field("request_timeout", &self.request_timeout)
            .finish_non_exhaustive()
    }
}

/// A database over plain HTTP. Without a connector `libsql` panics when its `tls` feature is off, so
/// the driver gives it one; an `https://` or `libsql://` URL needs a TLS connector it cannot
/// guess, so it is refused here with the way out.
async fn plain_http_database(url: String, auth_token: String) -> Result<libsql::Database> {
    if !url.trim_start().to_ascii_lowercase().starts_with("http://") {
        return Err(driver_error(
            std::io::ErrorKind::InvalidInput,
            "only an http:// URL can be opened without a TLS connector; build a libsql::Database \
             with one and pass it to LibsqlDriver::with_database",
        ));
    }
    let mut connector = hyper::client::HttpConnector::new();
    connector.set_nodelay(true);
    connector.set_connect_timeout(Some(CONNECT_TIMEOUT));
    libsql::Builder::new_remote(url, auth_token)
        .connector(connector)
        .build()
        .await
        .map_err(|error| Error::Driver(Arc::new(error)))
}

impl Driver for LibsqlDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        Box::pin(async move {
            let connection = acquire(&self.shared).await?;
            Ok(Box::new(connection) as Box<dyn DatabaseConnection>)
        })
    }

    /// The connection goes back to the pool when its value drops, which is also what a cancelled
    /// query does.
    fn release_connection(&self, connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        drop(connection);
        Box::pin(std::future::ready(Ok(())))
    }
}

/// Waits for a permit, then takes the freshest idle connection, resetting it if the server has
/// probably forgotten its stream, or opens a new one.
async fn acquire(shared: &Arc<Shared>) -> Result<LibsqlConnection> {
    let permit = match timeout(shared.wait_timeout, Arc::clone(&shared.permits).acquire_owned()).await {
        Ok(Ok(permit)) => permit,
        Ok(Err(_closed)) => return Err(driver_error(std::io::ErrorKind::BrokenPipe, "the pool is closed")),
        Err(_) => return Err(Error::ConnectionBusy),
    };
    loop {
        let idle = lock(&shared.idle).pop();
        let Some(idle) = idle else { break };
        if idle.since.elapsed() < IDLE_RESET_AFTER {
            return Ok(LibsqlConnection::new(idle.connection, permit, shared));
        }
        // A reset that does not finish means the server is not answering; the connection is dropped
        // and the next idle one, or a new one, is tried.
        if timeout(shared.request_timeout, idle.connection.reset()).await.is_ok() {
            return Ok(LibsqlConnection::new(idle.connection, permit, shared));
        }
    }
    let connection = shared
        .database
        .connect()
        .map_err(|error| map_error(error, false).error)?;
    Ok(LibsqlConnection::new(connection, permit, shared))
}

/// A connection checked out of the pool.
struct LibsqlConnection {
    /// `None` once the connection has been given back.
    connection: Option<libsql::Connection>,
    /// Held until the connection is back in the pool or gone, so the pool never opens more than
    /// `max_size`.
    _permit: OwnedSemaphorePermit,
    shared: Arc<Shared>,
    /// A `begin` was sent and no `commit` or `rollback` has completed since.
    in_transaction: bool,
    /// A request is in flight, or was and never finished (the future was dropped).
    busy: AtomicBool,
    /// The stream is known to be unusable (the server ended it, or a request timed out).
    lost: AtomicBool,
}

impl LibsqlConnection {
    fn new(connection: libsql::Connection, permit: OwnedSemaphorePermit, shared: &Arc<Shared>) -> Self {
        Self {
            connection: Some(connection),
            _permit: permit,
            shared: Arc::clone(shared),
            in_transaction: false,
            busy: AtomicBool::new(false),
            lost: AtomicBool::new(false),
        }
    }

    fn connection(&self) -> Result<&libsql::Connection> {
        self.connection
            .as_ref()
            .ok_or_else(|| driver_error(std::io::ErrorKind::BrokenPipe, "the connection was already given back"))
    }

    fn mark_lost(&self) {
        self.lost.store(true, Ordering::SeqCst);
    }

    /// Runs `sql` with no parameters and no result, such as `begin`, bounded by the request timeout.
    async fn run_control(&self, sql: &str) -> std::result::Result<(), Mapped> {
        let connection = self.connection().map_err(|error| Mapped {
            error,
            stream_lost: false,
        })?;
        let limit = self.shared.request_timeout;
        self.busy.store(true, Ordering::SeqCst);
        let outcome = timeout(limit, connection.execute(sql, ())).await;
        match outcome {
            Ok(Ok(_)) => {
                self.busy.store(false, Ordering::SeqCst);
                Ok(())
            }
            Ok(Err(error)) => {
                let mapped = settle(map_error(error, self.in_transaction), &self.busy, &self.lost);
                Err(mapped)
            }
            Err(_) => {
                self.mark_lost();
                Err(Mapped {
                    error: timed_out(limit),
                    stream_lost: true,
                })
            }
        }
    }
}

/// Updates the connection's flags after a failed call and hands the error on: a stream the server
/// dropped, or a failure that is not an answer from the server (the network, the client), leaves
/// the connection unusable; an answer from the server (a constraint, no such table) leaves it fine.
fn settle(mapped: Mapped, busy: &AtomicBool, lost: &AtomicBool) -> Mapped {
    if mapped.stream_lost || matches!(mapped.error, Error::Driver(_)) {
        lost.store(true, Ordering::SeqCst);
    } else {
        busy.store(false, Ordering::SeqCst);
    }
    mapped
}

impl Drop for LibsqlConnection {
    fn drop(&mut self) {
        let Some(connection) = self.connection.take() else {
            return;
        };
        // A connection in a transaction, in the middle of a request, or with a broken stream is
        // dropped instead: `libsql` asks the server to close its stream, and the server rolls back
        // and stops a running statement. Returning it would hand the next caller a stream in an
        // unknown state.
        if self.in_transaction || self.busy.load(Ordering::SeqCst) || self.lost.load(Ordering::SeqCst) {
            return;
        }
        lock(&self.shared.idle).push(Idle {
            connection,
            since: Instant::now(),
        });
    }
}

fn write_result(connection: &libsql::Connection, changes: u64) -> QueryResult {
    QueryResult {
        rows: Vec::new(),
        num_affected_rows: Some(changes),
        insert_id: Some(connection.last_insert_rowid()),
    }
}

fn refuse(error: Error) -> Mapped {
    Mapped {
        error,
        stream_lost: false,
    }
}

fn reject_second_statement(sql: &str) -> std::result::Result<(), Mapped> {
    if has_second_statement(sql) {
        return Err(refuse(multiple_statements()));
    }
    Ok(())
}

fn bind(query: &CompiledQuery) -> std::result::Result<Params, Mapped> {
    to_sql_all(&query.parameters).map(Params::Positional).map_err(refuse)
}

async fn next_row(rows: &mut libsql::Rows, columns: &Arc<[String]>) -> std::result::Result<Option<Row>, libsql::Error> {
    let Some(row) = rows.next().await? else {
        return Ok(None);
    };
    let values = (0..columns.len())
        .map(|index| row.get_value(index as i32).map(from_sql))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(Some(Row::new(Arc::clone(columns), values)))
}

/// Runs one statement and collects its rows: a statement with no columns runs as a write, and one
/// with columns as a read.
async fn run_query(
    connection: &libsql::Connection,
    query: &CompiledQuery,
    params: Params,
    in_transaction: bool,
) -> std::result::Result<QueryResult, Mapped> {
    let fail = |error| map_error(error, in_transaction);
    let statement = connection.prepare(&query.sql).await.map_err(fail)?;
    if statement.column_count() == 0 {
        let changes = statement.execute(params).await.map_err(fail)?;
        return Ok(write_result(connection, changes as u64));
    }
    let columns: Arc<[String]> = statement.columns().iter().map(|c| c.name().to_owned()).collect();
    let mut rows = statement.query(params).await.map_err(fail)?;
    let mut collected = Vec::new();
    while let Some(row) = next_row(&mut rows, &columns).await.map_err(fail)? {
        collected.push(row);
    }
    Ok(QueryResult {
        rows: collected,
        ..QueryResult::default()
    })
}

impl DatabaseConnection for LibsqlConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        Box::pin(async move {
            let connection = self.connection()?;
            let limit = self.shared.request_timeout;
            // Checked before the request, so a text that is refused leaves the connection usable.
            reject_second_statement(&query.sql).map_err(|mapped| mapped.error)?;
            let params = bind(query).map_err(|mapped| mapped.error)?;
            self.busy.store(true, Ordering::SeqCst);
            match timeout(limit, run_query(connection, query, params, self.in_transaction)).await {
                Ok(Ok(result)) => {
                    self.busy.store(false, Ordering::SeqCst);
                    Ok(result)
                }
                Ok(Err(mapped)) => Err(settle(mapped, &self.busy, &self.lost).error),
                Err(_) => {
                    self.mark_lost();
                    Err(timed_out(limit))
                }
            }
        })
    }

    fn stream_query<'a>(
        &'a mut self,
        query: &'a CompiledQuery,
        chunk_size: usize,
    ) -> BoxStream<'a, Result<QueryResult>> {
        let Some(connection) = self.connection.as_ref() else {
            return Box::pin(Failed(Some(driver_error(
                std::io::ErrorKind::BrokenPipe,
                "the connection was already given back",
            ))));
        };
        Box::pin(ChunkStream {
            context: StreamContext {
                connection,
                query,
                chunk_size: chunk_size.max(1),
                in_transaction: self.in_transaction,
                limit: self.shared.request_timeout,
                busy: &self.busy,
                lost: &self.lost,
            },
            phase: Some(Phase::Start),
            step: None,
        })
    }

    /// Settings are ignored: libSQL has no isolation levels, and `begin read only` is accepted but not
    /// enforced.
    fn begin_transaction(&mut self, _settings: TransactionSettings) -> BoxFuture<'_, Result<()>> {
        // Marked before the statement is sent: a future dropped half-way still discards the connection.
        self.in_transaction = true;
        Box::pin(async move { self.run_control("begin").await.map_err(|mapped| mapped.error) })
    }

    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let result = self.run_control("commit").await;
            match result {
                Ok(()) => {
                    self.in_transaction = false;
                    Ok(())
                }
                Err(mapped) => {
                    if mapped.stream_lost {
                        self.in_transaction = false;
                    }
                    Err(mapped.error)
                }
            }
        })
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let result = self.run_control("rollback").await;
            self.in_transaction = false;
            match result {
                // The server already ended the transaction with its stream: nothing is left to undo.
                Err(mapped) if mapped.stream_lost => Ok(()),
                other => other.map_err(|mapped| mapped.error),
            }
        })
    }

    /// Dropping the connection is the cancel: the server stops a statement whose client went away.
    fn abort_query(self: Box<Self>, _strategy: CancelStrategy) {
        self.mark_lost();
    }
}

/// A stream that fails once.
struct Failed(Option<Error>);

impl Stream for Failed {
    type Item = Result<QueryResult>;

    fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(self.0.take().map(Err))
    }
}

/// What a chunk stream borrows from its connection.
#[derive(Clone, Copy)]
struct StreamContext<'a> {
    connection: &'a libsql::Connection,
    query: &'a CompiledQuery,
    chunk_size: usize,
    in_transaction: bool,
    limit: Duration,
    busy: &'a AtomicBool,
    lost: &'a AtomicBool,
}

enum Phase {
    /// Nothing sent yet.
    Start,
    /// The cursor is open.
    Reading {
        rows: libsql::Rows,
        columns: Arc<[String]>,
    },
    /// The rows read so far went out; this error goes out next.
    Failed(Error),
    Done,
}

type Step<'a> = Pin<Box<dyn Future<Output = (Option<Result<QueryResult>>, Phase)> + Send + 'a>>;

struct ChunkStream<'a> {
    context: StreamContext<'a>,
    phase: Option<Phase>,
    step: Option<Step<'a>>,
}

impl Stream for ChunkStream<'_> {
    type Item = Result<QueryResult>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = &mut *self;
        if this.step.is_none() {
            match this.phase.take() {
                None | Some(Phase::Done) => return Poll::Ready(None),
                Some(phase) => this.step = Some(advance(this.context, phase)),
            }
        }
        // INVARIANT: `step` is set just above whenever it was empty and a phase remained.
        let step = this.step.as_mut().expect("a step was just set");
        match step.as_mut().poll(cx) {
            Poll::Pending => Poll::Pending,
            Poll::Ready((item, next)) => {
                this.step = None;
                this.phase = Some(next);
                Poll::Ready(item)
            }
        }
    }
}

/// Moves a stream forward by one chunk, or one error, or its end.
fn advance<'a>(context: StreamContext<'a>, phase: Phase) -> Step<'a> {
    Box::pin(async move {
        match phase {
            Phase::Start => match timeout(context.limit, open(context)).await {
                Ok(step) => step,
                Err(_) => {
                    context.lost.store(true, Ordering::SeqCst);
                    (Some(Err(timed_out(context.limit))), Phase::Done)
                }
            },
            Phase::Reading { rows, columns } => {
                match timeout(context.limit, read_chunk(context, rows, columns)).await {
                    Ok(step) => step,
                    Err(_) => {
                        context.lost.store(true, Ordering::SeqCst);
                        (Some(Err(timed_out(context.limit))), Phase::Done)
                    }
                }
            }
            Phase::Failed(error) => (Some(Err(error)), Phase::Done),
            Phase::Done => (None, Phase::Done),
        }
    })
}

/// Fails the stream with the server's answer, and records what that does to the connection.
fn fail(context: StreamContext<'_>, mapped: Mapped) -> (Option<Result<QueryResult>>, Phase) {
    let mapped = settle(mapped, context.busy, context.lost);
    (Some(Err(mapped.error)), Phase::Done)
}

async fn open(context: StreamContext<'_>) -> (Option<Result<QueryResult>>, Phase) {
    let StreamContext {
        connection,
        query,
        in_transaction,
        ..
    } = context;
    if let Err(mapped) = reject_second_statement(&query.sql) {
        return (Some(Err(mapped.error)), Phase::Done);
    }
    let params = match bind(query) {
        Ok(params) => params,
        Err(mapped) => return (Some(Err(mapped.error)), Phase::Done),
    };
    context.busy.store(true, Ordering::SeqCst);
    let statement = match connection.prepare(&query.sql).await {
        Ok(statement) => statement,
        Err(error) => return fail(context, map_error(error, in_transaction)),
    };
    if statement.column_count() == 0 {
        return match statement.execute(params).await {
            Ok(changes) => {
                context.busy.store(false, Ordering::SeqCst);
                (Some(Ok(write_result(connection, changes as u64))), Phase::Done)
            }
            Err(error) => fail(context, map_error(error, in_transaction)),
        };
    }
    let columns: Arc<[String]> = statement.columns().iter().map(|c| c.name().to_owned()).collect();
    match statement.query(params).await {
        Ok(rows) => read_chunk(context, rows, columns).await,
        Err(error) => fail(context, map_error(error, in_transaction)),
    }
}

/// Reads up to `chunk_size` rows. A read that fails after some rows went into the chunk sends the
/// chunk first and the error next.
async fn read_chunk(
    context: StreamContext<'_>,
    mut rows: libsql::Rows,
    columns: Arc<[String]>,
) -> (Option<Result<QueryResult>>, Phase) {
    let mut chunk = Vec::new();
    loop {
        match next_row(&mut rows, &columns).await {
            Ok(Some(row)) => {
                chunk.push(row);
                if chunk.len() >= context.chunk_size {
                    return (Some(Ok(chunk_result(chunk))), Phase::Reading { rows, columns });
                }
            }
            Ok(None) => {
                context.busy.store(false, Ordering::SeqCst);
                return if chunk.is_empty() {
                    (None, Phase::Done)
                } else {
                    (Some(Ok(chunk_result(chunk))), Phase::Done)
                };
            }
            Err(error) => {
                let mapped = settle(map_error(error, context.in_transaction), context.busy, context.lost);
                return if chunk.is_empty() {
                    (Some(Err(mapped.error)), Phase::Done)
                } else {
                    (Some(Ok(chunk_result(chunk))), Phase::Failed(mapped.error))
                };
            }
        }
    }
}

fn chunk_result(rows: Vec<Row>) -> QueryResult {
    QueryResult {
        rows,
        ..QueryResult::default()
    }
}
