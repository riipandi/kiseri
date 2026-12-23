//! The driver, its connections, and the portal stream.

use std::collections::HashMap;
use std::error::Error as StdError;
use std::fmt::Write as _;
use std::future::{Future, poll_fn};
use std::io;
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use deadpool::managed::{Object, ObjectId};
use futures_core::Stream;
use kiseri::driver::{
    BoxFuture, BoxStream, CancelStrategy, DatabaseConnection, Driver, QueryResult, TransactionSettings,
};
use kiseri::operation_node::RootNode;
use kiseri::{CompiledQuery, Error, Result};
use tokio_postgres::error::SqlState;
use tokio_postgres::{Error as PgError, Portal, Row as PgRow, RowStream, Statement, Transaction};

use crate::bind::Param;
use crate::builder::PostgresDriverBuilder;
use crate::decode::decode_row;
use crate::error::map_error;
use crate::pool::{Client, Manager, Pool, Statements, with_timeout};
#[cfg(feature = "runtime-tokio")]
use crate::runtime::TokioRuntime;

/// How long a cleanup task (a rollback, a cancel) may run before its connection is closed instead
/// of returned to the pool.
#[cfg(not(test))]
const CLEANUP_DEADLINE: Duration = Duration::from_secs(30);
#[cfg(test)]
const CLEANUP_DEADLINE: Duration = Duration::from_millis(500);

/// A PostgreSQL driver: a pool of `tokio-postgres` connections.
///
/// Pass it to [`PostgresDialect::new`](crate::PostgresDialect::new). It runs on the [`Runtime`](crate::Runtime)
/// its pool was built with, so it needs no particular async runtime. A clone shares the pool.
///
/// A connection dropped inside a transaction goes to a task on that runtime that rolls back before
/// the pool hands it out again (when the runtime cannot run the task, the connection is closed
/// instead, and the server rolls back). When a query's future
/// or stream is dropped mid-flight, the cancel strategy decides:
///
/// - `CancelQuery` runs `pg_cancel_backend` for the connection's backend (its process id is read
///   once per connection, before the first query that may need it) on another connection from the
///   pool. That is the only cancel that cannot hit the next query: it has been delivered when it
///   returns, and the connection is held until the cancelled query is over. When the pool is full
///   and has no idle connection (always a pool of one), the driver sends a cancel request the
///   `tokio-postgres` way instead, over a new connection that gives no acknowledgement, so it
///   cannot say when the cancel has been handled: the connection is then closed rather than
///   reused.
/// - `KillSession` runs `pg_terminate_backend` the same way and removes the connection from the
///   pool.
/// - `IgnoreQuery` waits for the query to finish before the connection goes back to the pool.
///
/// Behind a pooler in transaction mode
/// ([`transaction_pooler`](PostgresDriverBuilder::transaction_pooler)) the process id is never read,
/// because the process may serve another client a moment later. `CancelQuery` and `KillSession` both
/// send the cancel request, which the pooler routes to the query of this connection only, and close
/// the connection to the pooler. `KillSession` cannot end the server's session there: the pooler
/// owns it.
///
/// An error the server reports for a cancelled query (SQLSTATE `57014`), whoever asked for it, is
/// [`Error::Cancelled`].
///
/// Since v0.1.0.
#[derive(Clone, Debug)]
pub struct PostgresDriver {
    backends: Arc<Backends>,
}

/// The pool, and the server process id of each connection in it, so that a cancel can name the
/// process. A connection's id is read once; the map is cleared when it grows large (a miss only
/// costs one more `pg_backend_pid()`).
#[derive(Debug)]
struct Backends {
    pool: Pool,
    pids: Mutex<HashMap<ObjectId, i32>>,
}

const PID_CACHE_LIMIT: usize = 1024;

impl Backends {
    fn new(pool: Pool) -> Arc<Self> {
        Arc::new(Self {
            pool,
            pids: Mutex::new(HashMap::new()),
        })
    }

    fn pids(&self) -> std::sync::MutexGuard<'_, HashMap<ObjectId, i32>> {
        self.pids.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A connection other than the ones in use, for a control statement, if the pool has room
    /// for one without waiting.
    async fn control(&self) -> Option<Client> {
        let status = self.pool.status();
        if status.available == 0 && status.size >= status.max_size {
            return None;
        }
        Manager::checkout(&self.pool).await.ok()
    }

    /// Runs `task` on the pool's runtime.
    fn spawn(&self, task: BoxFuture<'static, ()>) {
        self.pool.manager().runtime().spawn(task);
    }
}

impl PostgresDriver {
    /// A builder for a driver that connects to `url` (`postgres://user:password@host:port/database`,
    /// or the key-value form `tokio-postgres` accepts). It sets the pool, the timeouts, the TLS
    /// connector, and the [`Runtime`](crate::Runtime).
    ///
    /// Since v0.1.0.
    pub fn builder(url: &str) -> PostgresDriverBuilder {
        PostgresDriverBuilder::new(url)
    }

    /// Builds a pool for `url` on tokio, without TLS, with the builder's default settings. The
    /// pool opens connections on first use, so a wrong host or password fails the first query,
    /// not this call. A query waits at most five seconds for a free connection
    /// ([`Error::ConnectionBusy`]).
    ///
    /// The connection is not encrypted, so every query and result crosses the network in the
    /// clear; use this for a local or otherwise trusted network. For TLS, another runtime, or
    /// other pool settings use [`builder`](Self::builder).
    ///
    /// Since v0.1.0.
    #[cfg(feature = "runtime-tokio")]
    pub fn connect(url: &str) -> Result<Self> {
        Self::builder(url).runtime(TokioRuntime::new()).build()
    }

    pub(crate) fn with_pool(pool: Pool) -> Self {
        Self {
            backends: Backends::new(pool),
        }
    }
}

impl Driver for PostgresDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        Box::pin(async {
            let client = Manager::checkout(&self.backends.pool).await?;
            let object_id = Object::id(&client);
            let backend_pid = self.backends.pids().get(&object_id).copied();
            Ok(Box::new(PostgresConnection {
                client: Some(client),
                backends: Arc::clone(&self.backends),
                object_id,
                in_transaction: false,
                backend_pid,
            }) as Box<dyn DatabaseConnection>)
        })
    }

    /// The pooled connection goes back to the pool when its value drops, which is also what a
    /// cancelled query does.
    fn release_connection(&self, connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        drop(connection);
        Box::pin(std::future::ready(Ok(())))
    }

    /// False behind a [transaction pooler](PostgresDriverBuilder::transaction_pooler).
    fn keeps_session(&self) -> bool {
        !self.backends.pool.manager().is_transaction_pooler()
    }
}

struct PostgresConnection {
    /// `None` once a cleanup task owns the pooled client.
    client: Option<Client>,
    /// The pool, for a control connection, and the process ids it has seen.
    backends: Arc<Backends>,
    object_id: ObjectId,
    /// A `BEGIN` was sent and no `COMMIT` or `ROLLBACK` has completed since.
    in_transaction: bool,
    /// The server process of this connection, read before a query that may be cancelled.
    backend_pid: Option<i32>,
}

fn connection_gone() -> Error {
    Error::Driver(Arc::new(std::io::Error::other(
        "the connection was already handed to a cleanup task",
    )))
}

impl PostgresConnection {
    fn client(&self) -> Result<&Client> {
        self.client.as_ref().ok_or_else(connection_gone)
    }
}

/// A pooled client in the hands of a cleanup task. The cleanup is what makes the connection safe
/// to reuse, so a task that is dropped before it finishes (a runtime that could not run it, or one
/// that shut down) closes the connection instead of returning it to the pool.
struct Held(Option<Client>);

impl Held {
    /// Lets the connection go back to the pool.
    fn release(mut self) {
        drop(self.0.take());
    }
}

impl std::ops::Deref for Held {
    type Target = Client;

    fn deref(&self) -> &Client {
        // INVARIANT: the client is taken only by `release` and `drop`, which consume or end the value.
        self.0.as_ref().expect("a held client is present until it is released")
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(client) = self.0.take() {
            discard(client);
        }
    }
}

/// Runs `cleanup` on the pool's runtime with the pooled client. A runtime that cannot run it
/// drops the task, and the client is closed (see [`Held`]): the server ends the session and rolls
/// back. A cleanup still running after `CLEANUP_DEADLINE` (a connection that stalls, such as a
/// dead network with no reset) is dropped the same way, so a stalled link cannot hold the pool's
/// connections for as long as the operating system waits.
fn spawn_cleanup<Fut>(backends: &Backends, client: Client, cleanup: impl FnOnce(Held) -> Fut)
where
    Fut: Future<Output = ()> + Send + 'static,
{
    let runtime = Arc::clone(backends.pool.manager().runtime());
    let cleanup = cleanup(Held(Some(client)));
    backends.spawn(Box::pin(async move {
        with_timeout(&*runtime, Some(CLEANUP_DEADLINE), cleanup).await;
    }));
}

/// Removes the client from the pool and closes it; the pool opens a fresh one when it needs one.
fn discard(client: Client) {
    drop(Object::take(client));
}

/// Waits for everything sent on the client to finish, by running `sql` after it, then lets the
/// client go back to the pool. A client whose connection broke is closed instead.
async fn settle(client: Held, sql: &str) {
    match client.batch_execute(sql).await {
        // A server error means the connection answered; only that statement failed.
        Ok(()) => client.release(),
        Err(error) if error.as_db_error().is_some() => client.release(),
        Err(_) => drop(client),
    }
}

async fn rollback_and_return(client: Held) {
    settle(client, "rollback").await;
}

/// The cancellation of a dropped query, per strategy. The client is held until it is done, so the
/// connection cannot reach another caller while a cancel is still on its way.
async fn abort(client: Held, backends: Arc<Backends>, strategy: CancelStrategy, pid: Option<i32>) {
    // Always a `ROLLBACK`: outside a transaction it only warns, and a stream that was dropped has
    // an internal transaction open whose own `ROLLBACK` the cancel may have cut short.
    let settle_sql = "rollback";
    if strategy == CancelStrategy::IgnoreQuery {
        return settle(client, settle_sql).await;
    }
    let function = match strategy {
        CancelStrategy::KillSession => "pg_terminate_backend",
        _ => "pg_cancel_backend",
    };
    if let Some(pid) = pid
        && signal_backend(&backends, function, pid).await
    {
        // The signal is pending in the backend before this returns, so whatever it hits is
        // already over by the time `settle` is answered.
        if strategy == CancelStrategy::KillSession {
            backends.pids().remove(&Object::id(&client));
            return drop(client);
        }
        return settle(client, settle_sql).await;
    }
    // No control connection, or no process id (a transaction pooler): a cancel request names this
    // connection, so it reaches no other client, but it says nothing about when it takes effect, so
    // the connection cannot be trusted to be free of it afterwards.
    let _ = backends
        .pool
        .manager()
        .cancel(&client.target, client.cancel_token())
        .await;
    backends.pids().remove(&Object::id(&client));
    drop(client);
}

/// Runs `pg_cancel_backend(pid)` or `pg_terminate_backend(pid)` on another pooled connection, as
/// Kysely's control client does. False when no such connection is available or the call failed.
async fn signal_backend(backends: &Backends, function: &str, pid: i32) -> bool {
    let Some(control) = backends.control().await else {
        return false;
    };
    // Held, so a cleanup that runs out of time closes this connection too, mid-statement.
    let control = Held(Some(control));
    let sent = control
        .execute(&format!("select {function}($1)"), &[&pid])
        .await
        .is_ok();
    control.release();
    sent
}

/// `begin`, or `start transaction` with the isolation level and access mode, as Kysely does.
fn begin_statement(settings: &TransactionSettings) -> String {
    if settings.isolation_level.is_none() && settings.access_mode.is_none() {
        return "begin".to_owned();
    }
    let mut sql = String::from("start transaction");
    if let Some(level) = settings.isolation_level {
        let _ = write!(sql, " isolation level {level}");
    }
    if let Some(mode) = settings.access_mode {
        let _ = write!(sql, " {mode}");
    }
    sql
}

impl Drop for PostgresConnection {
    fn drop(&mut self) {
        // The pooled connection must not be handed out inside a transaction; the task rolls back
        // first and only then lets it return.
        if self.in_transaction
            && let Some(client) = self.client.take()
        {
            spawn_cleanup(&self.backends, client, rollback_and_return);
        }
    }
}

impl DatabaseConnection for PostgresConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        Box::pin(async move { run(self.client()?, query, self.in_transaction).await })
    }

    fn stream_query<'a>(
        &'a mut self,
        query: &'a CompiledQuery,
        chunk_size: usize,
    ) -> BoxStream<'a, Result<QueryResult>> {
        let in_transaction = self.in_transaction;
        let Some(client) = self.client.as_mut() else {
            return Box::pin(Failed(Some(connection_gone())));
        };
        Box::pin(ChunkStream {
            state: Some(Box::new(State::Start {
                client,
                query,
                // A portal reads at most `i32::MAX` rows, and `0` would mean no limit.
                chunk_size: chunk_size.clamp(1, i32::MAX as usize),
                in_transaction,
            })),
            step: None,
        })
    }

    fn begin_transaction(&mut self, settings: TransactionSettings) -> BoxFuture<'_, Result<()>> {
        // Marked before the statement is sent: a future dropped half-way still gets a rollback.
        self.in_transaction = true;
        Box::pin(async move {
            let sql = begin_statement(&settings);
            self.client()?.batch_execute(&sql).await.map_err(map_error)
        })
    }

    /// Postgres completes `COMMIT` quietly as a rollback when an earlier statement failed, and
    /// `tokio-postgres` does not expose the command tag Kysely reads. A `select 1` sent before the
    /// `COMMIT` in the same message fails with SQLSTATE `25P02` exactly when the transaction is
    /// aborted, and the failure skips the `COMMIT`.
    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            match self.client()?.batch_execute("select 1; commit").await {
                Ok(()) => {
                    self.in_transaction = false;
                    Ok(())
                }
                Err(error) if error.code() == Some(&SqlState::IN_FAILED_SQL_TRANSACTION) => {
                    let _ = self.client()?.batch_execute("rollback").await;
                    self.in_transaction = false;
                    Err(Error::TransactionAborted)
                }
                Err(error) => Err(map_error(error)),
            }
        })
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let result = self.client()?.batch_execute("rollback").await.map_err(map_error);
            self.in_transaction = false;
            result
        })
    }

    fn before_query(&mut self, strategy: CancelStrategy) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            // Behind a transaction pooler the process serves another client after this statement, and
            // signalling it later would cancel that client's query.
            if strategy != CancelStrategy::IgnoreQuery
                && self.backend_pid.is_none()
                && !self.backends.pool.manager().is_transaction_pooler()
            {
                let row = self
                    .client()?
                    .query_one("select pg_backend_pid()", &[])
                    .await
                    .map_err(map_error)?;
                let pid: i32 = row.get(0);
                self.backend_pid = Some(pid);
                let mut pids = self.backends.pids();
                if pids.len() >= PID_CACHE_LIMIT {
                    pids.clear();
                }
                pids.insert(self.object_id, pid);
            }
            Ok(())
        })
    }

    fn abort_query(mut self: Box<Self>, strategy: CancelStrategy) {
        // The task owns the rollback now; `Drop` must not queue a second one.
        self.in_transaction = false;
        let (backends, pid) = (Arc::clone(&self.backends), self.backend_pid);
        if let Some(client) = self.client.take() {
            let cleanup_backends = Arc::clone(&backends);
            spawn_cleanup(&cleanup_backends, client, move |client| abort(client, backends, strategy, pid));
        }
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

fn column_names(statement: &Statement) -> Arc<[String]> {
    statement.columns().iter().map(|col| col.name().to_owned()).collect()
}

async fn next_row(stream: &mut Pin<&mut RowStream>) -> Option<std::result::Result<PgRow, PgError>> {
    poll_fn(|cx| stream.as_mut().poll_next(cx)).await
}

/// Postgres reports the changed-row count in the command tag; `tokio-postgres` exposes the count
/// but not the tag. A write the builders compile is known from its node; raw SQL is counted as a
/// write when it returns no columns, so a raw `select` does not report its row count as changes.
fn counts_as_write(query: &CompiledQuery, statement: &Statement) -> bool {
    match query.query {
        RootNode::Insert(_) | RootNode::Update(_) | RootNode::Delete(_) | RootNode::Merge(_) => true,
        RootNode::Select(_)
        | RootNode::CreateTable(_)
        | RootNode::AlterTable(_)
        | RootNode::DropTable(_)
        | RootNode::CreateIndex(_)
        | RootNode::DropIndex(_) => false,
        RootNode::Raw(_) => statement.columns().is_empty(),
    }
}

/// Whether the server rejected a cached statement because the schema changed under it (a column
/// type, for one, which fails the bind with "cached plan must not change result type").
fn is_stale(error: &PgError) -> bool {
    error.code() == Some(&SqlState::FEATURE_NOT_SUPPORTED)
}

/// The statement a stream or a query reads rows of, to be forgotten when they do not fit it.
#[derive(Clone, Copy)]
struct Source<'a> {
    statements: &'a Statements,
    sql: &'a str,
}

impl Source<'_> {
    /// Maps an error met while reading rows. Behind a pooler the statement may have been described
    /// on one server connection and run on another that planned it after a schema change: the rows
    /// then have another number of columns, which `tokio-postgres` reports as invalid data. The
    /// statement has run, so it is not run again here; the next run prepares it afresh.
    fn read_error(self, error: PgError) -> Error {
        let misfit = StdError::source(&error)
            .and_then(|cause| cause.downcast_ref::<io::Error>())
            .is_some_and(|cause| cause.kind() == io::ErrorKind::InvalidData);
        if misfit && self.statements.behind_a_pooler() {
            self.statements.outdated(self.sql);
        }
        map_error(error)
    }
}

/// Whether running `query` can change what the cached statements of its connection see: a schema
/// statement, or raw SQL that returns no columns (which may be one).
fn changes_schema(query: &CompiledQuery, statement: &Statement) -> bool {
    match query.query {
        RootNode::CreateTable(_)
        | RootNode::AlterTable(_)
        | RootNode::DropTable(_)
        | RootNode::CreateIndex(_)
        | RootNode::DropIndex(_) => true,
        RootNode::Select(_) | RootNode::Insert(_) | RootNode::Update(_) | RootNode::Delete(_) | RootNode::Merge(_) => {
            false
        }
        RootNode::Raw(_) => statement.columns().is_empty(),
    }
}

async fn start(client: &Client, query: &CompiledQuery) -> std::result::Result<(Statement, RowStream), PgError> {
    let statement = client.prepare_cached(&query.sql).await?;
    let params: Vec<Param<'_>> = query.parameters.iter().map(Param).collect();
    let stream = client.query_raw(&statement, &params).await?;
    Ok((statement, stream))
}

/// Runs `query` on `client`. A stale statement fails at the bind, or behind a pooler already when it
/// is prepared, before anything ran, so outside a transaction it is prepared again and run once
/// more; inside one the transaction is already aborted by the failure and the error is returned.
async fn run(client: &Client, query: &CompiledQuery, in_transaction: bool) -> Result<QueryResult> {
    let source = Source {
        statements: client.statements(),
        sql: &query.sql,
    };
    let (statement, stream) = match start(client, query).await {
        Err(error) if is_stale(&error) => {
            source.statements.outdated(source.sql);
            if in_transaction {
                return Err(map_error(error));
            }
            start(client, query).await
        }
        started => started,
    }
    .map_err(map_error)?;
    let columns = column_names(&statement);
    let mut stream = pin!(stream);
    let mut rows = Vec::new();
    while let Some(row) = next_row(&mut stream).await {
        rows.push(decode_row(&row.map_err(|error| source.read_error(error))?, &columns)?);
    }
    let num_affected_rows = if counts_as_write(query, &statement) {
        stream.rows_affected()
    } else {
        None
    };
    if changes_schema(query, &statement) {
        client.forget_statements();
    }
    Ok(QueryResult {
        rows,
        num_affected_rows,
        insert_id: None,
    })
}

/// Where a chunk stream is. A portal exists only inside a transaction, so outside one the stream
/// opens one, reads `chunk_size` rows at a time, and commits when the portal is exhausted (a write
/// with `returning` must keep its changes). Dropping the stream drops the transaction, which rolls
/// it back. Inside the caller's own transaction a second `BEGIN` would nest and the final `COMMIT`
/// would end the caller's transaction, so the stream reads the rows as the server sends them
/// (`Rows`) and groups them into chunks. `count_write` is set until the first chunk is read: a
/// write that returns no rows then streams one chunk holding its changed-row count, as SQLite does.
enum State<'a> {
    Start {
        client: &'a mut Client,
        query: &'a CompiledQuery,
        chunk_size: usize,
        in_transaction: bool,
    },
    Rows {
        stream: Pin<Box<RowStream>>,
        columns: Arc<[String]>,
        chunk_size: usize,
        count_write: bool,
        source: Source<'a>,
    },
    Reading {
        transaction: Transaction<'a>,
        source: Source<'a>,
        portal: Portal,
        columns: Arc<[String]>,
        chunk_size: usize,
    },
    Commit(Transaction<'a>),
}

type Step<'a> = Option<(Result<QueryResult>, Option<Box<State<'a>>>)>;

struct ChunkStream<'a> {
    state: Option<Box<State<'a>>>,
    step: Option<BoxFuture<'a, Step<'a>>>,
}

impl<'a> Stream for ChunkStream<'a> {
    type Item = Result<QueryResult>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if self.step.is_none() {
            let Some(state) = self.state.take() else {
                return Poll::Ready(None);
            };
            self.step = Some(Box::pin(advance(*state)));
        }
        let Some(step) = self.step.as_mut() else {
            return Poll::Ready(None);
        };
        match step.as_mut().poll(cx) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(output) => {
                self.step = None;
                match output {
                    None => Poll::Ready(None),
                    Some((item, next)) => {
                        self.state = next;
                        Poll::Ready(Some(item))
                    }
                }
            }
        }
    }
}

/// One step of the stream: open the portal, read a chunk, or commit.
async fn advance(state: State<'_>) -> Step<'_> {
    let (transaction, source, portal, columns, chunk_size, count_write) = match state {
        State::Start {
            client,
            query,
            chunk_size,
            in_transaction: true,
        } => match open_rows(client, query).await {
            Ok((stream, source, columns, count_write)) => {
                return read_rows(State::Rows {
                    source,
                    stream,
                    columns,
                    chunk_size,
                    count_write,
                })
                .await;
            }
            Err(error) => return Some((Err(error), None)),
        },
        State::Start {
            client,
            query,
            chunk_size,
            in_transaction: false,
        } => match open(client, query).await {
            Ok((transaction, source, portal, columns, count_write)) => {
                (transaction, source, portal, columns, chunk_size, count_write)
            }
            Err(error) => return Some((Err(error), None)),
        },
        rows @ State::Rows { .. } => return read_rows(rows).await,
        State::Reading {
            transaction,
            source,
            portal,
            columns,
            chunk_size,
        } => (transaction, source, portal, columns, chunk_size, false),
        State::Commit(transaction) => return finish(transaction).await,
    };
    let (rows, affected) = match read_chunk(&transaction, source, &portal, &columns, chunk_size).await {
        Ok(read) => read,
        Err(error) => return Some((Err(error), None)),
    };
    if rows.is_empty() {
        if count_write && affected.is_some() {
            let result = QueryResult {
                num_affected_rows: affected,
                ..QueryResult::default()
            };
            return Some((Ok(result), Some(Box::new(State::Commit(transaction)))));
        }
        return finish(transaction).await;
    }
    // A short chunk means the portal is exhausted: skip the empty read Kysely's cursor makes.
    let next = if rows.len() < chunk_size {
        State::Commit(transaction)
    } else {
        State::Reading {
            transaction,
            source,
            portal,
            columns,
            chunk_size,
        }
    };
    let result = QueryResult {
        rows,
        ..QueryResult::default()
    };
    Some((Ok(result), Some(Box::new(next))))
}

type OpenRows<'a> = (Pin<Box<RowStream>>, Source<'a>, Arc<[String]>, bool);

async fn open_rows<'a>(client: &'a Client, query: &'a CompiledQuery) -> Result<OpenRows<'a>> {
    let source = Source {
        statements: client.statements(),
        sql: &query.sql,
    };
    let (statement, stream) = start(client, query).await.map_err(|error| {
        if is_stale(&error) {
            source.statements.outdated(source.sql);
        }
        map_error(error)
    })?;
    Ok((
        Box::pin(stream),
        source,
        column_names(&statement),
        counts_as_write(query, &statement),
    ))
}

/// Reads up to one chunk from the row stream of a statement inside the caller's transaction.
async fn read_rows<'a>(state: State<'a>) -> Step<'a> {
    let State::Rows {
        mut stream,
        columns,
        chunk_size,
        count_write,
        source,
    } = state
    else {
        return None;
    };
    let mut rows = Vec::new();
    let mut exhausted = false;
    while rows.len() < chunk_size {
        match poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
            Some(Ok(row)) => match decode_row(&row, &columns) {
                Ok(row) => rows.push(row),
                Err(error) => return Some((Err(error), None)),
            },
            Some(Err(error)) => return Some((Err(source.read_error(error)), None)),
            None => {
                exhausted = true;
                break;
            }
        }
    }
    if rows.is_empty() {
        let affected = stream.rows_affected().filter(|_| count_write && exhausted);
        let result = QueryResult {
            num_affected_rows: affected,
            ..QueryResult::default()
        };
        return affected.map(|_| (Ok(result), None));
    }
    let next = (!exhausted).then(|| {
        Box::new(State::Rows {
            stream,
            columns,
            chunk_size,
            count_write: false,
            source,
        })
    });
    let result = QueryResult {
        rows,
        ..QueryResult::default()
    };
    Some((Ok(result), next))
}

async fn finish(transaction: Transaction<'_>) -> Step<'_> {
    match transaction.commit().await {
        Ok(()) => None,
        Err(error) => Some((Err(map_error(error)), None)),
    }
}

type OpenPortal<'a> = (Transaction<'a>, Source<'a>, Portal, Arc<[String]>, bool);

async fn open<'a>(client: &'a mut Client, query: &'a CompiledQuery) -> Result<OpenPortal<'a>> {
    let params: Vec<Param<'_>> = query.parameters.iter().map(Param).collect();
    let (session, statements) = client.split();
    let source = Source {
        statements,
        sql: &query.sql,
    };
    // Prepared before the `BEGIN`: a statement belongs to the session, and the transaction
    // holds the client until it ends.
    let mut statement = match statements.prepare(session, source.sql).await {
        Err(error) if is_stale(&error) && statements.behind_a_pooler() => {
            statements.outdated(source.sql);
            statements.prepare(session, source.sql).await
        }
        prepared => prepared,
    }
    .map_err(map_error)?;
    let transaction = session.transaction().await.map_err(map_error)?;
    let portal = match transaction.bind_raw(&statement, &params).await {
        Err(error) if is_stale(&error) => {
            statements.outdated(source.sql);
            if !statements.behind_a_pooler() {
                return Err(map_error(error));
            }
            // Nothing ran: the failed bind was the first statement of the transaction. It starts
            // over on the same `Transaction`, whose borrow of the client lasts as long as the stream.
            transaction.batch_execute("rollback; begin").await.map_err(map_error)?;
            statement = statements
                .prepare(transaction.client(), source.sql)
                .await
                .map_err(map_error)?;
            transaction.bind_raw(&statement, &params).await
        }
        bound => bound,
    }
    .map_err(map_error)?;
    let count_write = counts_as_write(query, &statement);
    Ok((transaction, source, portal, column_names(&statement), count_write))
}

async fn read_chunk(
    transaction: &Transaction<'_>,
    source: Source<'_>,
    portal: &Portal,
    columns: &Arc<[String]>,
    chunk_size: usize,
) -> Result<(Vec<kiseri::Row>, Option<u64>)> {
    let max_rows = i32::try_from(chunk_size).unwrap_or(i32::MAX);
    let stream = transaction
        .query_portal_raw(portal, max_rows)
        .await
        .map_err(map_error)?;
    let mut stream = pin!(stream);
    let mut rows = Vec::new();
    while let Some(row) = next_row(&mut stream).await {
        rows.push(decode_row(&row.map_err(|error| source.read_error(error))?, columns)?);
    }
    Ok((rows, stream.rows_affected()))
}

// Its tests need a runtime to run on.
#[cfg(all(test, any(feature = "runtime-tokio", feature = "runtime-smol")))]
mod tests;
