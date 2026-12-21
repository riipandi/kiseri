//! The driver, its single connection, and the wait for it.

use std::collections::HashSet;
use std::fmt;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError, mpsc};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::{Duration, Instant};

use duckdb::{AccessMode, Config, Connection, InterruptHandle};
use futures_core::Stream;
use kiseri::driver::{
    AccessMode as TransactionAccessMode, BoxFuture, BoxStream, CancelStrategy, DatabaseConnection, Driver, QueryResult,
    TransactionSettings,
};
use kiseri::operation_node::RootNode;
use kiseri::{CompiledQuery, Error, Result};

use crate::channel::{self, Receiver};
use crate::error::{map_error, multiple_statements, worker_stopped};
use crate::oneshot;
use crate::scan::has_second_statement;
use crate::sync::lock;
use crate::value::to_duckdb_all;
use crate::worker::{self, Command, Request, TransactionState};

/// How many chunks a stream buffers before the worker waits for the consumer.
const STREAM_BUFFER_CHUNKS: usize = 2;

const DEFAULT_ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);

/// The DuckDB driver: one connection, owned by a dedicated thread.
///
/// `duckdb` is synchronous, so the connection lives on its own `std::thread` and the driver sends
/// it commands; a query's future waits for the reply without blocking an async executor, and the
/// crate needs no async runtime. DuckDB runs a query on threads of its own, so a single connection
/// still uses every core for one query.
///
/// There is one connection, as with the SQLite driver: a second caller waits for it, and gets
/// [`Error::ConnectionBusy`] when the [acquire timeout](Self::acquire_timeout) (5 seconds by
/// default) passes first. The connection is free again as soon as the value that holds it is
/// dropped, including a future cancelled mid-query. One file is opened once per process: DuckDB
/// loses writes when a process opens the same file twice, so a second [`open`](Self::open) of a
/// file that is already open fails until the first driver and its clones are dropped.
///
/// Every statement runs one at a time. A text with more than one statement fails before it
/// reaches DuckDB, because `duckdb` would run all of them. A result is read in DuckDB's chunks as
/// the stream is pulled, so a large result does not sit in memory whole.
///
/// Transactions begin with `begin transaction`, or `begin transaction read only` for the
/// read-only access mode. DuckDB has no isolation levels or savepoints, and its adapter refuses
/// both before any SQL is sent. On DuckDB 2.0 every error inside a transaction aborts it, and a
/// `commit` of an aborted transaction rolls back and reports success; the driver tracks the failure
/// and returns [`Error::TransactionAborted`] instead. A connection dropped inside a transaction
/// queues a `rollback` on the worker before the next caller's commands. When a query's future or
/// stream is dropped mid-flight, the cancel strategy decides: `CancelQuery` and `KillSession`
/// (DuckDB has no session to kill, so both) call `InterruptHandle::interrupt` until the worker is
/// done with the statement and keep the connection busy meanwhile; `IgnoreQuery` lets the
/// statement finish. An interrupt inside a transaction aborts the transaction.
///
/// An `insert`, an `update`, and a `delete` report the rows they changed in `num_affected_rows`,
/// from the one `Count` column DuckDB returns; a statement from a `select` builder keeps its
/// result as rows even when its one column is called `Count`, but a raw statement that selects a
/// single column named `Count` reads as a count. There is no `insert_id`: DuckDB has no last
/// insert id, so read a key with `returning`.
///
/// ```no_run
/// use kiseri::Kiseri;
/// use kiseri_duckdb::{DuckdbDialect, DuckdbDriver};
///
/// # async fn run() -> kiseri::Result<()> {
/// let driver = DuckdbDriver::open("hogwarts.duckdb")?;
/// let db = Kiseri::new(DuckdbDialect::new(driver));
/// let wizards = db.select_from("wizard").select_all().execute().await?;
/// # Ok(())
/// # }
/// ```
///
/// Since v0.6.0.
#[derive(Clone)]
pub struct DuckdbDriver {
    inner: Arc<Inner>,
    acquire_timeout: Duration,
}

impl DuckdbDriver {
    /// Opens the database file at `path`, creating it when it does not exist. `:memory:` opens a
    /// private in-memory database.
    ///
    /// Since v0.6.0.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::builder(path).build()
    }

    /// Opens a private in-memory database. It lives as long as the driver and its clones.
    ///
    /// Since v0.6.0.
    pub fn open_in_memory() -> Result<Self> {
        Self::builder(":memory:").build()
    }

    /// Starts a driver for the database at `path`, to set how it opens. Every driver turns off
    /// DuckDB's extension autoinstall and autoload, so a query never downloads an extension or
    /// reaches the network; the `json` extension and the core functions are built in.
    ///
    /// Since v0.6.0.
    pub fn builder(path: impl AsRef<Path>) -> DuckdbDriverBuilder {
        DuckdbDriverBuilder {
            path: path.as_ref().to_path_buf(),
            read_only: false,
            threads: None,
            max_memory: None,
            acquire_timeout: DEFAULT_ACQUIRE_TIMEOUT,
        }
    }

    /// Sets how long a caller waits for the connection before getting
    /// [`Error::ConnectionBusy`]. The default is 5 seconds. A timeout that `Instant` cannot add to
    /// the current time, such as `Duration::MAX`, waits 30 years.
    ///
    /// Since v0.6.0.
    pub fn acquire_timeout(mut self, timeout: Duration) -> Self {
        self.acquire_timeout = timeout;
        self
    }

    fn from_connection(connection: Connection, file: Option<FileClaim>, acquire_timeout: Duration) -> Result<Self> {
        let interrupt = connection.interrupt_handle();
        let (commands, receiver) = mpsc::channel::<Command>();
        let worker_gone = Arc::new(AtomicBool::new(false));
        let gone = WorkerGone(Arc::clone(&worker_gone));
        thread::Builder::new()
            .name("kiseri-duckdb".into())
            .spawn(move || {
                // Declared in the order they must drop: the connection closes the file, then the
                // claim on the file is given up, then the worker is marked gone.
                let _gone = gone;
                let _file = file;
                let mut connection = connection;
                // The loop ends, and the connection closes, when the last sender is dropped.
                while let Ok(command) = receiver.recv() {
                    command(&mut connection);
                }
            })
            .map_err(|error| Error::Driver(Arc::new(error)))?;
        Ok(Self {
            inner: Arc::new(Inner {
                commands,
                gate: Mutex::new(Gate::default()),
                interrupt,
                next_seq: AtomicU64::new(0),
                cancelled_upto: AtomicU64::new(0),
                finished: AtomicU64::new(0),
                worker_gone,
                transaction: TransactionState::default(),
            }),
            acquire_timeout,
        })
    }
}

impl fmt::Debug for DuckdbDriver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DuckdbDriver")
            .field("acquire_timeout", &self.acquire_timeout)
            .finish_non_exhaustive()
    }
}

/// Sets how a [`DuckdbDriver`] opens its database. Made by [`DuckdbDriver::builder`].
///
/// Since v0.6.0.
#[derive(Clone, Debug)]
pub struct DuckdbDriverBuilder {
    path: PathBuf,
    read_only: bool,
    threads: Option<i64>,
    max_memory: Option<String>,
    acquire_timeout: Duration,
}

impl DuckdbDriverBuilder {
    /// Opens the database read-only. A write fails, and so does opening a file another process
    /// holds for writing. An in-memory database cannot be read-only.
    ///
    /// Since v0.6.0.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Sets how many threads DuckDB uses to run a query.
    ///
    /// Since v0.6.0.
    pub fn threads(mut self, threads: u32) -> Self {
        self.threads = Some(i64::from(threads));
        self
    }

    /// Sets the memory DuckDB may use, as it writes sizes: `"2GB"`, `"512MB"`.
    ///
    /// Since v0.6.0.
    pub fn max_memory(mut self, limit: impl Into<String>) -> Self {
        self.max_memory = Some(limit.into());
        self
    }

    /// Sets how long a caller waits for the connection; see [`DuckdbDriver::acquire_timeout`].
    ///
    /// Since v0.6.0.
    pub fn acquire_timeout(mut self, timeout: Duration) -> Self {
        self.acquire_timeout = timeout;
        self
    }

    /// Opens the database and starts the worker thread.
    ///
    /// Since v0.6.0.
    pub fn build(self) -> Result<DuckdbDriver> {
        let in_memory = self.path.to_str().is_some_and(|path| path.starts_with(":memory:"));
        let claim = if in_memory {
            None
        } else {
            Some(FileClaim::take(&self.path)?)
        };
        let config = self.config().map_err(map_error)?;
        let connection = if in_memory && self.path.to_str() == Some(":memory:") {
            Connection::open_in_memory_with_flags(config)
        } else {
            Connection::open_with_flags(&self.path, config)
        }
        .map_err(map_error)?;
        DuckdbDriver::from_connection(connection, claim, self.acquire_timeout)
    }

    fn config(&self) -> duckdb::Result<Config> {
        let mut config = Config::default().enable_autoload_extension(false)?;
        if self.read_only {
            config = config.access_mode(AccessMode::ReadOnly)?;
        }
        if let Some(threads) = self.threads {
            config = config.threads(threads)?;
        }
        if let Some(limit) = &self.max_memory {
            config = config.max_memory(limit)?;
        }
        Ok(config)
    }
}

/// The files this process has open, by absolute path. DuckDB's file lock is per process, so a
/// second `open` of one file in the same process starts a second engine instance on it, and one
/// of the two loses writes without a word.
static OPEN_FILES: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);

/// A file this process has open through a driver, until the driver's worker ends.
struct FileClaim(PathBuf);

impl FileClaim {
    fn take(path: &Path) -> Result<Self> {
        let absolute = std::path::absolute(path).map_err(|error| Error::Driver(Arc::new(error)))?;
        let mut open = lock(&OPEN_FILES);
        if !open.get_or_insert_with(HashSet::new).insert(absolute.clone()) {
            return Err(Error::Driver(Arc::new(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "this process already has that DuckDB file open; use the driver that holds it",
            ))));
        }
        Ok(Self(absolute))
    }
}

impl Drop for FileClaim {
    fn drop(&mut self) {
        if let Some(open) = lock(&OPEN_FILES).as_mut() {
            open.remove(&self.0);
        }
    }
}

impl Driver for DuckdbDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        Box::pin(Acquire {
            inner: Arc::clone(&self.inner),
            deadline: deadline_after(self.acquire_timeout),
            id: None,
            timer: None,
        })
    }

    fn release_connection(&self, connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        // Dropping the connection frees the gate; there is nothing to await.
        drop(connection);
        Box::pin(async { Ok(()) })
    }
}

/// `timeout` from now. A timeout too large for `Instant` (`Duration::MAX`, for "no limit") becomes
/// thirty years instead of an overflow panic.
fn deadline_after(timeout: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(timeout)
        .unwrap_or_else(|| now + Duration::from_secs(30 * 365 * 24 * 3600))
}

/// Sets its flag when dropped, which for the worker thread is when it ends.
struct WorkerGone(Arc<AtomicBool>);

impl Drop for WorkerGone {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// What the driver and its connections share.
struct Inner {
    commands: mpsc::Sender<Command>,
    gate: Mutex<Gate>,
    interrupt: Arc<InterruptHandle>,
    /// The last sequence number handed to a command.
    next_seq: AtomicU64,
    /// Commands up to this sequence number that have not started are skipped.
    cancelled_upto: AtomicU64,
    /// The highest sequence number whose command the worker has finished.
    finished: AtomicU64,
    /// Set when the worker thread has ended; its commands then never run, so `finished` never
    /// advances again.
    worker_gone: Arc<AtomicBool>,
    /// Whether a transaction is open on the connection, and whether DuckDB aborted it.
    transaction: TransactionState,
}

impl Inner {
    fn next_seq(&self) -> u64 {
        self.next_seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Worker side, before running a command: whether a cancel already covers it.
    fn is_cancelled(&self, seq: u64) -> bool {
        self.cancelled_upto.load(Ordering::SeqCst) >= seq
    }

    /// Worker side, after running a command and before replying: that the command is done.
    fn finish(&self, seq: u64) {
        self.finished.fetch_max(seq, Ordering::SeqCst);
    }

    fn send(&self, command: Command) -> Result<()> {
        self.commands.send(command).map_err(|_| worker_stopped())
    }

    /// Wakes every waiter; each one re-checks the gate and its deadline.
    fn wake_waiters(&self) {
        let wakers: Vec<Waker> = lock(&self.gate)
            .waiters
            .iter()
            .map(|(_, waker)| waker.clone())
            .collect();
        wakers.into_iter().for_each(Waker::wake);
    }

    fn wake_waiter(&self, id: u64) {
        let waker = lock(&self.gate)
            .waiters
            .iter()
            .find(|(waiter, _)| *waiter == id)
            .map(|(_, waker)| waker.clone());
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

/// Whether the connection is taken, and who waits for it.
#[derive(Default)]
struct Gate {
    busy: bool,
    waiters: Vec<(u64, Waker)>,
    next_id: u64,
}

/// A future that resolves to the connection, or to `ConnectionBusy` at the deadline.
///
/// Core has no timer and the crate has no runtime, so the deadline is enforced two ways: `poll`
/// checks the clock, and the first time the future has to wait it starts one `std::thread` that
/// sleeps until the deadline and wakes the waiter. An uncontended acquire starts no thread, and a
/// waiter that finishes or is dropped cancels its thread at once.
struct Acquire {
    inner: Arc<Inner>,
    deadline: Instant,
    id: Option<u64>,
    timer: Option<Arc<Timer>>,
}

/// The cancel flag of a deadline thread, and the condition variable it sleeps on.
#[derive(Default)]
struct Timer {
    cancelled: Mutex<bool>,
    changed: Condvar,
}

impl Timer {
    fn cancel(&self) {
        *lock(&self.cancelled) = true;
        self.changed.notify_all();
    }
}

impl Acquire {
    fn start_timer(&mut self, id: u64) -> std::io::Result<()> {
        let timer = Arc::new(Timer::default());
        let (inner, deadline, thread_timer) = (Arc::clone(&self.inner), self.deadline, Arc::clone(&timer));
        thread::Builder::new()
            .name("kiseri-duckdb-timer".into())
            .spawn(move || {
                let mut cancelled = lock(&thread_timer.cancelled);
                while !*cancelled {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        drop(cancelled);
                        inner.wake_waiter(id);
                        return;
                    }
                    cancelled = thread_timer
                        .changed
                        .wait_timeout(cancelled, left)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0;
                }
            })?;
        self.timer = Some(timer);
        Ok(())
    }
}

impl Future for Acquire {
    type Output = Result<Box<dyn DatabaseConnection>>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        let mut gate = lock(&this.inner.gate);
        if !gate.busy {
            gate.busy = true;
            drop(gate);
            return Poll::Ready(Ok(Box::new(DuckdbConnection {
                inner: Arc::clone(&this.inner),
                in_transaction: false,
                last_seq: 0,
            })));
        }
        if Instant::now() >= this.deadline {
            return Poll::Ready(Err(Error::ConnectionBusy));
        }
        let id = *this.id.get_or_insert_with(|| {
            gate.next_id += 1;
            gate.next_id
        });
        match gate.waiters.iter_mut().find(|(waiter, _)| *waiter == id) {
            Some((_, waker)) => waker.clone_from(cx.waker()),
            None => gate.waiters.push((id, cx.waker().clone())),
        }
        drop(gate);
        if this.timer.is_none()
            && let Err(error) = this.start_timer(id)
        {
            return Poll::Ready(Err(Error::Driver(Arc::new(error))));
        }
        Poll::Pending
    }
}

impl Drop for Acquire {
    fn drop(&mut self) {
        if let Some(timer) = &self.timer {
            timer.cancel();
        }
        if let Some(id) = self.id {
            lock(&self.inner.gate).waiters.retain(|(waiter, _)| *waiter != id);
        }
    }
}

/// What a control statement does to the transaction state when it ends.
#[derive(Clone, Copy)]
enum Control {
    Begin,
    End,
}

/// The one connection. Holding the value holds the connection; dropping it frees it.
struct DuckdbConnection {
    inner: Arc<Inner>,
    /// A `begin` was sent and no `commit` or `rollback` has completed since.
    in_transaction: bool,
    /// The sequence number of the latest command this connection sent.
    last_seq: u64,
}

impl DuckdbConnection {
    /// Runs one statement that takes no parameters and returns no rows, on the worker.
    async fn run_control(&mut self, sql: &'static str, control: Control) -> Result<()> {
        let seq = self.inner.next_seq();
        self.last_seq = seq;
        let inner = Arc::clone(&self.inner);
        let (reply, result) = oneshot::channel();
        self.inner.send(Box::new(move |connection| {
            let outcome = if inner.is_cancelled(seq) {
                Err(Error::Cancelled)
            } else {
                let outcome = worker::run_control(connection, sql, &inner.transaction);
                match (control, &outcome) {
                    (Control::Begin, Ok(())) => inner.transaction.began(),
                    // A `commit` or `rollback` that fails still leaves no transaction behind: DuckDB
                    // ends the transaction of a failed commit.
                    (Control::End, _) => inner.transaction.ended(),
                    _ => {}
                }
                outcome
            };
            inner.finish(seq);
            reply.send(outcome);
        }))?;
        result.await.map_err(|_| worker_stopped())?
    }
}

impl Drop for DuckdbConnection {
    fn drop(&mut self) {
        if self.in_transaction {
            // Queued before the gate opens, so the next holder's commands run after it. The worker
            // checks the transaction state itself: a transaction that is already over needs nothing.
            let inner = Arc::clone(&self.inner);
            let _ = self.inner.send(Box::new(move |connection| {
                if inner.transaction.is_active() {
                    let _ = worker::run_control(connection, "rollback", &inner.transaction);
                    inner.transaction.ended();
                }
            }));
        }
        lock(&self.inner.gate).busy = false;
        self.inner.wake_waiters();
    }
}

/// A query ready to send: the statement checked for a second statement and its parameters bound.
fn prepare_request(query: &CompiledQuery) -> Result<Request> {
    if has_second_statement(&query.sql) {
        return Err(multiple_statements());
    }
    Ok(Request {
        sql: query.sql.clone(),
        parameters: to_duckdb_all(&query.parameters)?,
        may_write: !matches!(query.query, RootNode::Select(_)),
    })
}

impl DatabaseConnection for DuckdbConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        Box::pin(async move {
            let request = prepare_request(query)?;
            let seq = self.inner.next_seq();
            self.last_seq = seq;
            let inner = Arc::clone(&self.inner);
            let (reply, result) = oneshot::channel();
            self.inner.send(Box::new(move |connection| {
                let outcome = if inner.is_cancelled(seq) {
                    Err(Error::Cancelled)
                } else {
                    worker::run_query(connection, request, &inner.transaction)
                };
                inner.finish(seq);
                reply.send(outcome);
            }))?;
            result.await.map_err(|_| worker_stopped())?
        })
    }

    fn stream_query<'a>(
        &'a mut self,
        query: &'a CompiledQuery,
        chunk_size: usize,
    ) -> BoxStream<'a, Result<QueryResult>> {
        let seq = self.inner.next_seq();
        self.last_seq = seq;
        Box::pin(QueryStream {
            inner: Arc::clone(&self.inner),
            seq,
            request: Some(prepare_request(query)),
            chunk_size,
            receiver: None,
        })
    }

    /// DuckDB has no isolation level, and the adapter refuses one before this runs; the access mode
    /// `read only` begins a read-only transaction.
    fn begin_transaction(&mut self, settings: TransactionSettings) -> BoxFuture<'_, Result<()>> {
        // Marked before the statement is sent: a future dropped half-way still gets a rollback.
        self.in_transaction = true;
        let sql = match settings.access_mode {
            Some(TransactionAccessMode::ReadOnly) => "begin transaction read only",
            _ => "begin transaction",
        };
        Box::pin(self.run_control(sql, Control::Begin))
    }

    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            if self.inner.transaction.is_aborted() {
                // DuckDB would roll back and report success; end the aborted transaction and say so.
                let _ = self.run_control("rollback", Control::End).await;
                self.in_transaction = false;
                return Err(Error::TransactionAborted);
            }
            let result = self.run_control("commit", Control::End).await;
            if result.is_ok() {
                self.in_transaction = false;
            }
            result
        })
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let result = self.run_control("rollback", Control::End).await;
            // A rollback that fails because DuckDB already ended the transaction is the same end.
            self.in_transaction = false;
            result
        })
    }

    /// `CancelQuery` and `KillSession` interrupt the statement the connection last sent and hold
    /// the connection until the worker is done with it, so a late interrupt cannot reach the next
    /// caller's statement. `IgnoreQuery` just gives the connection up; the worker finishes the
    /// statement first.
    fn abort_query(self: Box<Self>, strategy: CancelStrategy) {
        if strategy == CancelStrategy::IgnoreQuery {
            return;
        }
        let seq = self.last_seq;
        let inner = Arc::clone(&self.inner);
        inner.cancelled_upto.fetch_max(seq, Ordering::SeqCst);
        if inner.finished.load(Ordering::SeqCst) >= seq {
            return;
        }
        // The thread owns the connection, so the gate stays closed until the interrupt is done.
        // A failed spawn drops it: the statement then runs to the end.
        let _ = thread::Builder::new()
            .name("kiseri-duckdb-cancel".into())
            .spawn(move || {
                // An interrupt only reaches a statement that is running, and the worker may not have
                // started this one yet, so repeat it until the worker reports the command finished
                // or is gone, because a dead worker never will.
                while inner.finished.load(Ordering::SeqCst) < seq
                    && !inner.worker_gone.load(Ordering::SeqCst)
                    && Arc::strong_count(&inner) > 2
                {
                    inner.interrupt.interrupt();
                    thread::sleep(Duration::from_millis(5));
                }
                drop(self);
            });
    }

    fn transaction_ended(&self) -> bool {
        self.in_transaction && self.inner.transaction.is_aborted()
    }
}

/// The rows of one statement, in chunks. The statement starts on the first poll; dropping the
/// stream drops the receiver, which stops the worker at its next chunk.
struct QueryStream {
    inner: Arc<Inner>,
    seq: u64,
    request: Option<Result<Request>>,
    chunk_size: usize,
    receiver: Option<Receiver<Result<QueryResult>>>,
}

impl Stream for QueryStream {
    type Item = Result<QueryResult>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        if let Some(request) = this.request.take() {
            let request = match request {
                Ok(request) => request,
                Err(error) => return Poll::Ready(Some(Err(error))),
            };
            let (sender, receiver) = channel::bounded(STREAM_BUFFER_CHUNKS);
            let chunk_size = this.chunk_size;
            let (inner, seq) = (Arc::clone(&this.inner), this.seq);
            let sent = this.inner.send(Box::new(move |connection| {
                if inner.is_cancelled(seq) {
                    let _ = sender.send(Err(Error::Cancelled));
                } else {
                    worker::run(connection, request, &inner.transaction, chunk_size, &mut |item| {
                        sender.send(item).is_ok()
                    });
                }
                // Before the sender drops, so a consumer that sees the stream end or fail already
                // finds the transaction state.
                inner.finish(seq);
            }));
            if let Err(error) = sent {
                return Poll::Ready(Some(Err(error)));
            }
            this.receiver = Some(receiver);
        }
        match this.receiver.as_mut() {
            Some(receiver) => Pin::new(receiver).poll_next(cx),
            None => Poll::Ready(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Polls `condition` for up to five seconds.
    fn wait_for(condition: impl Fn() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if condition() {
                return true;
            }
            thread::sleep(Duration::from_millis(10));
        }
        condition()
    }

    #[test]
    fn a_cancel_thread_ends_when_the_worker_is_gone() {
        let driver = DuckdbDriver::open_in_memory().expect("opens");
        let inner = Arc::clone(&driver.inner);
        // `resume_unwind` ends the worker thread without printing a panic message.
        inner
            .send(Box::new(|_| std::panic::resume_unwind(Box::new("worker killed"))))
            .expect("the worker is running");
        assert!(wait_for(|| inner.worker_gone.load(Ordering::SeqCst)), "the worker ends");

        // A connection whose statement was sent and never finished.
        lock(&inner.gate).busy = true;
        let seq = inner.next_seq();
        let connection = DuckdbConnection {
            inner: Arc::clone(&inner),
            in_transaction: false,
            last_seq: seq,
        };
        Box::new(connection).abort_query(CancelStrategy::CancelQuery);

        // The cancel thread owns the connection and frees the gate when it ends; `driver` still
        // holds a handle, so only the dead worker can end the loop.
        assert!(wait_for(|| !lock(&inner.gate).busy), "the cancel thread exits");
        assert!(inner.send(Box::new(|_| {})).is_err());
        drop(driver);
    }

    #[test]
    fn one_file_opens_once_per_process_until_its_driver_is_dropped() {
        let dir = std::env::temp_dir().join(format!("kiseri-duckdb-claim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        let path = dir.join("hogwarts.duckdb");
        let first = DuckdbDriver::open(&path).expect("opens");
        match DuckdbDriver::open(&path) {
            Err(Error::Driver(error)) => assert!(error.to_string().contains("already"), "{error}"),
            other => panic!("expected the second open to fail, got {other:?}"),
        }
        // A clone is the same driver, so the file stays claimed.
        let clone = first.clone();
        drop(first);
        assert!(DuckdbDriver::open(&path).is_err());
        drop(clone);
        // The worker releases the claim when it ends, a moment after the last handle drops.
        assert!(wait_for(|| DuckdbDriver::open(&path).is_ok()), "the claim is released");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn in_memory_databases_are_not_claimed() {
        let first = DuckdbDriver::open_in_memory().expect("opens");
        let second = DuckdbDriver::open(":memory:").expect("opens");
        drop((first, second));
    }

    #[test]
    fn the_extension_autoload_settings_are_off() {
        let driver = DuckdbDriver::open_in_memory().expect("opens");
        let (reply, result) = std::sync::mpsc::channel();
        driver
            .inner
            .send(Box::new(move |connection| {
                let read = |setting: &str| {
                    connection
                        .query_row("select value from duckdb_settings() where name = ?", [setting], |row| {
                            row.get::<_, String>(0)
                        })
                        .expect("a setting")
                };
                let _ = reply.send((read("autoinstall_known_extensions"), read("autoload_known_extensions")));
            }))
            .expect("the worker is running");
        let (install, load) = result.recv().expect("the settings");
        assert_eq!((install.as_str(), load.as_str()), ("false", "false"));
    }
}
