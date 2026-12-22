//! The driver, its connections, and the row stream.
//!
//! `tiberius` is not cancel-safe: a query future dropped half-way leaves the connection in the
//! middle of an answer, and its next request reads the wrong packet. So no statement runs on the
//! caller's task. Each runs on a task of the pool's runtime that owns the pooled connection (a
//! [`Held`]) and hands it back with the answer; the caller only waits for that task. A caller that
//! goes away leaves the task running, and the cleanup that follows decides what happens to the
//! statement and whether the connection returns to the pool.

use std::borrow::Cow;
use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use deadpool::managed::Object;
use futures_core::Stream;
use kiseri::driver::{
    BoxFuture, BoxStream, CancelStrategy, DatabaseConnection, Driver, IsolationLevel, QueryResult, TransactionSettings,
};
use kiseri::operation_node::RootNode;
use kiseri::{CompiledQuery, Error, Result};
use tiberius::error::Error as TdsError;
use tiberius::{Command, CommandItem, IsolationLevel as TdsLevel};
use tokio::sync::mpsc;
use tokio::task::{JoinError, JoinHandle};
use tokio::time::timeout;

use crate::bind::{Binding, bind};
use crate::builder::MssqlDriverBuilder;
use crate::decode::decode_row;
use crate::error::{is_fatal, map_error};
use crate::pool::{Client, Manager, Pool, Session};

/// How long a cleanup task (a rollback, a cancel) may run before its connection is closed instead
/// of returned to the pool.
#[cfg(not(test))]
const CLEANUP_DEADLINE: Duration = Duration::from_secs(30);
#[cfg(test)]
const CLEANUP_DEADLINE: Duration = Duration::from_millis(500);

/// The isolation level the server starts every session with, and the one a connection goes back
/// to the pool with.
const DEFAULT_LEVEL: TdsLevel = TdsLevel::ReadCommitted;

/// What puts the session back on [`DEFAULT_LEVEL`]: tiberius begins a transaction with a level,
/// and the level stays on the session after the commit.
const RESET_LEVEL: &str = "set transaction isolation level read committed";

/// A SQL Server driver: a pool of `tiberius` connections.
///
/// Pass it to [`MssqlDialect::new`](crate::MssqlDialect::new). It runs on tokio and takes the
/// runtime from the one it is built in: build it inside a tokio runtime, and use it on that
/// runtime. A clone shares the pool.
///
/// The connection string is an `mssql://user:password@host:port/database` URL or an ADO string
/// (`server=tcp:host,1433;user=..;password=..;database=..`). Only SQL logins are supported. TLS is
/// required by default (`encrypt=true`), and the server's certificate must verify against the
/// operating system's roots; a server with the self-signed certificate it makes for itself needs
/// `trust_server_certificate=true` (`TrustServerCertificate=true` in an ADO string), which turns
/// verification off. `encrypt=false` encrypts the login only.
///
/// A query runs through `sp_executesql` with typed parameters (`@P1`, `@P2`, ..), so a statement
/// holds its own scope: a `set` in raw SQL does not outlive it. `num_affected_rows` is the count
/// of the statement's own rows, and `insert_id` is always `None`: SQL Server writes a generated
/// key back with `output`, which `returning` compiles to. A statement that returns several result
/// sets (raw SQL, or a trigger) reports the first one with columns.
///
/// Every connection starts a transaction with an explicit isolation level (read committed unless
/// the transaction names one), because the level stays on the session after the transaction ends;
/// the driver puts it back to read committed before the connection is reused. SQL Server has no
/// read-only transaction, so an access mode is ignored, as in Kysely. A failed statement leaves
/// the transaction open (`XACT_ABORT` is off), unless the server ended it (a deadlock victim,
/// error 1205), which [`DatabaseConnection::transaction_ended`] reports. `tiberius` cannot reset a
/// connection, so a `set`, a temporary table, or an application lock made by raw SQL on a pooled
/// connection stays on it.
///
/// When a query's future or stream is dropped mid-flight, the cancel strategy decides:
///
/// - `CancelQuery` and `KillSession` run `KILL <session id>` from a second connection and close
///   the connection: SQL Server has no way to stop one statement and keep the session, and
///   `tiberius`'s own cancel breaks the connection it cancels. The server rolls back the
///   session's open transaction. Both need the `ALTER ANY CONNECTION` permission (a `sysadmin` or
///   `processadmin` member has it); without it the `KILL` fails, the connection is closed, and the
///   server ends the query when it next writes to it.
/// - `IgnoreQuery` waits for the statement to finish, rolls back an open transaction, and returns
///   the connection to the pool.
///
/// An error the server reports for a killed session (596) is [`Error::Cancelled`].
///
/// A row stream reads the result as the server sends it, so a consumer that stalls holds the
/// connection, and its locks, for as long.
///
/// Since v0.7.0.
#[derive(Clone, Debug)]
pub struct MssqlDriver {
    backends: Arc<Backends>,
}

#[derive(Debug)]
struct Backends {
    pool: Pool,
}

impl Backends {
    /// Runs `task` on the pool's runtime.
    fn spawn<T>(&self, task: impl Future<Output = T> + Send + 'static) -> JoinHandle<T>
    where
        T: Send + 'static,
    {
        self.pool.manager().handle().spawn(task)
    }
}

impl MssqlDriver {
    /// A builder for a driver that connects to `url` (`mssql://user:password@host:port/database`,
    /// or an ADO string). It sets the pool.
    ///
    /// Since v0.7.0.
    pub fn builder(url: &str) -> MssqlDriverBuilder {
        MssqlDriverBuilder::new(url)
    }

    /// Builds a pool for `url` with the builder's default settings. The pool opens connections
    /// on first use, so a wrong host or password fails the first query, not this call. A query
    /// waits at most five seconds for a free connection ([`Error::ConnectionBusy`]).
    ///
    /// Call it inside a tokio runtime.
    ///
    /// # Errors
    ///
    /// [`Error::Driver`] when the URL does not parse or no tokio runtime is running.
    ///
    /// Since v0.7.0.
    pub fn connect(url: &str) -> Result<Self> {
        Self::builder(url).build()
    }

    pub(crate) fn with_pool(pool: Pool) -> Self {
        Self {
            backends: Arc::new(Backends { pool }),
        }
    }
}

impl Driver for MssqlDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        Box::pin(async {
            let client = Manager::checkout(&self.backends.pool).await?;
            Ok(Box::new(MssqlConnection {
                spid: client.spid,
                client: Some(client),
                flight: None,
                backends: Arc::clone(&self.backends),
                in_transaction: false,
                ended: false,
                level_set: false,
                strategy: CancelStrategy::default(),
            }) as Box<dyn DatabaseConnection>)
        })
    }

    /// The pooled connection goes back to the pool when its value drops, which is also what a
    /// cancelled query does.
    fn release_connection(&self, connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        drop(connection);
        Box::pin(std::future::ready(Ok(())))
    }
}

/// What a task sends to the server.
enum Work {
    /// A compiled statement, through `sp_executesql`; `counts` says when its row count is reported.
    Statement {
        sql: String,
        params: Vec<Binding>,
        counts: Counts,
    },
    /// A batch whose answer is dropped: session settings, which `sp_executesql` would scope away.
    Batch(&'static str),
    Begin(TdsLevel),
    Commit,
    Rollback,
}

/// When a statement reports the rows it changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Counts {
    /// A write the builders compile.
    Write,
    /// A `select` or a schema statement.
    Never,
    /// Raw SQL: when it returns no columns, so a raw `select` does not report its rows as changes.
    NoColumns,
}

impl Counts {
    fn applies(self, has_columns: bool) -> bool {
        match self {
            Self::Write => true,
            Self::Never => false,
            Self::NoColumns => !has_columns,
        }
    }
}

/// A statement for the task, and whether a failure of it asks for a look at the transaction.
struct Job {
    work: Work,
    /// The statement runs in a transaction: after a server error, the task asks the server whether
    /// the transaction is still there.
    in_transaction: bool,
}

impl Job {
    fn compiled(query: &CompiledQuery, in_transaction: bool) -> Result<Self> {
        let params = query.parameters.iter().map(bind).collect::<Result<Vec<_>>>()?;
        Ok(Self {
            work: Work::Statement {
                sql: query.sql.clone(),
                params,
                counts: counts_of(query),
            },
            in_transaction,
        })
    }

    fn plain(work: Work) -> Self {
        Self {
            work,
            in_transaction: false,
        }
    }
}

fn counts_of(query: &CompiledQuery) -> Counts {
    match query.query {
        RootNode::Insert(_) | RootNode::Update(_) | RootNode::Delete(_) | RootNode::Merge(_) => Counts::Write,
        RootNode::Select(_)
        | RootNode::CreateTable(_)
        | RootNode::AlterTable(_)
        | RootNode::DropTable(_)
        | RootNode::CreateIndex(_)
        | RootNode::DropIndex(_) => Counts::Never,
        RootNode::Raw(_) => Counts::NoColumns,
    }
}

fn level(settings: &TransactionSettings) -> TdsLevel {
    match settings.isolation_level {
        Some(IsolationLevel::ReadUncommitted) => TdsLevel::ReadUncommitted,
        Some(IsolationLevel::ReadCommitted) | None => TdsLevel::ReadCommitted,
        Some(IsolationLevel::RepeatableRead) => TdsLevel::RepeatableRead,
        Some(IsolationLevel::Serializable) => TdsLevel::Serializable,
        Some(IsolationLevel::Snapshot) => TdsLevel::Snapshot,
    }
}

fn failure(message: &str) -> Error {
    Error::Driver(Arc::new(std::io::Error::other(message.to_owned())))
}

fn connection_gone() -> Error {
    failure("the connection was closed after an earlier failure, or is held by a cleanup task")
}

/// Where the transaction of a failed statement stands, read from the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Xact {
    /// Open and usable.
    Active,
    /// Open, but only a rollback can end it (`xact_state()` is -1).
    Doomed,
    /// The server ended it (a deadlock victim, a killed batch).
    Gone,
}

/// What a statement task hands back: the connection, unless it cannot be trusted (it failed in the
/// transport, so it was closed), the result, and where the transaction stands after a failure.
struct Finished {
    client: Option<Client>,
    outcome: Result<QueryResult>,
    xact: Xact,
}

/// A statement's failure before it is mapped: the transport's error decides whether the
/// connection survives.
enum Failure {
    Tds(TdsError),
    Kiseri(Error),
}

impl From<TdsError> for Failure {
    fn from(error: TdsError) -> Self {
        Self::Tds(error)
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::Kiseri(error)
    }
}

/// A pooled client in the hands of a task. The task is what makes the connection safe to reuse, so
/// a task that is dropped before it finishes (aborted, or on a runtime that shut down) closes the
/// connection instead of returning it to the pool.
struct Held(Option<Client>);

impl Held {
    fn new(client: Client) -> Self {
        Self(Some(client))
    }

    /// Lets the connection go back to the pool.
    fn release(mut self) {
        drop(self.0.take());
    }

    fn take(&mut self) -> Option<Client> {
        self.0.take()
    }
}

impl std::ops::Deref for Held {
    type Target = Session;

    fn deref(&self) -> &Session {
        // INVARIANT: the client is taken only by `release`, `take`, and `drop`, which end the value.
        self.0
            .as_deref()
            .expect("a held client is present until it is released")
    }
}

impl std::ops::DerefMut for Held {
    fn deref_mut(&mut self) -> &mut Session {
        // INVARIANT: as in `deref`.
        self.0
            .as_deref_mut()
            .expect("a held client is present until it is released")
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(client) = self.0.take() {
            discard(client);
        }
    }
}

/// Removes the client from the pool and closes it; the pool opens a fresh one when it needs one.
fn discard(client: Client) {
    drop(Object::take(client));
}

/// Ends a statement task: the connection goes back unless the transport failed under it, and after
/// a server error inside a transaction the server is asked whether the transaction survived.
async fn settle(mut held: Held, outcome: std::result::Result<QueryResult, Failure>, in_transaction: bool) -> Finished {
    let mut broken = matches!(&outcome, Err(Failure::Tds(error)) if is_fatal(error));
    let mut xact = Xact::Active;
    if in_transaction && !broken && matches!(&outcome, Err(Failure::Tds(TdsError::Server(_)))) {
        match transaction_state(&mut held).await {
            Ok(state) => xact = state,
            Err(_) => {
                // The probe failed too: nothing about the connection can be trusted.
                broken = true;
                xact = Xact::Gone;
            }
        }
    }
    let client = held.take();
    let client = if broken {
        if let Some(client) = client {
            discard(client);
        }
        None
    } else {
        client
    };
    Finished {
        client,
        xact,
        outcome: outcome.map_err(|failure| match failure {
            Failure::Tds(error) => map_error(error),
            Failure::Kiseri(error) => error,
        }),
    }
}

/// `xact_state()`: 1 open, -1 open and only a rollback can end it, 0 none.
async fn transaction_state(held: &mut Held) -> std::result::Result<Xact, TdsError> {
    let row = held.conn.simple_query("select xact_state()").await?.into_row().await?;
    Ok(match row.and_then(|row| row.get::<i16, _>(0)) {
        Some(1) => Xact::Active,
        Some(-1) => Xact::Doomed,
        _ => Xact::Gone,
    })
}

/// The task of one statement that returns all its rows.
async fn run(mut held: Held, job: Job) -> Finished {
    let in_transaction = job.in_transaction;
    let outcome = execute(&mut held, job.work).await;
    settle(held, outcome, in_transaction).await
}

async fn execute(session: &mut Session, work: Work) -> std::result::Result<QueryResult, Failure> {
    match work {
        Work::Statement { sql, params, counts } => collect(session, sql, params, counts).await,
        Work::Batch(sql) => {
            session.conn.simple_query(sql).await?.into_results().await?;
            Ok(QueryResult::default())
        }
        Work::Begin(level) => {
            session.conn.begin_transaction_with_isolation(level).await?;
            Ok(QueryResult::default())
        }
        Work::Commit => {
            session.conn.commit_transaction().await?;
            Ok(QueryResult::default())
        }
        Work::Rollback => {
            session.conn.rollback_transaction().await?;
            Ok(QueryResult::default())
        }
    }
}

/// `sp_executesql @stmt, @params, @P1, @P2, ..` as a stored procedure call, whose stream carries the
/// rows and the row counts.
async fn call<'a>(
    session: &'a mut Session,
    sql: String,
    params: Vec<Binding>,
) -> std::result::Result<tiberius::CommandStream<'a>, TdsError> {
    let declared = params
        .iter()
        .enumerate()
        .map(|(index, binding)| format!("@P{} {}", index + 1, binding.declared))
        .collect::<Vec<_>>()
        .join(",");
    let mut command = Command::new("sp_executesql");
    command.bind_param("@stmt", Cow::<str>::Owned(sql));
    // With `@params` present, SQL Server compiles the text in a mode that refuses `create trigger`,
    // so a statement without parameters is sent without it.
    if !declared.is_empty() {
        command.bind_param("@params", Cow::<str>::Owned(declared));
    }
    for (index, binding) in params.into_iter().enumerate() {
        command.bind_param(format!("@P{}", index + 1), binding.data);
    }
    command.exec(&mut session.conn).await
}

/// The next item of a result stream.
async fn next_item(
    stream: &mut Pin<&mut tiberius::CommandStream<'_>>,
) -> std::result::Result<Option<CommandItem>, TdsError> {
    poll_fn(|cx| stream.as_mut().poll_next(cx)).await.transpose()
}

fn column_names(columns: &[tiberius::Column]) -> Arc<[String]> {
    columns.iter().map(|column| column.name().to_owned()).collect()
}

async fn collect(
    session: &mut Session,
    sql: String,
    params: Vec<Binding>,
    counts_when: Counts,
) -> std::result::Result<QueryResult, Failure> {
    let stream = call(session, sql, params).await?;
    let mut stream = pin!(stream);
    let mut columns: Option<Arc<[String]>> = None;
    let mut rows = Vec::new();
    let mut counts = Vec::new();
    // A row that does not decode is the error, but the rest of the result is read first: the
    // connection must be at the end of the answer before anyone uses it again.
    let mut undecoded = None;
    while let Some(item) = next_item(&mut stream).await? {
        match item {
            CommandItem::Metadata(meta) if meta.result_index() == 0 => columns = Some(column_names(meta.columns())),
            CommandItem::Row(row) if row.result_index() == 0 && undecoded.is_none() => {
                let names = columns.get_or_insert_with(|| column_names(row.columns()));
                match decode_row(row, names) {
                    Ok(row) => rows.push(row),
                    Err(error) => undecoded = Some(error),
                }
            }
            CommandItem::RowsAffected(count) => counts.push(count),
            _ => {}
        }
    }
    if let Some(error) = undecoded {
        return Err(error.into());
    }
    Ok(QueryResult {
        rows,
        num_affected_rows: counts_when.applies(columns.is_some()).then(|| affected(&counts)),
        insert_id: None,
    })
}

/// The rows the statement itself changed: the count of its last `DONE`, since a trigger's statements
/// finish, and report theirs, before the statement that fired them.
fn affected(counts: &[u64]) -> u64 {
    counts.last().copied().unwrap_or(0)
}

type Chunks = mpsc::Sender<Result<QueryResult>>;

/// The task of one statement whose rows go to a stream in chunks. Errors travel down the channel
/// too; what the task returns is only the connection.
async fn run_stream(mut held: Held, job: Job, chunk_size: usize, chunks: Chunks) -> Finished {
    let in_transaction = job.in_transaction;
    let outcome = match job.work {
        Work::Statement { sql, params, counts } => {
            stream_rows(&mut held, sql, params, counts, chunk_size, &chunks).await
        }
        other => execute(&mut held, other).await.map(|_| ()),
    };
    let Finished { client, outcome, xact } =
        settle(held, outcome.map(|()| QueryResult::default()), in_transaction).await;
    if let Err(error) = outcome {
        let _ = chunks.send(Err(error)).await;
    }
    Finished {
        client,
        xact,
        outcome: Ok(QueryResult::default()),
    }
}

/// The task of a stream that was dropped before its end, which the statement after it awaits. If
/// that statement's own task is dropped first, this one is aborted, which closes its connection
/// instead of returning it in the middle of an answer.
struct Abandoned(JoinHandle<Finished>);

impl Drop for Abandoned {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Like `run_stream`, for a connection that a dropped stream still holds: it takes the connection
/// back from that stream's task, which reads the rest of its answer.
async fn run_stream_after(mut prior: Abandoned, job: Job, chunk_size: usize, chunks: Chunks) -> Finished {
    match (&mut prior.0).await {
        Ok(Finished {
            client: Some(client), ..
        }) => run_stream(Held::new(client), job, chunk_size, chunks).await,
        _ => {
            let _ = chunks.send(Err(connection_gone())).await;
            Finished {
                client: None,
                xact: Xact::Active,
                outcome: Ok(QueryResult::default()),
            }
        }
    }
}

async fn stream_rows(
    session: &mut Session,
    sql: String,
    params: Vec<Binding>,
    counts_when: Counts,
    chunk_size: usize,
    chunks: &Chunks,
) -> std::result::Result<(), Failure> {
    let stream = call(session, sql, params).await?;
    let mut stream = pin!(stream);
    let mut columns: Option<Arc<[String]>> = None;
    let mut rows = Vec::with_capacity(chunk_size.min(1024));
    let mut counts = Vec::new();
    // Cleared when the consumer is gone or a row failed to decode: the rest of the result is still
    // read, because the connection must be at the end of the answer to be reused.
    let mut sending = true;
    while let Some(item) = next_item(&mut stream).await? {
        match item {
            CommandItem::Metadata(meta) if meta.result_index() == 0 => columns = Some(column_names(meta.columns())),
            CommandItem::Row(row) if row.result_index() == 0 && sending => {
                let names = columns.get_or_insert_with(|| column_names(row.columns()));
                match decode_row(row, names) {
                    Ok(row) => rows.push(row),
                    Err(error) => {
                        sending = false;
                        let _ = chunks.send(Err(error)).await;
                        continue;
                    }
                }
                if rows.len() >= chunk_size {
                    let chunk = QueryResult {
                        rows: std::mem::take(&mut rows),
                        ..QueryResult::default()
                    };
                    sending = chunks.send(Ok(chunk)).await.is_ok();
                }
            }
            CommandItem::RowsAffected(count) => counts.push(count),
            _ => {}
        }
    }
    // The last rows and the count go in one chunk, so a write that returns a row is one chunk.
    let num_affected_rows = counts_when.applies(columns.is_some()).then(|| affected(&counts));
    if sending && (!rows.is_empty() || num_affected_rows.is_some()) {
        let last = QueryResult {
            rows,
            num_affected_rows,
            ..QueryResult::default()
        };
        let _ = chunks.send(Ok(last)).await;
    }
    Ok(())
}

struct MssqlConnection {
    /// The session id on the server, which a `KILL` names.
    spid: u16,
    /// `None` while a statement task or a cleanup task owns the pooled client.
    client: Option<Client>,
    /// The task of the statement that is running, until its answer is taken.
    flight: Option<JoinHandle<Finished>>,
    backends: Arc<Backends>,
    /// A transaction was started and no commit or rollback has completed since, so the server still
    /// has it open.
    in_transaction: bool,
    /// The server ended the transaction on its own, or only a rollback can.
    ended: bool,
    /// The session's isolation level is not the default, so it is put back when the transaction ends.
    level_set: bool,
    /// What a cleanup does with a statement that is still running, when the connection is dropped
    /// without `abort_query`.
    strategy: CancelStrategy,
}

impl MssqlConnection {
    /// Runs `job` on a task that owns the connection, and waits for its answer. If this future is
    /// dropped, the task keeps running and `flight` keeps its handle for the cleanup.
    async fn run_job(&mut self, job: Job) -> Result<QueryResult> {
        self.settle_flight().await;
        let client = self.client.take().ok_or_else(connection_gone)?;
        let task = self.backends.spawn(run(Held::new(client), job));
        let joined = self.flight.insert(task).await;
        self.flight = None;
        self.accept(joined)
    }

    /// Waits for the task of a stream that was dropped or abandoned before its end, and takes the
    /// connection back from it, so the next statement can use it. The task reads the rest of its
    /// answer (its consumer is gone), so the wait is as long as that read, or as the statement if it
    /// had not returned a row yet; a caller that cannot wait hands the connection to `abort_query`.
    async fn settle_flight(&mut self) {
        if self.client.is_some() {
            return;
        }
        if let Some(flight) = self.flight.as_mut() {
            let joined = flight.await;
            self.flight = None;
            if let Ok(finished) = joined {
                self.client = finished.client;
            }
        }
    }

    /// Takes the connection back from a finished task.
    fn accept(&mut self, joined: std::result::Result<Finished, JoinError>) -> Result<QueryResult> {
        match joined {
            Ok(finished) => {
                self.client = finished.client;
                self.note(finished.xact);
                finished.outcome
            }
            Err(_) => Err(failure("the task that ran the statement failed")),
        }
    }

    /// Records where the server left the transaction after a failed statement.
    fn note(&mut self, xact: Xact) {
        if !self.in_transaction {
            return;
        }
        match xact {
            Xact::Active => {}
            Xact::Doomed => self.ended = true,
            Xact::Gone => {
                self.ended = true;
                self.in_transaction = false;
            }
        }
    }

    /// Puts the session back on the default isolation level once its transaction is over. When the
    /// statement fails the connection is closed, because it would serve the next caller at a level
    /// nobody asked it for.
    async fn reset_level(&mut self) {
        if !self.level_set {
            return;
        }
        self.level_set = false;
        if self.run_job(Job::plain(Work::Batch(RESET_LEVEL))).await.is_err()
            && let Some(client) = self.client.take()
        {
            discard(client);
        }
    }

    /// Hands what a dropped or abandoned statement left behind to a task that makes the connection
    /// safe: it stops the statement as `strategy` says, waits for the connection, and rolls back
    /// what is open.
    fn start_cleanup(&mut self, strategy: CancelStrategy) {
        let flight = self.flight.take();
        let client = self.client.take();
        if flight.is_none() && !self.in_transaction && !self.ended && !self.level_set {
            // Idle and outside a transaction: the connection is as the pool left it.
            return drop(client);
        }
        let open = std::mem::take(&mut self.in_transaction);
        let leftover = if std::mem::take(&mut self.ended) {
            Leftover::Ended
        } else if open {
            Leftover::Open
        } else {
            Leftover::None
        };
        let level_set = std::mem::take(&mut self.level_set);
        let backends = Arc::clone(&self.backends);
        let spid = self.spid;
        let abort = flight.as_ref().map(JoinHandle::abort_handle);
        let client = client.map(Held::new);
        let cleanup_backends = Arc::clone(&backends);
        backends.spawn(async move {
            let cleanup = cleanup(cleanup_backends, flight, client, spid, strategy, leftover, level_set);
            if timeout(CLEANUP_DEADLINE, cleanup).await.is_err()
                && let Some(abort) = abort
            {
                // Dropping the statement task closes its connection, so it cannot return to the
                // pool in the middle of an answer.
                abort.abort();
            }
        });
    }
}

/// What a dropped connection's transaction left on the server.
#[derive(Clone, Copy)]
enum Leftover {
    None,
    /// Open: a rollback ends it.
    Open,
    /// Ended by the server, which may have left session state the caller never saw settle.
    Ended,
}

/// Stops the statement still running on a connection as `strategy` says, then rolls back what the
/// connection has open, puts its isolation level back, and returns it.
async fn cleanup(
    backends: Arc<Backends>,
    flight: Option<JoinHandle<Finished>>,
    mut client: Option<Held>,
    spid: u16,
    strategy: CancelStrategy,
    leftover: Leftover,
    level_set: bool,
) {
    if let Some(mut flight) = flight {
        let finished = match strategy {
            CancelStrategy::IgnoreQuery => (&mut flight).await.ok(),
            CancelStrategy::CancelQuery | CancelStrategy::KillSession => {
                kill(&backends, spid).await;
                // The connection is not trusted any more: closing it ends the statement, and the
                // session's own transaction went with the `KILL`.
                flight.abort();
                // A statement that had already ended still holds its connection in its result,
                // and the `KILL` ended that session too: close it, so the pool does not take a
                // dead connection back.
                if let Ok(Finished {
                    client: Some(client), ..
                }) = flight.await
                {
                    discard(client);
                }
                None
            }
        };
        client = finished.and_then(|finished| finished.client).map(Held::new);
    }
    let Some(mut held) = client else { return };
    // A transaction the server ended (a deadlock victim, a batch it aborted) leaves a session whose
    // state the caller never saw settle: a migrator's session lock, say, would go back to the pool
    // with it. Closing the connection frees all of that.
    let rolled_back = match leftover {
        Leftover::Ended => false,
        Leftover::Open => held.conn.rollback_transaction().await.is_ok(),
        Leftover::None => true,
    };
    if !rolled_back {
        return drop(held);
    }
    if level_set && held.conn.simple_query(RESET_LEVEL).await.and(Ok(())).is_err() {
        return drop(held);
    }
    held.release();
}

/// Runs `KILL <spid>` on a connection of its own, which has to log in because the pool's
/// connections may all be busy. True when the server accepted it.
async fn kill(backends: &Backends, spid: u16) -> bool {
    let manager = backends.pool.manager();
    let Ok(mut control) = manager.open_detached().await else {
        return false;
    };
    let sent = timeout(manager.connect_timeout(), async {
        control
            .conn
            .simple_query(format!("kill {spid}"))
            .await?
            .into_results()
            .await
    })
    .await;
    matches!(sent, Ok(Ok(_)))
}

impl Drop for MssqlConnection {
    fn drop(&mut self) {
        self.start_cleanup(self.strategy);
    }
}

impl DatabaseConnection for MssqlConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        Box::pin(async move {
            let job = Job::compiled(query, self.in_transaction)?;
            self.run_job(job).await
        })
    }

    fn stream_query<'a>(
        &'a mut self,
        query: &'a CompiledQuery,
        chunk_size: usize,
    ) -> BoxStream<'a, Result<QueryResult>> {
        let job = match Job::compiled(query, self.in_transaction) {
            Ok(job) => job,
            Err(error) => return Box::pin(Failed(Some(error))),
        };
        let (sender, receiver) = mpsc::channel(1);
        let chunk_size = chunk_size.max(1);
        let task = match (self.client.take(), self.flight.take()) {
            (Some(client), _) => self
                .backends
                .spawn(run_stream(Held::new(client), job, chunk_size, sender)),
            // The stream before this one was dropped: the new task waits for it to end first.
            (None, Some(prior)) => self
                .backends
                .spawn(run_stream_after(Abandoned(prior), job, chunk_size, sender)),
            (None, None) => return Box::pin(Failed(Some(connection_gone()))),
        };
        self.flight = Some(task);
        Box::pin(RowStream {
            connection: self,
            chunks: receiver,
        })
    }

    fn begin_transaction(&mut self, settings: TransactionSettings) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let level = level(&settings);
            // Marked before the statement is sent: a future dropped half-way still gets a rollback.
            self.in_transaction = true;
            self.ended = false;
            self.level_set = level != DEFAULT_LEVEL;
            let begun = self.run_job(Job::plain(Work::Begin(level))).await;
            if begun.is_err() {
                self.in_transaction = false;
                self.reset_level().await;
            }
            begun.map(drop)
        })
    }

    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            self.run_job(Job::plain(Work::Commit)).await?;
            self.in_transaction = false;
            self.reset_level().await;
            Ok(())
        })
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            // A transaction the server ended has nothing to roll back, and asking would be an error.
            let result = if self.in_transaction {
                self.run_job(Job::plain(Work::Rollback)).await.map(drop)
            } else {
                Ok(())
            };
            self.in_transaction = false;
            self.reset_level().await;
            result
        })
    }

    fn before_query(&mut self, strategy: CancelStrategy) -> BoxFuture<'_, Result<()>> {
        self.strategy = strategy;
        Box::pin(std::future::ready(Ok(())))
    }

    fn abort_query(mut self: Box<Self>, strategy: CancelStrategy) {
        self.start_cleanup(strategy);
    }

    fn transaction_ended(&self) -> bool {
        self.ended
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

/// The chunks a statement task sends. When they end, the stream takes the connection back from the
/// task; a stream that is dropped first leaves the task in `flight` for `abort_query`.
struct RowStream<'a> {
    connection: &'a mut MssqlConnection,
    chunks: mpsc::Receiver<Result<QueryResult>>,
}

impl Stream for RowStream<'_> {
    type Item = Result<QueryResult>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = &mut *self;
        match this.chunks.poll_recv(cx) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(Some(chunk)) => Poll::Ready(Some(chunk)),
            Poll::Ready(None) => {
                let Some(flight) = this.connection.flight.as_mut() else {
                    return Poll::Ready(None);
                };
                match Pin::new(flight).poll(cx) {
                    Poll::Pending => Poll::Pending,
                    Poll::Ready(joined) => {
                        this.connection.flight = None;
                        match joined {
                            Ok(finished) => {
                                this.connection.client = finished.client;
                                this.connection.note(finished.xact);
                                Poll::Ready(None)
                            }
                            Err(_) => Poll::Ready(Some(Err(failure("the task that ran the statement failed")))),
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_isolation_level_maps_one_to_one_and_the_default_is_read_committed() {
        let level_of = |level| {
            let mut settings = TransactionSettings::default();
            settings.isolation_level = level;
            super::level(&settings)
        };
        assert_eq!(level_of(None), TdsLevel::ReadCommitted);
        assert_eq!(level_of(Some(IsolationLevel::ReadUncommitted)), TdsLevel::ReadUncommitted);
        assert_eq!(level_of(Some(IsolationLevel::ReadCommitted)), TdsLevel::ReadCommitted);
        assert_eq!(level_of(Some(IsolationLevel::RepeatableRead)), TdsLevel::RepeatableRead);
        assert_eq!(level_of(Some(IsolationLevel::Serializable)), TdsLevel::Serializable);
        assert_eq!(level_of(Some(IsolationLevel::Snapshot)), TdsLevel::Snapshot);
    }

    #[test]
    fn a_compiled_query_binds_its_parameters() {
        let db = kiseri::Kiseri::new(crate::MssqlDialect::compile_only());
        let query = db
            .select_from("wizard")
            .select_all()
            .and_where("name", "=", "Luna")
            .and_where("house_id", "=", 3)
            .compile()
            .unwrap();
        let Work::Statement { sql, params, counts } = Job::compiled(&query, false).unwrap().work else {
            panic!("not a statement");
        };
        assert_eq!(sql, "select * from [wizard] where [name] = @P1 and [house_id] = @P2");
        assert_eq!(
            params.iter().map(|p| p.declared).collect::<Vec<_>>(),
            ["nvarchar(4000)", "bigint"]
        );
        assert_eq!(counts, Counts::Never);
    }

    #[test]
    fn the_count_of_a_write_is_the_last_done_count() {
        assert_eq!(affected(&[3, 1]), 1);
        assert_eq!(affected(&[]), 0);
    }
}
