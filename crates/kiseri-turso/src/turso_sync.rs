//! The handle that syncs a local file with a remote Turso database.
//!
//! `turso`'s sync client sleeps with the timer of tokio when it retries, and panics outside a tokio
//! runtime. Its calls therefore run on one thread of this crate's own, under a current-thread
//! runtime, and the caller waits for the answer without any runtime of its own.

use std::fmt;
use std::sync::{Arc, mpsc};
use std::thread;

use kiseri::{Error, Result};

use crate::oneshot;

/// The counters of a sync: the remote revision, the last push and pull times, the sizes of the logs,
/// and the bytes moved over the network.
///
/// Since v0.2.0.
#[doc(inline)]
pub use turso::sync::DatabaseSyncStats;

/// A unit of work for the sync thread, with the runtime it runs under.
type Job = Box<dyn FnOnce(&tokio::runtime::Runtime) + Send>;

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
                    job(&runtime);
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
/// unreachable server, is an [`Error::Driver`], because no statement failed. `pull` and
/// `checkpoint` wait for a write that is open on the file (a transaction held across the call), so
/// end your transactions first: while one stays open the call does not return.
///
/// Since v0.2.0.
///
/// [`TursoDriver::sync`]: crate::TursoDriver::sync
#[derive(Clone)]
pub struct TursoSync {
    database: turso::sync::Database,
    runner: Arc<Runner>,
}

impl TursoSync {
    pub(crate) fn new(database: turso::sync::Database, runner: Arc<Runner>) -> Self {
        Self { database, runner }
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
        let job: Job = Box::new(move |runtime| {
            reply.send(runtime.block_on(call(database)).map_err(map_sync_error));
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
        self.run(|database| async move { database.pull().await }).await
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

/// A failure of the sync client is not a statement the database rejected.
pub(crate) fn map_sync_error(error: turso::Error) -> Error {
    Error::Driver(Arc::new(error))
}
