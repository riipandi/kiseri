//! The driver, its connections, and the row stream.
//!
//! `mysql_async` is not cancel-safe: a query future dropped half-way leaves the connection one
//! answer behind, and its next command reads the wrong packet. So no statement runs on the caller's
//! task. Each runs on a task of the pool's runtime that owns the pooled connection (a [`Held`]) and
//! hands it back with the answer; the caller only waits for that task. A caller that goes away
//! leaves the task running, and the cleanup that follows (`cancel`) decides what happens to the
//! statement and whether the connection returns to the pool.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use deadpool::managed::Object;
use futures_core::Stream;
use kiseri::driver::{
    AccessMode, BoxFuture, BoxStream, CancelStrategy, DatabaseConnection, Driver, IsolationLevel, QueryResult,
    TransactionSettings,
};
use kiseri::{CompiledQuery, Error, Result};
use mysql_async::prelude::Queryable;
use mysql_async::{BinaryProtocol, Conn, Error as MyError, Params, Value as MyValue};
use tokio::sync::mpsc;
use tokio::task::{JoinError, JoinHandle};
use tokio::time::timeout;

use crate::bind::bind;
use crate::builder::MysqlDriverBuilder;
use crate::decode::decode_row;
use crate::dialect::Flavor;
use crate::error::{is_deadlock, map_error, multiple_statements};
use crate::pool::{Client, Manager, Pool};

/// How long a cleanup task (a rollback, a cancel) may run before its connection is closed instead
/// of returned to the pool.
#[cfg(not(test))]
const CLEANUP_DEADLINE: Duration = Duration::from_secs(30);
#[cfg(test)]
const CLEANUP_DEADLINE: Duration = Duration::from_millis(500);

/// A MySQL driver: a pool of `mysql_async` connections.
///
/// Pass it to [`MysqlDialect::new`](crate::MysqlDialect::new). It runs on tokio (`mysql_async`
/// panics on any other executor) and takes the runtime from the one it is built in: build it inside
/// a tokio runtime, and use it on that runtime. A clone shares the pool.
///
/// Every connection runs the same session setup when it opens and again after it is reset: the
/// character set is `utf8mb4`, `time_zone` is `+00:00`, and `NO_BACKSLASH_ESCAPES` is taken out of
/// `sql_mode` (the compiler writes a text literal with `\` doubled, which that mode would read as
/// two backslashes). An `update` reports the rows it matched, not only the rows it changed
/// (`CLIENT_FOUND_ROWS`), as the other drivers do. A connection always goes to the host the
/// connection string names, never to a Unix socket the server announces.
///
/// A query runs on the server's binary protocol, so a statement MySQL cannot prepare (such as
/// `lock tables`) is an error from the server; `begin`, `commit`, `rollback`, `savepoint`, and
/// `release savepoint` go over the text protocol, which is how MySQL takes them. A text sent that
/// way must be exactly one of those control statements: a second statement after `;` is refused
/// before anything reaches the server. `insert_id` is the
/// auto-increment value of the *first* row an `insert` wrote, also for a multi-row insert (MySQL
/// reports the first, not the last).
///
/// A connection dropped inside a transaction goes to a task that resets it (which rolls back, and
/// frees its `get_lock` locks and temporary tables) before the pool hands it out again. When a
/// query's future or stream is dropped mid-flight, the cancel strategy decides:
///
/// - `CancelQuery` runs `KILL QUERY` for the connection's thread from another connection (the
///   pool's, or one of its own when the pool is full). The statement ends with an error, the
///   connection is reset, and it goes back to the pool. When the `KILL` cannot be sent, the
///   connection is closed instead.
/// - `KillSession` runs `KILL` and closes the connection.
/// - `IgnoreQuery` waits for the statement to finish before the connection is reset and goes back
///   to the pool.
///
/// An error the server reports for an interrupted query (1317, whoever asked for it) is
/// [`Error::Cancelled`].
///
/// The driver connects to MySQL and to [`MariaDB`](https://mariadb.org) alike: the two speak one
/// protocol, and a `mariadb://` URL is read as `mysql://`. Which one the server is decides the
/// dialect to pass it to: [`MysqlDialect`](crate::MysqlDialect) or
/// [`MariadbDialect`](crate::MariadbDialect), or [`connect`](crate::connect) to have the flavor
/// read from the server. A dialect that does not match the server makes the driver log a `tracing`
/// warning, once, and nothing else.
///
/// A row stream reads the result as the server sends it, so a consumer that stalls longer than the
/// server's `net_write_timeout` (60 seconds by default) between two chunks loses the connection.
///
/// Since v0.3.0.
#[derive(Clone, Debug)]
pub struct MysqlDriver {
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

impl MysqlDriver {
    /// A builder for a driver that connects to `url`
    /// (`mysql://user:password@host:port/database`). It sets the pool and the statement cache.
    ///
    /// Since v0.3.0.
    pub fn builder(url: &str) -> MysqlDriverBuilder {
        MysqlDriverBuilder::new(url)
    }

    /// Builds a pool for `url` with the builder's default settings. The pool opens connections
    /// on first use, so a wrong host or password fails the first query, not this call. A query
    /// waits at most five seconds for a free connection ([`Error::ConnectionBusy`]).
    ///
    /// Call it inside a tokio runtime. The connection is not encrypted unless the crate's `tls`
    /// feature is on and the URL says `require_ssl=true`, so every query and result crosses the
    /// network in the clear; use it on a local or otherwise trusted network.
    ///
    /// # Errors
    ///
    /// [`Error::Driver`] when the URL does not parse or no tokio runtime is running.
    ///
    /// Since v0.3.0.
    pub fn connect(url: &str) -> Result<Self> {
        Self::builder(url).build()
    }

    /// Tells the pool which flavor the dialect built on this driver was picked for, so a server of
    /// the other flavor is logged.
    pub(crate) fn expect_flavor(&self, flavor: Flavor) {
        self.backends.pool.manager().expect_flavor(flavor);
    }

    /// The flavor of the server, read from the first connection (one is opened when none has been).
    pub(crate) async fn detect_flavor(&self) -> Result<Flavor> {
        let pool = &self.backends.pool;
        if let Some(flavor) = pool.manager().server_flavor() {
            return Ok(flavor);
        }
        // The connection goes straight back to the pool, unused.
        drop(Manager::checkout(pool).await?);
        pool.manager()
            .server_flavor()
            .ok_or_else(|| failure("the server did not report its version"))
    }

    pub(crate) fn with_pool(pool: Pool) -> Self {
        Self {
            backends: Arc::new(Backends { pool }),
        }
    }
}

impl Driver for MysqlDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        Box::pin(async {
            let client = Manager::checkout(&self.backends.pool).await?;
            Ok(Box::new(MysqlConnection {
                id: client.id(),
                client: Some(client),
                flight: None,
                backends: Arc::clone(&self.backends),
                in_transaction: false,
                ended: false,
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

/// A statement for the task: its SQL, its parameters, and the protocol it goes over.
struct Job {
    sql: String,
    params: Vec<MyValue>,
    text: bool,
}

impl Job {
    fn compiled(query: &CompiledQuery) -> Result<Self> {
        let params = query.parameters.iter().map(bind).collect::<Result<Vec<_>>>()?;
        let text = params.is_empty() && needs_text_protocol(&query.sql);
        let sql = if text {
            mysql_savepoint(&query.sql)
        } else {
            query.sql.clone()
        };
        // The text protocol accepts more than one statement; a compiled caller statement may not.
        if text && !one_control_statement(&sql) {
            return Err(multiple_statements());
        }
        Ok(Self { sql, text, params })
    }

    fn text(sql: impl Into<String>) -> Self {
        Self {
            sql: sql.into(),
            params: Vec::new(),
            text: true,
        }
    }
}

/// Whether MySQL refuses `sql` as a prepared statement (error 1295) and takes it as text only:
/// transaction control, savepoints, and table locks.
fn needs_text_protocol(sql: &str) -> bool {
    let word: String = sql
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect::<String>()
        .to_ascii_lowercase();
    matches!(
        word.as_str(),
        "begin" | "start" | "commit" | "rollback" | "savepoint" | "release" | "lock" | "unlock"
    )
}

/// Whether `sql` is exactly one allowed control statement: a first word `needs_text_protocol`
/// already names, and nothing after it but whitespace, comments, and trailing semicolons.
fn one_control_statement(sql: &str) -> bool {
    needs_text_protocol(sql) && !has_second_statement(sql)
}

/// Whether `sql` holds anything but whitespace, comments, and `;` after its first statement.
///
/// Quoted strings, quoted identifiers, and comments are skipped so a `;` inside them is not a
/// separator. A `--` comment starts only when the second dash is followed by whitespace, a
/// control character, or the end of the text, matching MySQL. `/*! ... */` and `/*M! ... */` are
/// executable, so their interior is scanned as SQL: a second statement hidden there would
/// otherwise run. A backslash does not escape a quote: treating `\'` as the end of a string can
/// refuse a text the server would accept, and never hides a `;` the server would treat as a
/// separator.
fn has_second_statement(sql: &str) -> bool {
    let bytes = sql.as_bytes();
    let mut done = false;
    let mut executable = false;
    let mut i = 0;
    while i < bytes.len() {
        if executable && bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
            executable = false;
            i += 2;
            continue;
        }
        let byte = bytes[i];
        match byte {
            b'#' => {
                i = line_comment_end(bytes, i + 1);
                continue;
            }
            b'-' if dash_comment(bytes, i) => {
                i = line_comment_end(bytes, i + 2);
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                if executable_comment(bytes, i) {
                    executable = true;
                    i += if bytes.get(i + 2) == Some(&b'!') { 3 } else { 4 };
                    continue;
                }
                i = sql[i + 2..].find("*/").map_or(bytes.len(), |end| i + 2 + end + 2);
                continue;
            }
            b';' => done = true,
            b'\'' | b'"' | b'`' => {
                i = skip_quoted(bytes, i, byte);
                if done {
                    return true;
                }
                continue;
            }
            b if b.is_ascii_whitespace() => {}
            _ => {
                if done {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

/// Whether `--` at `i` starts a MySQL comment: the second dash is followed by whitespace, a
/// control character, or the end of the text.
fn dash_comment(bytes: &[u8], i: usize) -> bool {
    bytes.get(i + 1) == Some(&b'-')
        && bytes
            .get(i + 2)
            .is_none_or(|byte| byte.is_ascii_whitespace() || *byte < 0x20 || *byte == 0x7f)
}

/// Whether `/*` at `i` opens an executable comment: `/*!` or `/*M!` (`/*m!` is a plain comment).
fn executable_comment(bytes: &[u8], i: usize) -> bool {
    bytes.get(i + 2) == Some(&b'!') || (bytes.get(i + 2) == Some(&b'M') && bytes.get(i + 3) == Some(&b'!'))
}

/// The index of the `\n` that ends a line comment, or the end of the text. A lone `\r` does not
/// end the comment: the servers keep reading it as comment text.
fn line_comment_end(bytes: &[u8], from: usize) -> usize {
    bytes[from..]
        .iter()
        .position(|&b| b == b'\n')
        .map_or(bytes.len(), |at| from + at)
}

/// The index after the quoted run that starts at `start`; a doubled quote inside stays in the run.
fn skip_quoted(bytes: &[u8], start: usize, quote: u8) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == quote {
            if bytes.get(i + 1) == Some(&quote) {
                i += 2;
                continue;
            }
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

/// `release savepoint name` for `release name`: MySQL takes the keyword only in the long form, and
/// the transaction's own `release` command is written for databases that take both.
fn mysql_savepoint(sql: &str) -> String {
    let trimmed = sql.trim_start();
    match trimmed.get(..8) {
        Some(word) if word.eq_ignore_ascii_case("release ") => {
            let rest = trimmed[8..].trim_start();
            let long = rest
                .get(..9)
                .is_some_and(|keyword| keyword.eq_ignore_ascii_case("savepoint"))
                && rest[9..].starts_with(char::is_whitespace);
            if long {
                sql.to_owned()
            } else {
                format!("release savepoint {rest}")
            }
        }
        _ => sql.to_owned(),
    }
}

/// The statement that sets the next transaction's isolation level and access mode, or none when
/// both are the server's default.
fn transaction_setup(settings: &TransactionSettings) -> Result<Option<String>> {
    let mut parts = Vec::new();
    match settings.isolation_level {
        Some(IsolationLevel::Snapshot) => {
            return Err(failure("MySQL has no `snapshot` isolation level"));
        }
        Some(level) => parts.push(format!("isolation level {level}")),
        None => {}
    }
    if let Some(mode) = settings.access_mode {
        parts.push(match mode {
            AccessMode::ReadOnly => "read only".to_owned(),
            AccessMode::ReadWrite => "read write".to_owned(),
        });
    }
    Ok((!parts.is_empty()).then(|| format!("set transaction {}", parts.join(", "))))
}

fn failure(message: &str) -> Error {
    Error::Driver(Arc::new(std::io::Error::other(message.to_owned())))
}

fn connection_gone() -> Error {
    failure("the connection was closed after an earlier failure, or is held by a cleanup task")
}

/// What a statement task hands back: the connection, unless it cannot be trusted (it failed in the
/// transport, so it was closed), and the result.
struct Finished {
    client: Option<Client>,
    outcome: Result<QueryResult>,
}

/// A statement's failure before it is mapped: the transport's error decides whether the
/// connection survives.
enum Failure {
    Mysql(MyError),
    Kiseri(Error),
}

impl From<MyError> for Failure {
    fn from(error: MyError) -> Self {
        Self::Mysql(error)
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
    type Target = Conn;

    fn deref(&self) -> &Conn {
        // INVARIANT: the client is taken only by `release`, `take`, and `drop`, which end the value.
        self.0
            .as_deref()
            .expect("a held client is present until it is released")
    }
}

impl std::ops::DerefMut for Held {
    fn deref_mut(&mut self) -> &mut Conn {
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

/// Ends a statement task: the connection goes back unless the transport failed under it.
fn settle(mut held: Held, outcome: std::result::Result<QueryResult, Failure>) -> Finished {
    let broken = matches!(&outcome, Err(Failure::Mysql(error)) if error.is_fatal());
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
        outcome: outcome.map_err(|failure| match failure {
            Failure::Mysql(error) => map_error(error),
            Failure::Kiseri(error) => error,
        }),
    }
}

/// The task of one statement that returns all its rows.
async fn run(mut held: Held, job: Job) -> Finished {
    let outcome = collect(&mut held, job).await;
    settle(held, outcome)
}

async fn collect(conn: &mut Conn, job: Job) -> std::result::Result<QueryResult, Failure> {
    if job.text {
        conn.query_drop(job.sql).await?;
        return Ok(QueryResult {
            rows: Vec::new(),
            num_affected_rows: Some(conn.affected_rows()),
            insert_id: None,
        });
    }
    let mut result = conn.exec_iter(job.sql, Params::Positional(job.params)).await?;
    let columns = column_names(result.columns_ref());
    let mut rows = Vec::new();
    // A row that does not decode is the error, but the rest of the result is read first: the
    // connection must be at the end of the answer before anyone uses it again.
    let mut undecoded = None;
    // `next` is hidden from the docs but public; it is what the crate's own `reduce` and `stream` call.
    while let Some(row) = result.next().await? {
        if undecoded.is_none() {
            match decode_row(row, &columns) {
                Ok(row) => rows.push(row),
                Err(error) => undecoded = Some(error),
            }
        }
    }
    if let Some(error) = undecoded {
        return Err(error.into());
    }
    Ok(counts(&result, columns.is_empty(), rows))
}

/// A statement that returns no columns reports the rows it changed and its auto-increment value; a
/// `select` reports neither.
fn counts(
    result: &mysql_async::QueryResult<'_, '_, BinaryProtocol>,
    writes: bool,
    rows: Vec<kiseri::Row>,
) -> QueryResult {
    QueryResult {
        rows,
        num_affected_rows: writes.then(|| result.affected_rows()),
        insert_id: result
            .last_insert_id()
            .filter(|_| writes)
            .and_then(|id| i64::try_from(id).ok()),
    }
}

fn column_names(columns: &[mysql_async::Column]) -> Arc<[String]> {
    columns.iter().map(|col| col.name_str().into_owned()).collect()
}

type Chunks = mpsc::Sender<Result<QueryResult>>;

/// The task of one statement whose rows go to a stream in chunks. Errors travel down the channel
/// too; what the task returns is only the connection.
async fn run_stream(mut held: Held, job: Job, chunk_size: usize, chunks: Chunks) -> Finished {
    let outcome = stream_rows(&mut held, job, chunk_size, &chunks).await;
    let Finished { client, outcome } = settle(held, outcome.map(|()| QueryResult::default()));
    if let Err(error) = outcome {
        let _ = chunks.send(Err(error)).await;
    }
    Finished {
        client,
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
                outcome: Ok(QueryResult::default()),
            }
        }
    }
}

async fn stream_rows(
    conn: &mut Conn,
    job: Job,
    chunk_size: usize,
    chunks: &Chunks,
) -> std::result::Result<(), Failure> {
    if job.text {
        conn.query_drop(job.sql).await?;
        let result = QueryResult {
            num_affected_rows: Some(conn.affected_rows()),
            ..QueryResult::default()
        };
        let _ = chunks.send(Ok(result)).await;
        return Ok(());
    }
    let mut result = conn.exec_iter(job.sql, Params::Positional(job.params)).await?;
    let columns = column_names(result.columns_ref());
    if columns.is_empty() {
        let written = counts(&result, true, Vec::new());
        while result.next().await?.is_some() {}
        let _ = chunks.send(Ok(written)).await;
        return Ok(());
    }
    let mut rows = Vec::with_capacity(chunk_size.min(1024));
    // Cleared when the consumer is gone or a row failed to decode: the rest of the result is still
    // read, because the connection must be at the end of the answer to be reused.
    let mut sending = true;
    while let Some(row) = result.next().await? {
        if !sending {
            continue;
        }
        match decode_row(row, &columns) {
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
    if sending && !rows.is_empty() {
        let chunk = QueryResult {
            rows,
            ..QueryResult::default()
        };
        let _ = chunks.send(Ok(chunk)).await;
    }
    Ok(())
}

struct MysqlConnection {
    /// The connection's thread id on the server, which a `KILL` names.
    id: u32,
    /// `None` while a statement task or a cleanup task owns the pooled client.
    client: Option<Client>,
    /// The task of the statement that is running, until its answer is taken.
    flight: Option<JoinHandle<Finished>>,
    backends: Arc<Backends>,
    /// A transaction was started and no commit or rollback has completed since.
    in_transaction: bool,
    /// The server rolled the transaction back on its own (a deadlock).
    ended: bool,
    /// What a cleanup does with a statement that is still running, when the connection is dropped
    /// without `abort_query`.
    strategy: CancelStrategy,
}

impl MysqlConnection {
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
                if let Err(error) = &finished.outcome {
                    self.note(error);
                }
                finished.outcome
            }
            Err(_) => Err(failure("the task that ran the statement failed")),
        }
    }

    /// Records a failure that tells more than the error: a deadlock ends the transaction on the server.
    fn note(&mut self, error: &Error) {
        if self.in_transaction && is_deadlock(error) {
            self.ended = true;
        }
    }

    /// Hands what a dropped or abandoned statement left behind to a task that makes the connection
    /// safe: it stops the statement as `strategy` says, waits for the connection, and resets it.
    fn start_cleanup(&mut self, strategy: CancelStrategy) {
        let flight = self.flight.take();
        let client = self.client.take();
        if flight.is_none() && !self.in_transaction {
            // Idle and outside a transaction: the connection is as the pool left it.
            return drop(client);
        }
        self.in_transaction = false;
        let backends = Arc::clone(&self.backends);
        let id = self.id;
        let abort = flight.as_ref().map(JoinHandle::abort_handle);
        let client = client.map(Held::new);
        let cleanup_backends = Arc::clone(&backends);
        backends.spawn(async move {
            let cleanup = cleanup(cleanup_backends, flight, client, id, strategy);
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

/// Stops the statement still running on a connection as `strategy` says, then resets and returns
/// the connection.
async fn cleanup(
    backends: Arc<Backends>,
    flight: Option<JoinHandle<Finished>>,
    mut client: Option<Held>,
    id: u32,
    strategy: CancelStrategy,
) {
    if let Some(mut flight) = flight {
        let finished = match strategy {
            CancelStrategy::IgnoreQuery => (&mut flight).await.ok(),
            CancelStrategy::CancelQuery if signal(&backends, id, false).await => (&mut flight).await.ok(),
            CancelStrategy::CancelQuery | CancelStrategy::KillSession => {
                if strategy == CancelStrategy::KillSession {
                    signal(&backends, id, true).await;
                }
                // The connection is not trusted any more: closing it ends the statement.
                flight.abort();
                None
            }
        };
        client = finished.and_then(|finished| finished.client).map(Held::new);
    }
    if let Some(mut held) = client {
        // `COM_RESET_CONNECTION` ends the transaction, drops locks, temporary tables, user
        // variables, and prepared statements, and the setup runs again.
        match held.reset().await {
            Ok(true) => held.release(),
            // A server too old to reset, or a connection that failed: closed, by `Held`.
            _ => drop(held),
        }
    }
}

/// Runs `KILL QUERY id` (or `KILL id`) on a connection other than the one it names. True when the
/// server accepted it, which is also when the thread's statement has been told to stop.
async fn signal(backends: &Backends, id: u32, connection: bool) -> bool {
    let sql = if connection {
        format!("kill {id}")
    } else {
        format!("kill query {id}")
    };
    let pool = &backends.pool;
    let status = pool.status();
    // A connection of the pool, when it has one to spare without waiting.
    if (status.available > 0 || status.size < status.max_size)
        && let Ok(client) = Manager::checkout(pool).await
    {
        // Held, so a cleanup that runs out of time closes this connection too, mid-statement.
        let mut control = Held::new(client);
        let sent = control.query_drop(&sql).await.is_ok();
        control.release();
        return sent;
    }
    // The pool is full: a connection of its own.
    let manager = pool.manager();
    let Ok(mut control) = manager.open_detached().await else {
        return false;
    };
    let sent = matches!(timeout(manager.connect_timeout(), control.query_drop(&sql)).await, Ok(Ok(())));
    let _ = control.disconnect().await;
    sent
}

impl Drop for MysqlConnection {
    fn drop(&mut self) {
        self.start_cleanup(self.strategy);
    }
}

impl DatabaseConnection for MysqlConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        Box::pin(async move {
            let job = Job::compiled(query)?;
            self.run_job(job).await
        })
    }

    fn stream_query<'a>(
        &'a mut self,
        query: &'a CompiledQuery,
        chunk_size: usize,
    ) -> BoxStream<'a, Result<QueryResult>> {
        let job = match Job::compiled(query) {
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
            let setup = transaction_setup(&settings)?;
            // Marked before the statement is sent: a future dropped half-way still gets a reset.
            self.in_transaction = true;
            self.ended = false;
            if let Some(setup) = setup {
                self.run_job(Job::text(setup)).await?;
            }
            self.run_job(Job::text("begin")).await.map(drop)
        })
    }

    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            self.run_job(Job::text("commit")).await?;
            self.in_transaction = false;
            Ok(())
        })
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let result = self.run_job(Job::text("rollback")).await.map(drop);
            self.in_transaction = false;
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
    connection: &'a mut MysqlConnection,
    chunks: mpsc::Receiver<Result<QueryResult>>,
}

impl Stream for RowStream<'_> {
    type Item = Result<QueryResult>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = &mut *self;
        match this.chunks.poll_recv(cx) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(Some(chunk)) => {
                if let Err(error) = &chunk {
                    this.connection.note(error);
                }
                Poll::Ready(Some(chunk))
            }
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
    fn transaction_control_and_savepoints_go_as_text() {
        for sql in [
            "begin",
            "  Start transaction",
            "savepoint `after_lumos`",
            "release savepoint `after_lumos`",
            "rollback to `after_lumos`",
            "commit",
            "lock tables `wizard` write",
        ] {
            assert!(needs_text_protocol(sql), "{sql}");
        }
        for sql in [
            "select 1",
            "insert into `wizard` (`id`) values (?)",
            "set @a = 1",
            "release_lock('x')",
        ] {
            assert!(!needs_text_protocol(sql), "{sql}");
        }
    }

    #[test]
    fn a_savepoint_release_takes_the_long_form() {
        assert_eq!(mysql_savepoint("release `after_lumos`"), "release savepoint `after_lumos`");
        assert_eq!(mysql_savepoint("RELEASE  `a`"), "release savepoint `a`");
        assert_eq!(mysql_savepoint("release savepoint `a`"), "release savepoint `a`");
        assert_eq!(mysql_savepoint("savepoint `a`"), "savepoint `a`");
        assert_eq!(mysql_savepoint("rollback to `a`"), "rollback to `a`");
        assert_eq!(mysql_savepoint("release"), "release");
    }

    fn compiled(sql: &'static str) -> kiseri::CompiledQuery {
        kiseri::CompiledQuery {
            sql: sql.to_owned(),
            parameters: Vec::new(),
            query: kiseri::operation_node::RootNode::Raw(kiseri::operation_node::RawNode::new(sql, Vec::new())),
            query_id: kiseri::QueryId::new(),
        }
    }

    fn stacked(sql: &'static str) -> bool {
        matches!(
            Job::compiled(&compiled(sql)),
            Err(Error::Driver(inner)) if inner.to_string().contains("Multiple statements provided")
        )
    }

    #[test]
    fn one_control_statement_still_takes_the_text_path() {
        for sql in [
            "begin",
            "  Start transaction",
            "commit;",
            "rollback",
            "rollback to `after_lumos`",
            "rollback to savepoint `after_lumos`",
            "savepoint `after_lumos`",
            "release savepoint `after_lumos`",
            "lock tables `wizard` write",
            "unlock tables",
            "rollback; -- done\n",
            "rollback /* done */;",
            "rollback # done\n",
            "savepoint `a;b`",
            "rollback to 'a;b'",
            "rollback --\r; drop table spell\n",
        ] {
            let job = Job::compiled(&compiled(sql)).unwrap_or_else(|error| panic!("{sql}: {error}"));
            assert!(job.text, "{sql}");
        }
    }

    #[test]
    fn a_second_statement_on_the_text_path_is_refused() {
        for sql in [
            "rollback; drop table spell",
            "commit; select 1",
            "begin; commit",
            "unlock tables; drop table spell",
            "rollback; -- note\n drop table spell",
            "rollback; # note\n drop table spell",
            "rollback; /* note */ drop table spell",
            "rollback--; drop table spell",
            "rollback; /*! drop table spell */",
            "rollback; /*M! drop table spell */",
            "rollback /*! ; drop table spell */",
        ] {
            assert!(stacked(sql), "{sql}");
        }
    }

    #[test]
    fn a_semicolon_in_a_quote_or_comment_is_not_a_second_statement() {
        for sql in [
            "savepoint `a;b`",
            "rollback to \"a;b\"",
            "rollback to 'a;b'",
            "rollback /* a; drop table spell */",
            "rollback -- a; drop table spell\n",
            "rollback # a; drop table spell\n",
            "savepoint `it``s; fine`",
            "rollback to 'it''s; fine'",
        ] {
            assert!(Job::compiled(&compiled(sql)).is_ok(), "{sql}");
        }
    }

    #[test]
    fn a_savepoint_release_is_rewritten_before_the_check() {
        let job = Job::compiled(&compiled("release `after_lumos`")).unwrap();
        assert_eq!(job.sql, "release savepoint `after_lumos`");
        assert!(job.text);
        assert!(stacked("release `after_lumos`; drop table spell"));
        let quoted = Job::compiled(&compiled("release `a;b`")).unwrap();
        assert_eq!(quoted.sql, "release savepoint `a;b`");
    }

    #[test]
    fn a_dash_without_whitespace_does_not_hide_a_second_statement() {
        assert!(stacked("rollback--; drop table spell"));
        assert!(Job::compiled(&compiled("rollback -- drop table spell")).is_ok());
    }

    #[test]
    fn a_transaction_is_set_up_before_it_begins() {
        let setup = |isolation_level, access_mode| {
            let mut settings = TransactionSettings::default();
            settings.isolation_level = isolation_level;
            settings.access_mode = access_mode;
            transaction_setup(&settings)
        };
        assert_eq!(setup(None, None).unwrap(), None);
        assert_eq!(
            setup(Some(IsolationLevel::Serializable), None).unwrap().as_deref(),
            Some("set transaction isolation level serializable")
        );
        assert_eq!(
            setup(None, Some(AccessMode::ReadOnly)).unwrap().as_deref(),
            Some("set transaction read only")
        );
        assert_eq!(
            setup(Some(IsolationLevel::ReadCommitted), Some(AccessMode::ReadWrite))
                .unwrap()
                .as_deref(),
            Some("set transaction isolation level read committed, read write")
        );
    }

    #[test]
    fn snapshot_isolation_is_refused() {
        let mut settings = TransactionSettings::default();
        settings.isolation_level = Some(IsolationLevel::Snapshot);
        let error = transaction_setup(&settings).unwrap_err();
        assert!(matches!(error, Error::Driver(inner) if inner.to_string().contains("snapshot")));
    }

    #[test]
    fn a_compiled_query_binds_its_parameters() {
        let db = kiseri::Kiseri::new(crate::MysqlDialect::compile_only());
        let query = db
            .select_from("wizard")
            .select_all()
            .and_where("name", "=", "Luna")
            .compile()
            .unwrap();
        let job = Job::compiled(&query).unwrap();
        assert_eq!(job.sql, "select * from `wizard` where `name` = ?");
        assert_eq!(job.params, [MyValue::Bytes(b"Luna".to_vec())]);
        assert!(!job.text);
    }
}
