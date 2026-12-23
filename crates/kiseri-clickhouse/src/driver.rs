//! The driver, its connections, and the row stream.
//!
//! Each statement runs on a task of its own, so one whose caller goes away can still finish
//! (`IgnoreQuery`) or be stopped on the server (`KILL QUERY`). A connection holds no state of the
//! server: every statement is an HTTP request, and the client keeps the sockets.

use std::collections::hash_map::RandomState;
use std::fmt;
use std::future::Future;
use std::hash::BuildHasher;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll, ready};
use std::time::Duration;

use clickhouse::Client;
use futures_core::Stream;
use kiseri::driver::{
    BoxFuture, BoxStream, CancelStrategy, DatabaseConnection, Driver, QueryResult, TransactionSettings,
};
use kiseri::operation_node::RootNode;
use kiseri::{CompiledQuery, Error, Result};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

use crate::bind::{RowInsert, check_features, parameter, row_insert};
use crate::builder::ClickhouseDriverBuilder;
use crate::decode::Decoder;
use crate::error::{invalid, map_error};

/// The most parameters a request holds: the server's `http_max_fields`, which a request cannot
/// raise.
const MAX_PARAMETERS: usize = 1000;
/// How long the task that stops a statement may run.
const KILL_DEADLINE: Duration = Duration::from_secs(30);
/// How often a statement the server does not know yet is looked for, and the wait in between: one
/// dropped right after it was sent may still be on its way.
const KILL_TRIES: u32 = 5;
const KILL_PAUSE: Duration = Duration::from_millis(100);

/// A ClickHouse driver over HTTP, on the official `clickhouse` client.
///
/// Pass it to [`ClickhouseDialect::new`](crate::ClickhouseDialect::new). It runs on tokio and takes
/// the runtime from the one it is built in: build it inside a tokio runtime, and use it on that
/// runtime. A clone shares the client and its sockets.
///
/// Every statement is a request of its own, with no session and no transaction:
///
/// - A transaction fails with [`Error::UnsupportedClause`] before anything is sent, and `set` and
///   temporary tables do not reach the next statement.
/// - There is no pool and no limit on the statements that run at once, so nothing waits for a free
///   connection.
///
/// Values travel beside the SQL, never inside it. An `insert` of plain values sends its rows as
/// data, in any number; ClickHouse does not batch it with `async_insert`. Any other statement takes
/// at most 1,000 parameters, and a parameter at most about 128 KiB; an `insert` with a `default`, an
/// expression, or bytes counts as one of these. ClickHouse has no type for bytes: a `String` that
/// is not UTF-8 is read as [`Value::Bytes`](kiseri::Value::Bytes), and one that is as text. A
/// `Vec<u8>` reads both.
///
/// `num_affected_rows` is the number of rows an `insert` sent. For an `insert` from a query it is
/// what the server wrote, which counts the rows of materialized views too. An `update` and a
/// `delete` have none, because the server does not report it.
///
/// When a query's future or stream is dropped mid-flight, the cancel strategy decides. `CancelQuery`
/// and `KillSession` close the request and send `KILL QUERY` for its id; `IgnoreQuery` lets the
/// statement finish. Neither stops the change of an `update` that already started, which is a
/// mutation the server finishes on its own.
///
/// Since v0.9.0.
#[derive(Clone)]
pub struct ClickhouseDriver {
    backend: Arc<Backend>,
}

// Not derived: a setting can hold a secret, and the client prints its settings.
impl fmt::Debug for ClickhouseDriver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClickhouseDriver").finish_non_exhaustive()
    }
}

struct Backend {
    client: Client,
    handle: Handle,
    json_as_text: bool,
}

impl ClickhouseDriver {
    /// A builder for a driver that connects to `url`. It takes the ClickHouse settings to send.
    ///
    /// Since v0.9.0.
    pub fn builder(url: &str) -> ClickhouseDriverBuilder {
        ClickhouseDriverBuilder::new(url)
    }

    /// A driver for `url` with the builder's default settings: `clickhouse://user:password@host:port/database`
    /// for plain HTTP (port 8123 when the URL has none), or `clickhouses://` for TLS (port 8443),
    /// which checks the certificate against the Mozilla roots. Over plain HTTP the password, the
    /// queries, and their results cross the network in the clear; use it on a local or otherwise
    /// trusted network. A user name or password with special characters is percent-encoded.
    ///
    /// Call it inside a tokio runtime. Nothing is sent yet, so a wrong host or password fails the
    /// first query, not this call.
    ///
    /// # Errors
    ///
    /// [`Error::Driver`] when the URL does not parse or no tokio runtime is running.
    ///
    /// Since v0.9.0.
    pub fn connect(url: &str) -> Result<Self> {
        Self::builder(url).build()
    }

    pub(crate) fn with_client(client: Client, handle: Handle, json_as_text: bool) -> Self {
        Self {
            backend: Arc::new(Backend {
                client,
                handle,
                json_as_text,
            }),
        }
    }
}

impl Driver for ClickhouseDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        let connection = ClickhouseConnection {
            backend: Arc::clone(&self.backend),
            flight: None,
            strategy: CancelStrategy::default(),
        };
        Box::pin(async { Ok(Box::new(connection) as Box<dyn DatabaseConnection>) })
    }

    fn release_connection(&self, connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        drop(connection);
        Box::pin(std::future::ready(Ok(())))
    }

    fn keeps_session(&self) -> bool {
        false
    }
}

/// An id no other query of the server has: the server refuses a second running query with the same
/// one, and a `KILL QUERY` must hit this one alone.
fn new_query_id() -> String {
    static PROCESS: OnceLock<String> = OnceLock::new();
    static NEXT: AtomicU64 = AtomicU64::new(1);
    // Each `RandomState` is seeded with random keys, so its hash of nothing is a random number.
    let process = PROCESS.get_or_init(|| {
        let random = || RandomState::new().hash_one(std::process::id());
        format!("{:016x}{:016x}", random(), random())
    });
    format!("kiseri-{process}-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

/// A statement for a task.
enum Job {
    Statement {
        sql: String,
        parameters: Vec<String>,
        insert: bool,
    },
    Rows(RowInsert),
}

impl Job {
    fn new(query: &CompiledQuery) -> Result<Self> {
        check_features(&query.parameters)?;
        if let Some(insert) = row_insert(query)? {
            return Ok(Self::Rows(insert));
        }
        let count = query.parameters.len();
        if count > MAX_PARAMETERS {
            return Err(invalid(format!(
                "the statement has {count} parameters, and ClickHouse takes at most {MAX_PARAMETERS} in a request; an \
                 `insert` of plain values (no `default`, expression, or bytes) has no such limit"
            )));
        }
        Ok(Self::Statement {
            sql: query.sql.clone(),
            parameters: query.parameters.iter().map(parameter).collect(),
            insert: matches!(query.query, RootNode::Insert(_)),
        })
    }
}

type Chunks = mpsc::Sender<Result<QueryResult>>;

/// Runs `job` and hands its rows to `chunks`, at most `chunk_size` at a time; a statement that
/// returns no columns hands over one result with its count.
async fn run(backend: Arc<Backend>, job: Job, query_id: String, chunk_size: usize, chunks: &Chunks) -> Result<()> {
    let (sql, parameters, insert) = match job {
        Job::Rows(RowInsert { sql, data, rows }) => {
            let mut insert = backend
                .client
                .insert_formatted_with(sql)
                .with_setting("query_id", query_id);
            insert.send(data.into()).await.map_err(map_error)?;
            insert.end().await.map_err(map_error)?;
            let _ = chunks.send(Ok(written(Some(rows)))).await;
            return Ok(());
        }
        Job::Statement {
            sql,
            parameters,
            insert,
        } => (sql, parameters, insert),
    };
    let mut query = backend.client.query_raw(&sql).with_setting("query_id", query_id);
    for (index, value) in parameters.into_iter().enumerate() {
        query = query.with_setting(format!("param_p{}", index + 1), value);
    }
    let mut cursor = query.fetch_bytes("RowBinaryWithNamesAndTypes").map_err(map_error)?;
    let mut decoder = Decoder::new(backend.json_as_text);
    let mut rows = Vec::new();
    // Cleared when nobody takes the rows any more. The rest of the answer is still read, because
    // the server stops a statement whose client goes away.
    let mut sending = true;
    loop {
        let bytes = cursor.next().await.map_err(map_error)?;
        let ended = bytes.is_none();
        if let Some(bytes) = bytes {
            if !sending {
                continue;
            }
            decoder.push(&bytes);
        }
        while sending {
            let row = if ended { decoder.last_row() } else { decoder.next_row() }?;
            let Some(row) = row else { break };
            rows.push(row);
            if rows.len() >= chunk_size {
                let chunk = QueryResult {
                    rows: std::mem::take(&mut rows),
                    ..QueryResult::default()
                };
                sending = chunks.send(Ok(chunk)).await.is_ok();
            }
        }
        if ended {
            break;
        }
    }
    if !decoder.has_columns() {
        let rows = cursor.summary().and_then(|summary| summary.written_rows());
        // The server says 0 for an `update` and a `delete`, whatever they changed.
        let _ = chunks.send(Ok(written(rows.filter(|rows| insert || *rows > 0)))).await;
    } else if !rows.is_empty() {
        let chunk = QueryResult {
            rows,
            ..QueryResult::default()
        };
        let _ = chunks.send(Ok(chunk)).await;
    }
    Ok(())
}

fn written(rows: Option<u64>) -> QueryResult {
    QueryResult {
        num_affected_rows: rows,
        ..QueryResult::default()
    }
}

/// Stops the statement `query_id` on the server.
async fn kill(backend: Arc<Backend>, query_id: String) {
    for attempt in 0..KILL_TRIES {
        if attempt > 0 {
            sleep(KILL_PAUSE).await;
        }
        let answer = backend
            .client
            .query_raw("kill query where query_id = {id:String} async")
            .with_setting("param_id", &query_id)
            .fetch_bytes("TabSeparated");
        let Ok(mut answer) = answer else { return };
        match answer.collect().await {
            // One line for each query it stops; none when the statement has ended or is still on
            // its way.
            Ok(lines) if lines.is_empty() => {}
            _ => return,
        }
    }
}

/// The statement that is running.
struct Flight {
    task: JoinHandle<()>,
    query_id: String,
    strategy: CancelStrategy,
}

struct ClickhouseConnection {
    backend: Arc<Backend>,
    flight: Option<Flight>,
    /// What happens to the next statement when it is dropped.
    strategy: CancelStrategy,
}

impl ClickhouseConnection {
    fn start(&mut self, query: &CompiledQuery, chunk_size: usize) -> Result<mpsc::Receiver<Result<QueryResult>>> {
        // A stream that was dropped before its end: nothing on the server ties it to this
        // connection, so the new statement does not wait for it.
        self.abandon(None);
        let job = Job::new(query)?;
        let query_id = new_query_id();
        let (sender, receiver) = mpsc::channel(1);
        let (backend, id) = (Arc::clone(&self.backend), query_id.clone());
        let task = self.backend.handle.spawn(async move {
            if let Err(error) = run(backend, job, id, chunk_size, &sender).await {
                let _ = sender.send(Err(error)).await;
            }
        });
        self.flight = Some(Flight {
            task,
            query_id,
            strategy: self.strategy,
        });
        Ok(receiver)
    }

    /// Polls for the end of the statement's task, whose channel has closed. A task that did not
    /// end on its own (a panic, a runtime that shut down) may have lost rows, so it is an error.
    fn poll_end(&mut self, cx: &mut Context<'_>) -> Poll<Result<()>> {
        let Some(flight) = self.flight.as_mut() else {
            return Poll::Ready(Ok(()));
        };
        let joined = ready!(Pin::new(&mut flight.task).poll(cx));
        self.flight = None;
        Poll::Ready(
            joined
                .map_err(|_| Error::Driver(Arc::new(std::io::Error::other("the task that ran the statement failed")))),
        )
    }

    /// Leaves the running statement behind, as `strategy` or the one it started with says.
    fn abandon(&mut self, strategy: Option<CancelStrategy>) {
        let Some(flight) = self.flight.take() else { return };
        if flight.task.is_finished() || strategy.unwrap_or(flight.strategy) == CancelStrategy::IgnoreQuery {
            return;
        }
        // Dropping the task's request closes its socket.
        flight.task.abort();
        self.backend
            .handle
            .spawn(timeout(KILL_DEADLINE, kill(Arc::clone(&self.backend), flight.query_id)));
    }
}

impl Drop for ClickhouseConnection {
    fn drop(&mut self) {
        self.abandon(None);
    }
}

fn no_transactions<'a, T: Send + 'a>() -> BoxFuture<'a, Result<T>> {
    Box::pin(std::future::ready(Err(Error::UnsupportedClause {
        clause: "a transaction",
        dialect: "ClickHouse",
    })))
}

impl DatabaseConnection for ClickhouseConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        Box::pin(async move {
            let mut chunks = self.start(query, usize::MAX)?;
            let result = chunks.recv().await;
            std::future::poll_fn(|cx| self.poll_end(cx)).await?;
            // A statement that returns columns and no rows sends nothing.
            result.unwrap_or_else(|| Ok(QueryResult::default()))
        })
    }

    fn stream_query<'a>(
        &'a mut self,
        query: &'a CompiledQuery,
        chunk_size: usize,
    ) -> BoxStream<'a, Result<QueryResult>> {
        match self.start(query, chunk_size.max(1)) {
            Ok(chunks) => Box::pin(RowStream {
                connection: self,
                chunks,
            }),
            Err(error) => Box::pin(Failed(Some(error))),
        }
    }

    fn begin_transaction(&mut self, _: TransactionSettings) -> BoxFuture<'_, Result<()>> {
        no_transactions()
    }

    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        no_transactions()
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        no_transactions()
    }

    fn before_query(&mut self, strategy: CancelStrategy) -> BoxFuture<'_, Result<()>> {
        self.strategy = strategy;
        Box::pin(std::future::ready(Ok(())))
    }

    fn abort_query(mut self: Box<Self>, strategy: CancelStrategy) {
        self.abandon(Some(strategy));
    }
}

struct RowStream<'a> {
    connection: &'a mut ClickhouseConnection,
    chunks: mpsc::Receiver<Result<QueryResult>>,
}

impl Stream for RowStream<'_> {
    type Item = Result<QueryResult>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if let Some(chunk) = ready!(self.chunks.poll_recv(cx)) {
            return Poll::Ready(Some(chunk));
        }
        Poll::Ready(ready!(self.connection.poll_end(cx)).err().map(Err))
    }
}

/// A stream of one error, for a statement that could not start.
struct Failed(Option<Error>);

impl Stream for Failed {
    type Item = Result<QueryResult>;

    fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(self.0.take().map(Err))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_ids_are_unique_and_hold_nothing_of_the_query() {
        let (first, second) = (new_query_id(), new_query_id());
        assert_ne!(first, second);
        assert!(first.starts_with("kiseri-") && first.len() > 40, "{first}");
    }
}
