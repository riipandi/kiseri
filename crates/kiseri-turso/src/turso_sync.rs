//! The handle that syncs a local file with a remote Turso database.
//!
//! `turso`'s sync client sleeps with the timer of tokio when it retries, and panics outside a tokio
//! runtime. Its calls therefore run on one thread of this crate's own, under a current-thread
//! runtime, and the caller waits for the answer without any runtime of its own.

use std::fmt;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use kiseri::{Error, Result};

use crate::oneshot;

/// The counters of a sync: the remote revision, the last push and pull times, the sizes of the logs,
/// and the bytes moved over the network.
///
/// Since v0.2.0.
#[doc(inline)]
pub use turso::sync::DatabaseSyncStats;

/// A unit of work for the sync thread. `Some` runs it; `None` turns it down because a pull that timed
/// out is still running.
type Job = Box<dyn FnOnce(Option<&Context<'_>>) + Send>;

/// What a job runs under: the runtime of the sync thread, and the jobs waiting behind it.
struct Context<'a> {
    runtime: &'a tokio::runtime::Runtime,
    queue: &'a mpsc::Receiver<Job>,
}

impl Context<'_> {
    /// Turns down every job that is waiting.
    fn reject_queued(&self) {
        while let Ok(job) = self.queue.try_recv() {
            job(None);
        }
    }
}

/// How often a pull that timed out turns down the calls queued behind it.
const REJECT_INTERVAL: Duration = Duration::from_millis(25);

/// The thread that runs the sync client's calls. It ends when the last handle to it is dropped.
pub(crate) struct Runner {
    jobs: mpsc::Sender<Job>,
}

impl Runner {
    pub(crate) fn start() -> Result<Arc<Self>> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .map_err(|error| Error::Driver(Arc::new(error)))?;
        let (jobs, receiver) = mpsc::channel::<Job>();
        thread::Builder::new()
            .name("kiseri-turso-sync".into())
            .spawn(move || {
                while let Ok(job) = receiver.recv() {
                    job(Some(&Context {
                        runtime: &runtime,
                        queue: &receiver,
                    }));
                }
            })
            .map_err(|error| Error::Driver(Arc::new(error)))?;
        Ok(Arc::new(Self { jobs }))
    }
}

/// Syncing a local Turso file with a remote Turso database, from [`TursoDriver::sync`].
///
/// The file stays the database: queries run on it as on any other `TursoDriver` file, and nothing is
/// sent until you call [`push`](Self::push). `push` sends the local changes as logical statements, so
/// when two replicas change the same row the last push wins. [`pull`](Self::pull) brings the remote
/// changes in. Turso calls its sync a beta.
///
/// The calls run one at a time on a thread of their own, so they work under any async runtime or
/// none. Dropping the future of a call does not cancel it. A failure of the sync client, such as an
/// unreachable server, is an [`Error::Driver`], because no statement failed.
///
/// `pull` and `checkpoint` wait for a write that is open on the file (a transaction held across the
/// call), so end your transactions first. A `pull` gives up after the
/// [pull timeout](crate::TursoDriverBuilder::pull_timeout) (30 seconds by default) with an
/// [`Error::Driver`] that says so. The sync client cannot be stopped halfway, so the `pull` keeps
/// running on the sync thread until it ends, and meanwhile every sync call, a new `pull` included,
/// fails at once with an [`Error::Driver`] saying a pull is still running. Once the write that held
/// it up ends, the `pull` finishes and the calls work again. A `checkpoint` has no timeout of its
/// own: while a write stays open it does not return.
///
/// Since v0.2.0.
///
/// [`TursoDriver::sync`]: crate::TursoDriver::sync
#[derive(Clone)]
pub struct TursoSync {
    database: turso::sync::Database,
    runner: Arc<Runner>,
    pull_timeout: Duration,
}

impl TursoSync {
    pub(crate) fn new(database: turso::sync::Database, runner: Arc<Runner>, pull_timeout: Duration) -> Self {
        Self {
            database,
            runner,
            pull_timeout,
        }
    }

    /// Runs `call` on the sync thread and waits for its answer.
    async fn run<T, F, Fut>(&self, call: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(turso::sync::Database) -> Fut + Send + 'static,
        Fut: Future<Output = turso::Result<T>>,
    {
        let database = self.database.clone();
        let (reply, answer) = oneshot::channel();
        let job: Job = Box::new(move |context| match context {
            Some(context) => reply.send(context.runtime.block_on(call(database)).map_err(map_sync_error)),
            None => reply.send(Err(pull_still_running())),
        });
        self.runner.jobs.send(job).map_err(|_| crate::error::worker_stopped())?;
        answer.await.map_err(|_| crate::error::worker_stopped())?
    }

    /// Sends the local changes to the remote database.
    ///
    /// Since v0.2.0.
    pub async fn push(&self) -> Result<()> {
        self.run(|database| async move { database.push().await }).await
    }

    /// Fetches the remote changes and applies them to the local file. Returns whether anything was
    /// applied.
    ///
    /// Since v0.2.0.
    pub async fn pull(&self) -> Result<bool> {
        let database = self.database.clone();
        let timeout = self.pull_timeout;
        let (reply, answer) = oneshot::channel();
        let job: Job = Box::new(move |context| {
            let Some(context) = context else {
                return reply.send(Err(pull_still_running()));
            };
            context.runtime.block_on(async {
                let mut pull = Box::pin(database.pull());
                match tokio::time::timeout(timeout, pull.as_mut()).await {
                    Ok(result) => reply.send(result.map_err(map_sync_error)),
                    Err(_) => {
                        reply.send(Err(pull_timed_out(timeout)));
                        // The pull cannot be stopped halfway, so it runs to its end; the calls that
                        // queue up meanwhile are turned down instead of waiting behind it.
                        while tokio::time::timeout(REJECT_INTERVAL, pull.as_mut()).await.is_err() {
                            context.reject_queued();
                        }
                        context.reject_queued();
                    }
                }
            });
        });
        self.runner.jobs.send(job).map_err(|_| crate::error::worker_stopped())?;
        answer.await.map_err(|_| crate::error::worker_stopped())?
    }

    /// Checkpoints the local file's write-ahead log, so the log does not grow without bound.
    ///
    /// Since v0.2.0.
    pub async fn checkpoint(&self) -> Result<()> {
        self.run(|database| async move { database.checkpoint().await }).await
    }

    /// Counters of the sync: the revision, the last push and pull times, the log sizes, and the bytes
    /// moved over the network.
    ///
    /// Since v0.2.0.
    pub async fn stats(&self) -> Result<DatabaseSyncStats> {
        self.run(|database| async move { database.stats().await }).await
    }
}

impl fmt::Debug for TursoSync {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TursoSync").finish_non_exhaustive()
    }
}

fn pull_timed_out(timeout: Duration) -> Error {
    Error::Driver(Arc::new(std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        format!(
            "the pull did not finish within {timeout:?}: a write left open on the file, or a slow server, holds it up; it keeps running, and sync calls fail until it ends"
        ),
    )))
}

fn pull_still_running() -> Error {
    Error::Driver(Arc::new(std::io::Error::new(
        std::io::ErrorKind::WouldBlock,
        "a pull that timed out is still running, held up by a write left open on the file or a slow server; end the write and try again",
    )))
}

/// A failure of the sync client is not a statement the database rejected.
pub(crate) fn map_sync_error(error: turso::Error) -> Error {
    Error::Driver(Arc::new(error))
}
