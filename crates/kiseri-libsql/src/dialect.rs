//! The libSQL dialect: SQLite's compiler and introspector, and an adapter of its own that locks the
//! migrator with a row.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};

use kiseri::dialect::{Dialect, DialectAdapter};
use kiseri::driver::{BoxFuture, CancelStrategy, Driver, NoDriver};
use kiseri::introspection::{DatabaseIntrospector, query};
use kiseri::migration::MigrationError;
use kiseri::query_compiler::QueryCompiler;
use kiseri::sql::AssertSqlSafe;
use kiseri::{QueryCreator, Result, Value};
use kiseri_sqlite::{SqliteIntrospector, SqliteQueryCompiler};

// The lock table is `kiseri_migration_lock`, which the SQLite introspector leaves out of `get_tables`.
// The statements are literals because `query` takes only `'static` text.
const CREATE_LOCK_TABLE: &str = "create table if not exists kiseri_migration_lock \
    (id integer primary key, locked_at integer not null, locked_by text)";
const SEED_LOCK_ROW: &str = "insert or ignore into kiseri_migration_lock (id, locked_at) values (1, 0)";
/// Takes the lock when it is free, or when its holder has not renewed it for an hour (3600 seconds,
/// `LOCK_TIMEOUT`): the server's clock decides, so the clients' clocks do not matter. The owner
/// is the adapter's id, so only the run that took the lock can release it.
const TAKE_LOCK: &str = "update kiseri_migration_lock set locked_at = unixepoch(), locked_by = ? \
    where id = 1 and (locked_at = 0 or locked_at < unixepoch() - 3600) returning id";
/// Frees the lock only while the caller still owns it: a run whose lock went stale and was taken
/// over must not free the new owner's lock.
const RELEASE_LOCK: &str =
    "update kiseri_migration_lock set locked_at = 0, locked_by = null where id = 1 and locked_by = ?";

/// How long a migrator waits for the lock, and how old a lock must be before the next run takes it
/// over: one hour, as the Postgres adapter waits.
const LOCK_TIMEOUT: Duration = Duration::from_secs(60 * 60);
/// The first pause between attempts, which doubles up to [`MAX_POLL_INTERVAL`].
const MIN_POLL_INTERVAL: Duration = Duration::from_millis(250);
const MAX_POLL_INTERVAL: Duration = Duration::from_secs(2);

/// A random 64-bit number from the standard library's per-process random hash keys; no
/// dependency is needed, and none of its uses is a secret.
fn random_u64() -> u64 {
    RandomState::new().build_hasher().finish()
}

/// The pause before attempt number `attempt` (counted from 0): 250 ms, doubling up to 2 s, then
/// cut to a random point in its upper half, so waiting migrators do not poll in step.
fn poll_pause(attempt: u32, random: u64) -> Duration {
    let base = MIN_POLL_INTERVAL
        .saturating_mul(1u32.checked_shl(attempt).unwrap_or(u32::MAX))
        .min(MAX_POLL_INTERVAL);
    let half = base / 2;
    half + half.mul_f64((random >> 11) as f64 / (1u64 << 53) as f64)
}

/// The adapter of a remote libSQL database. It supports `returning` and transactional DDL as SQLite
/// does, and it serializes migrators with a lock row: the migrator holds one connection per run, and
/// every run of a remote database can come from another process.
#[derive(Debug)]
pub(crate) struct LibsqlAdapter {
    /// Written to the lock row when this adapter takes the lock; the release checks it. Random per
    /// adapter, so two processes never share one.
    owner: String,
}

impl LibsqlAdapter {
    pub(crate) fn new() -> Self {
        Self {
            owner: format!("{:016x}{:016x}", random_u64(), random_u64()),
        }
    }
}

impl DialectAdapter for LibsqlAdapter {
    fn supports_returning(&self) -> bool {
        true
    }

    fn supports_transactional_ddl(&self) -> bool {
        true
    }

    /// Takes the one row of `kiseri_migration_lock` with a conditional `update`, polling with a
    /// pause that grows from 250 ms to 2 s (jittered) for at most an hour. A lock that was taken
    /// more than an hour ago belongs to a run that died, and the next run takes it over. The lock is a
    /// row, not a session lock, because a libSQL stream ends on its own after 10 idle seconds and
    /// holds nothing for the migrator.
    ///
    /// The statements run in autocommit on the migrator's connection, before its transaction begins
    /// and after it ends, so the lock is visible to other runs for the whole migration.
    fn acquire_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            query(db, AssertSqlSafe(CREATE_LOCK_TABLE), Vec::new()).await?;
            query(db, AssertSqlSafe(SEED_LOCK_ROW), Vec::new()).await?;
            let started = Instant::now();
            let mut attempt = 0u32;
            loop {
                let owner = vec![Value::from(self.owner.as_str())];
                if !query(db, AssertSqlSafe(TAKE_LOCK), owner).await?.is_empty() {
                    return Ok(());
                }
                if started.elapsed() >= LOCK_TIMEOUT {
                    return Err(MigrationError::LockTimeout {
                        waited: started.elapsed(),
                    }
                    .into());
                }
                tokio::time::sleep(poll_pause(attempt, random_u64())).await;
                attempt = attempt.saturating_add(1);
            }
        })
    }

    /// Frees the lock if this adapter still owns it; a lock another run took over is left alone.
    fn release_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let owner = vec![Value::from(self.owner.as_str())];
            query(db, AssertSqlSafe(RELEASE_LOCK), owner).await.map(drop)
        })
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
        Arc::new(LibsqlAdapter::new())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pause_doubles_from_250_ms_to_2_s_and_stays_inside_its_jitter_band() {
        let bases = [250, 500, 1000, 2000, 2000, 2000];
        for (attempt, base) in bases.into_iter().enumerate() {
            let attempt = attempt as u32;
            let (low, high) = (poll_pause(attempt, 0), poll_pause(attempt, u64::MAX));
            assert_eq!(low, Duration::from_millis(base / 2), "attempt {attempt}");
            assert!(high <= Duration::from_millis(base) && high > low, "attempt {attempt}: {high:?}");
        }
        assert!(poll_pause(u32::MAX, u64::MAX) <= MAX_POLL_INTERVAL);
    }

    #[test]
    fn every_adapter_has_an_owner_of_its_own() {
        let (first, second) = (LibsqlAdapter::new(), LibsqlAdapter::new());
        assert_ne!(first.owner, second.owner);
        assert_eq!(first.owner.len(), 32);
    }
}
