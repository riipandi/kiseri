//! The driver, its single connection, and the wait for it.

use std::fmt;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Condvar, Mutex, PoisonError, mpsc};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::{Duration, Instant};

use futures_core::Stream;
use kiseri::driver::{BoxFuture, BoxStream, DatabaseConnection, Driver, QueryResult};
use kiseri::{CompiledQuery, Error, Result};
use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, InterruptHandle};

use crate::channel::{self, Receiver};
use crate::error::{map_error, worker_stopped};
use crate::oneshot;
use crate::sync::lock;
use crate::worker::{self, Command};

/// How many chunks a stream buffers before the worker waits for the consumer.
const STREAM_BUFFER_CHUNKS: usize = 2;

const DEFAULT_ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);

/// The SQLite driver: one connection, owned by a dedicated thread.
///
/// `rusqlite` is synchronous, so the connection lives on its own `std::thread` and the driver
/// sends it commands; a query's future waits for the reply without blocking an async executor, and
/// the crate needs no async runtime.
///
/// SQLite has one connection here, as in Kysely: a second caller waits for it, and gets
/// [`Error::ConnectionBusy`] when the [acquire timeout](Self::acquire_timeout) (5 seconds by
/// default) passes first. The connection is free again as soon as the value that holds it is
/// dropped, including a future cancelled mid-query.
///
/// ```no_run
/// use kiseri::Kiseri;
/// use kiseri::dialect::sqlite::SqliteDialect;
/// use kiseri_sqlite::SqliteDriver;
///
/// # async fn run() -> kiseri::Result<()> {
/// let db = Kiseri::new(SqliteDialect::new(SqliteDriver::open("hogwarts.db")?));
/// let wizards = db.select_from("wizard").select_all().execute().await?;
/// # Ok(())
/// # }
/// ```
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct SqliteDriver {
    inner: Arc<Inner>,
    acquire_timeout: Duration,
}

impl SqliteDriver {
    /// Opens the database file at `path`, creating it when it does not exist.
    ///
    /// Since v0.1.0.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::from_connection(Connection::open(path).map_err(map_error)?)
    }

    /// Opens a private in-memory database. It lives as long as the driver and its clones.
    ///
    /// Since v0.1.0.
    pub fn in_memory() -> Result<Self> {
        Self::from_connection(Connection::open_in_memory().map_err(map_error)?)
    }

    /// Sets how long a caller waits for the connection before getting
    /// [`Error::ConnectionBusy`]. The default is 5 seconds.
    ///
    /// Since v0.1.0.
    pub fn acquire_timeout(mut self, timeout: Duration) -> Self {
        self.acquire_timeout = timeout;
        self
    }

    fn from_connection(connection: Connection) -> Result<Self> {
        let interrupt = Arc::new(connection.get_interrupt_handle());
        let (commands, receiver) = mpsc::channel::<Command>();
        thread::Builder::new()
            .name("kiseri-sqlite".into())
            .spawn(move || {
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
            }),
            acquire_timeout: DEFAULT_ACQUIRE_TIMEOUT,
        })
    }
}

impl fmt::Debug for SqliteDriver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SqliteDriver")
            .field("acquire_timeout", &self.acquire_timeout)
            .finish_non_exhaustive()
    }
}

impl Driver for SqliteDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        Box::pin(Acquire {
            inner: Arc::clone(&self.inner),
            deadline: Instant::now() + self.acquire_timeout,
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

/// What the driver and its connections share.
struct Inner {
    commands: mpsc::Sender<Command>,
    gate: Mutex<Gate>,
    // Cancellation will interrupt the running statement through it.
    #[allow(dead_code)]
    interrupt: Arc<InterruptHandle>,
}

impl Inner {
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
            .name("kiseri-sqlite-timer".into())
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
            return Poll::Ready(Ok(Box::new(SqliteConnection {
                inner: Arc::clone(&this.inner),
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

/// The one connection. Holding the value holds the connection; dropping it frees it.
struct SqliteConnection {
    inner: Arc<Inner>,
}

impl Drop for SqliteConnection {
    fn drop(&mut self) {
        lock(&self.inner.gate).busy = false;
        self.inner.wake_waiters();
    }
}

impl DatabaseConnection for SqliteConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        Box::pin(async move {
            let parameters = worker::to_sql_all(&query.parameters)?;
            let sql = query.sql.clone();
            let (reply, result) = oneshot::channel();
            self.inner.send(Box::new(move |connection| {
                reply.send(worker::run_query(connection, &sql, parameters));
            }))?;
            result.await.map_err(|_| worker_stopped())?
        })
    }

    fn stream_query<'a>(
        &'a mut self,
        query: &'a CompiledQuery,
        chunk_size: usize,
    ) -> BoxStream<'a, Result<QueryResult>> {
        Box::pin(QueryStream {
            inner: Arc::clone(&self.inner),
            request: Some(worker::to_sql_all(&query.parameters).map(|parameters| (query.sql.clone(), parameters))),
            chunk_size,
            receiver: None,
        })
    }
}

/// The rows of one statement, in chunks. The statement starts on the first poll; dropping the
/// stream drops the receiver, which stops the worker at its next chunk.
struct QueryStream {
    inner: Arc<Inner>,
    request: Option<Result<(String, Vec<SqlValue>)>>,
    chunk_size: usize,
    receiver: Option<Receiver<Result<QueryResult>>>,
}

impl Stream for QueryStream {
    type Item = Result<QueryResult>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        if let Some(request) = this.request.take() {
            let (sql, parameters) = match request {
                Ok(request) => request,
                Err(error) => return Poll::Ready(Some(Err(error))),
            };
            let (sender, receiver) = channel::bounded(STREAM_BUFFER_CHUNKS);
            let chunk_size = this.chunk_size;
            let sent = this.inner.send(Box::new(move |connection| {
                worker::run_stream(connection, &sql, parameters, chunk_size, &sender);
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
