//! The libSQL dialect: SQLite's compiler and introspector, and an adapter of its own that locks the
//! migrator with a row.

use std::sync::Arc;
use std::time::{Duration, Instant};

use kiseri::dialect::{Dialect, DialectAdapter};
use kiseri::driver::{BoxFuture, CancelStrategy, Driver, NoDriver};
use kiseri::introspection::{DatabaseIntrospector, query};
use kiseri::migration::MigrationError;
use kiseri::query_compiler::QueryCompiler;
use kiseri::sql::AssertSqlSafe;
use kiseri::{QueryCreator, Result};
use kiseri_sqlite::{SqliteIntrospector, SqliteQueryCompiler};

// The lock table is `kiseri_migration_lock`, which the SQLite introspector leaves out of `get_tables`.
// The statements are literals because `query` takes only `'static` text.
const CREATE_LOCK_TABLE: &str =
    "create table if not exists kiseri_migration_lock (id integer primary key, locked_at integer not null)";
const SEED_LOCK_ROW: &str = "insert or ignore into kiseri_migration_lock (id, locked_at) values (1, 0)";
/// Takes the lock when it is free, or when its holder has not released it for an hour (3600 seconds,
/// `LOCK_TIMEOUT`): the server's clock decides, so the clients' clocks do not matter.
const TAKE_LOCK: &str = "update kiseri_migration_lock set locked_at = unixepoch() \
    where id = 1 and (locked_at = 0 or locked_at < unixepoch() - 3600) returning id";
const RELEASE_LOCK: &str = "update kiseri_migration_lock set locked_at = 0 where id = 1";

/// How long a migrator waits for the lock, and how old a lock must be before the next run takes it
/// over: one hour, as the Postgres adapter waits.
const LOCK_TIMEOUT: Duration = Duration::from_secs(60 * 60);
/// How long a migrator sleeps between attempts.
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// The adapter of a remote libSQL database. It supports `returning` and transactional DDL as SQLite
/// does, and it serializes migrators with a lock row: the migrator holds one connection per run, and
/// every run of a remote database can come from another process.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LibsqlAdapter;

impl DialectAdapter for LibsqlAdapter {
    fn supports_returning(&self) -> bool {
        true
    }

    fn supports_transactional_ddl(&self) -> bool {
        true
    }

    /// Takes the one row of `kiseri_migration_lock` with a conditional `update`, polling every
    /// 100 ms for at most an hour. A lock that was taken more than an hour ago belongs to a run that
    /// died, and the next run takes it over. The lock is a row, not a session lock, because a libSQL
    /// stream ends on its own after 10 idle seconds and holds nothing for the migrator.
    ///
    /// The statements run in autocommit on the migrator's connection, before its transaction begins
    /// and after it ends, so the lock is visible to other runs for the whole migration.
    fn acquire_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            query(db, AssertSqlSafe(CREATE_LOCK_TABLE), Vec::new()).await?;
            query(db, AssertSqlSafe(SEED_LOCK_ROW), Vec::new()).await?;
            let started = Instant::now();
            loop {
                if !query(db, AssertSqlSafe(TAKE_LOCK), Vec::new()).await?.is_empty() {
                    return Ok(());
                }
                if started.elapsed() >= LOCK_TIMEOUT {
                    return Err(MigrationError::LockTimeout {
                        waited: started.elapsed(),
                    }
                    .into());
                }
                tokio::time::sleep(POLL_INTERVAL).await;
            }
        })
    }

    fn release_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move { query(db, AssertSqlSafe(RELEASE_LOCK), Vec::new()).await.map(drop) })
    }
}

/// The dialect that runs Kiseri queries on a remote libSQL database: the SQLite compiler and
/// introspector (from `kiseri-sqlite`, without its driver), an adapter of its own, and the driver it
/// is given.
///
/// ```no_run
/// use kiseri::Kiseri;
/// use kiseri_libsql::{LibsqlDialect, LibsqlDriver};
///
/// # async fn run() -> kiseri::Result<()> {
/// let driver = LibsqlDriver::connect("http://127.0.0.1:8080", "").await?;
/// let db = Kiseri::new(LibsqlDialect::new(driver));
/// let wizards = db.select_from("wizard").select_all().execute().await?;
/// # Ok(())
/// # }
/// ```
///
/// Since v0.2.0.
#[derive(Clone)]
pub struct LibsqlDialect {
    driver: Arc<dyn Driver>,
    cancel_strategy: CancelStrategy,
}

impl LibsqlDialect {
    /// A dialect that runs queries through `driver`.
    ///
    /// Since v0.2.0.
    pub fn new(driver: impl Driver + 'static) -> Self {
        Self {
            driver: Arc::new(driver),
            cancel_strategy: CancelStrategy::default(),
        }
    }

    /// Sets the cancel strategy for a query whose future is dropped. A libSQL connection has no way
    /// to leave a statement running, so every strategy discards the connection.
    ///
    /// Since v0.2.0.
    pub fn cancel_strategy(mut self, strategy: CancelStrategy) -> Self {
        self.cancel_strategy = strategy;
        self
    }

    /// A dialect with no driver: it compiles queries but cannot run them.
    ///
    /// Since v0.2.0.
    pub fn compile_only() -> Self {
        Self::new(NoDriver)
    }
}

impl std::fmt::Debug for LibsqlDialect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibsqlDialect").finish_non_exhaustive()
    }
}

impl Dialect for LibsqlDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        Arc::new(SqliteQueryCompiler)
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(LibsqlAdapter)
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        Arc::new(SqliteIntrospector)
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        Arc::clone(&self.driver)
    }

    fn default_cancel_strategy(&self) -> CancelStrategy {
        self.cancel_strategy
    }
}
