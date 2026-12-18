//! The driver, its single connection, and the wait for it.

use std::fmt;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError, mpsc};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::{Duration, Instant};

use futures_core::Stream;
use kiseri::driver::{
    BoxFuture, BoxStream, CancelStrategy, DatabaseConnection, Driver, QueryResult, TransactionSettings,
};
use kiseri::{CompiledQuery, Error, Result};
use turso::{Connection, Value as SqlValue};
use zeroize::Zeroizing;

use crate::channel::{self, Receiver};
use crate::error::{map_error, worker_stopped};
use crate::oneshot;
use crate::sync::lock;
#[cfg(feature = "sync")]
use crate::turso_sync::{Runner, TursoSync};
use crate::worker::{self, Command};

/// How many chunks a stream buffers before the worker waits for the consumer.
const STREAM_BUFFER_CHUNKS: usize = 2;

/// The part of the message of a `commit` that follows an interrupted write inside a transaction.
const ABANDONED_WRITE: &str = "unfinished write statement was abandoned";

const DEFAULT_ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);
#[cfg(feature = "sync")]
const DEFAULT_PULL_TIMEOUT: Duration = Duration::from_secs(30);

/// The Turso driver: one connection to an embedded Turso database, owned by a dedicated thread.
///
/// Turso is Turso's Rust rewrite of SQLite, a library inside your process. The `turso` crate's
/// futures need no async runtime, but a statement that does no I/O never gives control back, so the
/// connection lives on its own `std::thread` and the driver sends it commands; a query's future waits
/// for the reply without blocking an async executor, and the crate needs no async runtime.
///
/// There is one connection, as in `kiseri-sqlite`: a second caller waits for it, and gets
/// [`Error::ConnectionBusy`] when the [acquire timeout](Self::acquire_timeout) (5 seconds by
/// default) passes first. The connection is free again as soon as the value that holds it is
/// dropped, including a future cancelled mid-query.
///
/// Transactions begin with a plain `begin`: the isolation level and access mode are ignored, as in
/// `kiseri-sqlite`. A connection dropped inside a transaction queues a `rollback` on the worker
/// before the next caller's commands. When a query's future or stream is dropped mid-flight, the
/// cancel strategy decides: `CancelQuery` and `KillSession` (an embedded database has no session to
/// kill, so both) call `Connection::interrupt` until the worker is done with the statement, and keep
/// the connection busy meanwhile; `IgnoreQuery` lets the statement finish.
///
/// Turso differs from SQLite in ways that reach a caller:
///
/// - Errors carry no result code: `DatabaseError::code` is `None`, and `kind` is read from the
///   message.
/// - An interrupted write inside a transaction rolls back that statement only and leaves the
///   transaction open; the later `commit` fails and ends it, and the driver reports
///   [`Error::TransactionAborted`].
/// - Turso runs the first statement of a text and drops the rest, so the driver refuses a text with
///   a second statement, as `kiseri-sqlite` does. A `create trigger` body may hold `;`.
///
/// Queries compile with the SQLite compiler: build the [`Kiseri`](kiseri::Kiseri) with
/// [`SqliteDialect::new(driver)`](crate::SqliteDialect).
///
/// ```no_run
/// use kiseri::Kiseri;
/// use kiseri_turso::SqliteDialect;
/// use kiseri_turso::TursoDriver;
///
/// # async fn run() -> kiseri::Result<()> {
/// let driver = TursoDriver::open("hogwarts.db").await?;
/// let db = Kiseri::new(SqliteDialect::new(driver));
/// let wizards = db.select_from("wizard").select_all().execute().await?;
/// # Ok(())
/// # }
/// ```
///
/// Since v0.2.0.
#[derive(Clone)]
pub struct TursoDriver {
    inner: Arc<Inner>,
    acquire_timeout: Duration,
}

impl TursoDriver {
    /// Opens the database file at `path`, creating it when it does not exist.
    ///
    /// Since v0.2.0.
    pub async fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::builder(path).build().await
    }

    /// Opens a private in-memory database. It lives as long as the driver and its clones.
    ///
    /// Since v0.2.0.
    pub async fn in_memory() -> Result<Self> {
        Self::open(":memory:").await
    }

    /// Starts a builder for the database at `path`; `":memory:"` is the in-memory database.
    ///
    /// Since v0.2.0.
    pub fn builder(path: impl AsRef<Path>) -> TursoDriverBuilder {
        TursoDriverBuilder {
            path: path.as_ref().to_path_buf(),
            encryption: None,
            mvcc: false,
            #[cfg(feature = "sync")]
            sync: None,
            #[cfg(feature = "sync")]
            pull_timeout: DEFAULT_PULL_TIMEOUT,
        }
    }

    /// Sets how long a caller waits for the connection before getting
    /// [`Error::ConnectionBusy`]. The default is 5 seconds. A timeout that `Instant` cannot add to
    /// the current time, such as `Duration::MAX`, waits 30 years.
    ///
    /// Since v0.2.0.
    pub fn acquire_timeout(mut self, timeout: Duration) -> Self {
        self.acquire_timeout = timeout;
        self
    }

    /// The handle that syncs this driver's file with its remote database, or `None` when the driver
    /// was not built with [`TursoDriverBuilder::sync`].
    ///
    /// Since v0.2.0.
    #[cfg(feature = "sync")]
    pub fn sync(&self) -> Option<TursoSync> {
        self.inner
            .sync
            .clone()
            .map(|(database, runner, pull_timeout)| TursoSync::new(database, runner, pull_timeout))
    }

    /// `keep` is the database object, which the worker thread holds beside the connection so both
    /// close together.
    fn from_parts(
        keep: Box<dyn std::any::Any + Send>,
        connection: turso::Connection,
        #[cfg(feature = "sync")] sync: Option<(turso::sync::Database, Arc<Runner>, Duration)>,
    ) -> Result<Self> {
        let interrupt = connection.clone();
        let (commands, receiver) = mpsc::channel::<Command>();
        let worker_gone = Arc::new(AtomicBool::new(false));
        let gone = WorkerGone(Arc::clone(&worker_gone));
        thread::Builder::new()
            .name("kiseri-turso".into())
            .spawn(move || {
                // Set on the way out, a panic included.
                let _gone = gone;
                // The database outlives its connection: both close when the last sender is dropped.
                let _database = keep;
                let mut connection = connection;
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
                in_transaction: AtomicBool::new(false),
                #[cfg(feature = "sync")]
                sync,
            }),
            acquire_timeout: DEFAULT_ACQUIRE_TIMEOUT,
        })
    }
}

/// Builds a [`TursoDriver`].
///
/// Since v0.2.0.
#[derive(Clone)]
pub struct TursoDriverBuilder {
    path: PathBuf,
    encryption: Option<(String, Zeroizing<String>)>,
    mvcc: bool,
    #[cfg(feature = "sync")]
    sync: Option<(String, String)>,
    #[cfg(feature = "sync")]
    pull_timeout: Duration,
}

/// The number of hex digits the key of `cipher` has, for a cipher the engine knows (it reads the
/// names case-insensitively, and with `-` or `_` between the parts).
fn key_digits(cipher: &str) -> Option<usize> {
    match cipher.to_ascii_lowercase().replace(['-', '_'], "").as_str() {
        "aes128gcm" | "aegis128l" | "aegis128x2" | "aegis128x4" => Some(32),
        "aes256gcm" | "aegis256" | "aegis256x2" | "aegis256x4" => Some(64),
        _ => None,
    }
}

/// Refuses a key the engine would reject, before the engine sees it: the engine's own message names
/// the character that failed and its position. The message here is fixed and never holds a part of
/// the key. An unknown cipher is left to the engine, which names the cipher and not the key.
fn check_key(cipher: &str, hex_key: &str) -> Result<()> {
    // The engine trims the key too, so a trailing newline from a file is fine.
    let digits = hex_key.trim();
    let message = if digits.is_empty()
        || !digits.len().is_multiple_of(2)
        || !digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        "the encryption key must be hex digits, two for each byte"
    } else if key_digits(cipher).is_some_and(|length| length != digits.len()) {
        "the encryption key has the wrong length for the cipher: 32 hex digits for a 128-bit cipher, 64 for a 256-bit one"
    } else {
        return Ok(());
    };
    Err(Error::Driver(Arc::new(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        message,
    ))))
}

impl TursoDriverBuilder {
    /// Encrypts the database file at rest with `cipher`, keyed by `hex_key`.
    ///
    /// The ciphers are `aegis128l`, `aegis128x2`, `aegis128x4`, `aegis256`, `aegis256x2`,
    /// `aegis256x4`, `aes128gcm`, and `aes256gcm`; a 128-bit cipher takes a key of 32 hex digits and a
    /// 256-bit cipher one of 64. The cipher stays a string, and the engine checks it, so a cipher Turso
    /// adds needs no release here. Every problem (an unknown cipher, a key of the wrong length or not
    /// hex, a key that does not open the file, a file written with another cipher) is an error from
    /// [`build`](Self::build), never from a later query.
    ///
    /// Turso calls encryption experimental: the file header is not encrypted, a key cannot be
    /// rotated, and a plain database cannot be encrypted in place, so create the file encrypted. Turso
    /// does not store the key, so keep it elsewhere. The builder's `Debug` output leaves the key out,
    /// and no error of this crate carries it.
    ///
    /// The key is checked before it reaches the engine (hex digits only, in whole bytes, with the
    /// length the cipher needs), and a bad one fails with a fixed message that holds no part of it.
    ///
    /// The builder wipes the key from memory when it is dropped without `build`. `build` moves the
    /// key string to the engine without a second copy, and the engine does not wipe the copies it
    /// keeps (a bug upstream, tursodatabase/turso#12841). The caller's own copy (the `String` or
    /// `&str` passed in) is the caller's to wipe, so the key can outlive the builder in the memory
    /// of the process.
    ///
    /// Since v0.2.0.
    pub fn encryption(mut self, cipher: impl Into<String>, hex_key: impl Into<String>) -> Self {
        self.encryption = Some((cipher.into(), Zeroizing::new(hex_key.into())));
        self
    }

    /// Opens the file with Turso's multi-version concurrency control when `enabled`
    /// (`pragma journal_mode = 'mvcc'`), so connections can write at the same time with
    /// `begin concurrent`, which you send as raw SQL; `kiseri` begins its own transactions with a
    /// plain `begin`.
    ///
    /// The mode is stored in the file: it stays MVCC when reopened without this option, and no stock
    /// SQLite can read it. Two concurrent writers that touch the same row get an `Error::Database`
    /// of kind `Other` with the message `Write-write conflict`, and the losing transaction is gone.
    /// Without this option a `begin concurrent` fails.
    ///
    /// Since v0.2.0.
    pub fn mvcc(mut self, enabled: bool) -> Self {
        self.mvcc = enabled;
        self
    }

    /// Sets how long [`TursoSync::pull`] waits before it gives up and returns an error. The default
    /// is 30 seconds. The wait covers the download and the wait for a write that is open on the
    /// file. A timeout that cannot be added to the current time, such as `Duration::MAX`, means no
    /// bound.
    ///
    /// Since v0.2.0.
    #[cfg(feature = "sync")]
    pub fn pull_timeout(mut self, timeout: Duration) -> Self {
        self.pull_timeout = timeout;
        self
    }

    /// Makes the file a replica of the Turso database at `remote_url` (`https://`, `http://`,
    /// `libsql://`, or `turso://`), authenticated with `auth_token`. If the file is empty, `build`
    /// downloads the remote database into it. [`TursoDriver::sync`] then returns the handle that
    /// pushes and pulls.
    ///
    /// A synced file cannot also be [`encryption`](Self::encryption) or [`mvcc`](Self::mvcc): `build`
    /// fails for the combination. The token is a secret: the builder's `Debug` output leaves it and
    /// the URL out, and no error of this crate carries them. Turso calls its sync a beta.
    ///
    /// ```no_run
    /// # async fn run() -> kiseri::Result<()> {
    /// use kiseri_turso::TursoDriver;
    ///
    /// let token = std::env::var("TURSO_AUTH_TOKEN").expect("a Turso auth token");
    /// let driver = TursoDriver::builder("hogwarts.db")
    ///     .sync("libsql://hogwarts-albus.turso.io", token)
    ///     .build()
    ///     .await?;
    /// let sync = driver.sync().expect("built with sync");
    /// sync.pull().await?;
    /// // ... run queries through the driver, then send them:
    /// sync.push().await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// Since v0.2.0.
    #[cfg(feature = "sync")]
    pub fn sync(mut self, remote_url: impl Into<String>, auth_token: impl Into<String>) -> Self {
        self.sync = Some((remote_url.into(), auth_token.into()));
        self
    }

    /// Opens the database and starts the driver's worker thread. The engine needs no runtime to open
    /// a file.
    ///
    /// Since v0.2.0.
    pub async fn build(self) -> Result<TursoDriver> {
        let path = self.path.to_str().ok_or_else(|| {
            Error::Driver(Arc::new(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "the database path is not valid UTF-8",
            )))
        })?;
        #[cfg(feature = "sync")]
        if let Some((remote_url, auth_token)) = self.sync {
            if self.encryption.is_some() || self.mvcc {
                return Err(Error::Driver(Arc::new(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "a synced database cannot also be encrypted or use MVCC",
                ))));
            }
            let database = turso::sync::Builder::new_remote(path)
                .with_remote_url(remote_url)
                .with_auth_token(auth_token)
                .build()
                .await
                .map_err(crate::turso_sync::map_sync_error)?;
            let connection = database.connect().await.map_err(map_error)?;
            let runner = Runner::start()?;
            return TursoDriver::from_parts(
                Box::new(database.clone()),
                connection,
                Some((database, runner, self.pull_timeout)),
            );
        }
        let mut builder = turso::Builder::new_local(path);
        if let Some((cipher, mut hexkey)) = self.encryption {
            check_key(&cipher, &hexkey)?;
            // The key moves to the engine as it is, so this crate makes no second copy.
            builder = builder
                .experimental_encryption(true)
                .with_encryption(turso::EncryptionOpts {
                    cipher,
                    hexkey: std::mem::take(&mut *hexkey),
                });
        }
        let database = builder.build().await.map_err(map_error)?;
        let connection = database.connect().map_err(map_error)?;
        if self.mvcc {
            let rows = connection
                .pragma_update("journal_mode", "'mvcc'")
                .await
                .map_err(map_error)?;
            let mode = rows.first().and_then(|row| row.get_value(0).ok());
            if !matches!(mode, Some(turso::Value::Text(mode)) if mode.eq_ignore_ascii_case("mvcc")) {
                return Err(Error::Driver(Arc::new(std::io::Error::other(
                    "Turso did not switch the database to MVCC",
                ))));
            }
        }
        TursoDriver::from_parts(
            Box::new(database),
            connection,
            #[cfg(feature = "sync")]
            None,
        )
    }
}

impl TursoDriverBuilder {
    fn sync_configured(&self) -> bool {
        #[cfg(feature = "sync")]
        return self.sync.is_some();
        #[cfg(not(feature = "sync"))]
        false
    }
}

impl fmt::Debug for TursoDriverBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TursoDriverBuilder")
            .field("path", &self.path)
            .field("cipher", &self.encryption.as_ref().map(|(cipher, _)| cipher))
            .field("mvcc", &self.mvcc)
            .field("sync", &self.sync_configured())
            .finish()
    }
}

impl fmt::Debug for TursoDriver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TursoDriver")
            .field("acquire_timeout", &self.acquire_timeout)
            .finish_non_exhaustive()
    }
}

impl Driver for TursoDriver {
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

/// Whether the connection is inside a transaction. A connection that cannot say is not.
fn in_transaction(connection: &Connection) -> bool {
    !connection.is_autocommit().unwrap_or(true)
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
    /// A clone of the worker's connection, for `interrupt`, which is safe to call from another thread.
    interrupt: Connection,
    /// The last sequence number handed to a command.
    next_seq: AtomicU64,
    /// Commands up to this sequence number that have not started are skipped.
    cancelled_upto: AtomicU64,
    /// The highest sequence number whose command the worker has finished.
    finished: AtomicU64,
    /// Set when the worker thread has ended; its commands then never run, so `finished` never
    /// advances again.
    worker_gone: Arc<AtomicBool>,
    /// Whether the connection was inside a transaction when the last command finished.
    in_transaction: AtomicBool,
    /// The sync client of a database opened with [`TursoDriverBuilder::sync`].
    #[cfg(feature = "sync")]
    sync: Option<(turso::sync::Database, Arc<Runner>, Duration)>,
}

impl Inner {
    fn next_seq(&self) -> u64 {
        self.next_seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Worker side, before running a command: whether a cancel already covers it.
    fn is_cancelled(&self, seq: u64) -> bool {
        self.cancelled_upto.load(Ordering::SeqCst) >= seq
    }

    /// Worker side, after running a command and before replying: records what the caller may ask
    /// next (is the transaction still open) and that the command is done.
    fn finish(&self, seq: u64, connection: &Connection) {
        self.in_transaction.store(in_transaction(connection), Ordering::SeqCst);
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
            .name("kiseri-turso-timer".into())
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
            return Poll::Ready(Ok(Box::new(TursoConnection {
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

/// The one connection. Holding the value holds the connection; dropping it frees it.
struct TursoConnection {
    inner: Arc<Inner>,
    /// A `begin` was sent and no `commit` or `rollback` has completed since.
    in_transaction: bool,
    /// The sequence number of the latest command this connection sent.
    last_seq: u64,
}

impl TursoConnection {
    /// Runs one statement that takes no parameters and returns no rows, on the worker.
    async fn run_statement(&mut self, sql: &'static str) -> Result<()> {
        let seq = self.inner.next_seq();
        self.last_seq = seq;
        let inner = Arc::clone(&self.inner);
        let (reply, result) = oneshot::channel();
        self.inner.send(Box::new(move |connection| {
            let outcome = if inner.is_cancelled(seq) {
                Err(Error::Cancelled)
            } else {
                worker::run_query(connection, sql, Vec::new()).map(drop)
            };
            inner.finish(seq, connection);
            reply.send(outcome);
        }))?;
        result.await.map_err(|_| worker_stopped())?
    }
}

impl Drop for TursoConnection {
    fn drop(&mut self) {
        if self.in_transaction {
            // Queued before the gate opens, so the next holder's commands run after it. The worker
            // checks the transaction state itself: a transaction that Turso already ended needs
            // nothing.
            let inner = Arc::clone(&self.inner);
            let _ = self.inner.send(Box::new(move |connection| {
                if in_transaction(connection) {
                    let _ = worker::block_on(connection.execute("rollback", ()));
                }
                inner.in_transaction.store(in_transaction(connection), Ordering::SeqCst);
            }));
        }
        lock(&self.inner.gate).busy = false;
        self.inner.wake_waiters();
    }
}

impl DatabaseConnection for TursoConnection {
    fn execute_query<'a>(&'a mut self, query: &'a CompiledQuery) -> BoxFuture<'a, Result<QueryResult>> {
        Box::pin(async move {
            let parameters = worker::to_sql_all(&query.parameters)?;
            let sql = query.sql.clone();
            let seq = self.inner.next_seq();
            self.last_seq = seq;
            let inner = Arc::clone(&self.inner);
            let (reply, result) = oneshot::channel();
            self.inner.send(Box::new(move |connection| {
                let outcome = if inner.is_cancelled(seq) {
                    Err(Error::Cancelled)
                } else {
                    worker::run_query(connection, &sql, parameters)
                };
                inner.finish(seq, connection);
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
            request: Some(worker::to_sql_all(&query.parameters).map(|parameters| (query.sql.clone(), parameters))),
            chunk_size,
            receiver: None,
        })
    }

    /// `settings` is ignored: the isolation level and access mode have no plain `begin` form here, as
    /// in `kiseri-sqlite`.
    fn begin_transaction(&mut self, _settings: TransactionSettings) -> BoxFuture<'_, Result<()>> {
        // Marked before the statement is sent: a future dropped half-way still gets a rollback.
        self.in_transaction = true;
        Box::pin(self.run_statement("begin"))
    }

    fn commit_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            if self.transaction_ended() {
                self.in_transaction = false;
                return Err(Error::TransactionAborted);
            }
            match self.run_statement("commit").await {
                Ok(()) => {
                    self.in_transaction = false;
                    Ok(())
                }
                // Turso abandons a write that was interrupted inside a transaction and refuses the
                // commit that follows; the transaction cannot commit, so say so as Postgres does.
                // The connection's own `rollback` on drop finishes it.
                Err(Error::Database(error)) if error.message().contains(ABANDONED_WRITE) => {
                    Err(Error::TransactionAborted)
                }
                Err(error) => Err(error),
            }
        })
    }

    fn rollback_transaction(&mut self) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let result = self.run_statement("rollback").await;
            // A rollback that fails because Turso already ended the transaction is the same end.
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
            .name("kiseri-turso-cancel".into())
            .spawn(move || {
                // An interrupt only reaches a statement that is running, and the worker may not have
                // started this one yet, so repeat it until the worker reports the command finished
                // or is gone, because a dead worker never will.
                while inner.finished.load(Ordering::SeqCst) < seq
                    && !inner.worker_gone.load(Ordering::SeqCst)
                    && Arc::strong_count(&inner) > 2
                {
                    let _ = inner.interrupt.interrupt();
                    thread::sleep(Duration::from_millis(5));
                }
                drop(self);
            });
    }

    fn transaction_ended(&self) -> bool {
        self.in_transaction && !self.inner.in_transaction.load(Ordering::SeqCst)
    }
}

/// The rows of one statement, in chunks. The statement starts on the first poll; dropping the
/// stream drops the receiver, which stops the worker at its next chunk.
struct QueryStream {
    inner: Arc<Inner>,
    seq: u64,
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
            let (inner, seq) = (Arc::clone(&this.inner), this.seq);
            let sent = this.inner.send(Box::new(move |connection| {
                if inner.is_cancelled(seq) {
                    let _ = sender.send(Err(Error::Cancelled));
                } else {
                    worker::run_stream(connection, &sql, parameters, chunk_size, &sender);
                }
                // Before the sender drops, so a consumer that sees the stream end or fail already
                // finds the transaction state.
                inner.finish(seq, connection);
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
    fn the_builder_keeps_the_encryption_key_in_wiped_memory() {
        let key = "a".repeat(64);
        let builder = TursoDriver::builder("hogwarts.db").encryption("aegis256", key.as_str());
        let held: &Zeroizing<String> = &builder.encryption.as_ref().expect("a key is set").1;
        assert_eq!(held.as_str(), key);
        assert!(!format!("{builder:?}").contains(&key));
    }

    #[test]
    fn a_cancel_thread_ends_when_the_worker_is_gone() {
        let driver = worker::block_on(TursoDriver::in_memory()).expect("opens");
        let inner = Arc::clone(&driver.inner);
        // `resume_unwind` ends the worker thread without printing a panic message.
        inner
            .send(Box::new(|_| std::panic::resume_unwind(Box::new("worker killed"))))
            .expect("the worker is running");
        assert!(wait_for(|| inner.worker_gone.load(Ordering::SeqCst)), "the worker ends");

        // A connection whose statement was sent and never finished.
        lock(&inner.gate).busy = true;
        let seq = inner.next_seq();
        let connection = TursoConnection {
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

    const ENDLESS: &str = "with recursive c(x) as (select 1 union all select x + 1 from c) select count(*) from c";

    fn compiled(sql: &'static str) -> CompiledQuery {
        use kiseri::operation_node::{RawNode, RootNode};
        CompiledQuery {
            sql: sql.to_owned(),
            parameters: Vec::new(),
            query: RootNode::Raw(RawNode::new(sql, Vec::new())),
            query_id: kiseri::QueryId::new(),
        }
    }

    /// Interrupts the connection once, a little after the caller starts waiting for a statement.
    fn interrupt_soon(inner: &Arc<Inner>) {
        let inner = Arc::clone(inner);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            inner.interrupt.interrupt().expect("interrupts");
        });
    }

    #[test]
    fn an_interrupted_statement_is_a_cancel_and_the_connection_works_after() {
        let driver = worker::block_on(TursoDriver::in_memory()).expect("opens");
        worker::block_on(async {
            let mut connection = driver.acquire_connection().await.expect("acquires");
            interrupt_soon(&driver.inner);
            let result = connection.execute_query(&compiled(ENDLESS)).await;
            assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
            let result = connection
                .execute_query(&compiled("select 1 as one"))
                .await
                .expect("still works");
            assert_eq!(result.rows.len(), 1);
        });
    }

    #[test]
    fn a_commit_after_an_interrupted_write_is_aborted() {
        let driver = worker::block_on(TursoDriver::in_memory()).expect("opens");
        worker::block_on(async {
            let mut connection = driver.acquire_connection().await.expect("acquires");
            connection
                .execute_query(&compiled("create table spell (id integer primary key, name text)"))
                .await
                .unwrap();
            connection
                .begin_transaction(TransactionSettings::default())
                .await
                .unwrap();
            interrupt_soon(&driver.inner);
            let write = compiled(
                "insert into spell (name) select 'Lumos' from (with recursive c(x) as (select 1 union all select x + 1 from c) select x from c)",
            );
            let result = connection.execute_query(&write).await;
            assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
            let commit = connection.commit_transaction().await;
            assert!(matches!(commit, Err(Error::TransactionAborted)), "{commit:?}");
            // Dropping the connection rolls the rest back, and the next holder starts clean.
            drop(connection);
            let mut connection = driver.acquire_connection().await.expect("acquires");
            let rows = connection
                .execute_query(&compiled("select id from spell"))
                .await
                .unwrap();
            assert!(rows.rows.is_empty());
            connection
                .begin_transaction(TransactionSettings::default())
                .await
                .unwrap();
            connection.commit_transaction().await.unwrap();
        });
    }
}
