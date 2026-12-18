//! The libSQL dialect: SQLite's compiler and introspector, and an adapter of its own that locks the
//! migrator with a row.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};

use kiseri::dialect::{Dialect, DialectAdapter, MigrationLock};
use kiseri::driver::{BoxFuture, CancelStrategy, Driver, NoDriver};
use kiseri::introspection::{DatabaseIntrospector, query};
use kiseri::migration::MigrationError;
use kiseri::query_compiler::QueryCompiler;
use kiseri::sql::AssertSqlSafe;
use kiseri::{QueryCreator, Result, Value};
use kiseri_sqlite::{SqliteIntrospector, SqliteQueryCompiler};

// The lock table is `kiseri_migration_lock`, which the SQLite introspector leaves out of `get_tables`.
// The statements are literals because `query` takes only `'static` text.
//
// A lock is a lease: a row whose `locked_at` the owner renews at the start of every migration, and
// that anyone may take over once it is 60 seconds old. The server's clock decides
// (`unixepoch()`), so no client clock matters. `locked_by` names the run that holds it: a random
// id the server makes for each take, so a run whose lease lapsed cannot renew or free the lock of
// the run that took it over.
//
// sqld gives its one write slot to a connection that asks for it after the holder's transaction has
// run 5 seconds, and rolls the holder's transaction back, even when the asking statement changes no
// row. A waiting migrator therefore only reads while the lock is held, and writes only when the lock
// is free or its lease has lapsed.
const TABLE_EXISTS: &str =
    "select 1 as present from sqlite_schema where type = 'table' and name = 'kiseri_migration_lock'";
const CREATE_LOCK_TABLE: &str = "create table if not exists kiseri_migration_lock \
    (id integer primary key, locked_at integer not null, locked_by text)";
const SEED_LOCK_ROW: &str = "insert or ignore into kiseri_migration_lock (id, locked_at) values (1, 0)";
/// One row when the row exists, with whether the lock is free or its lease has lapsed.
const PEEK_LOCK: &str = "select (locked_at = 0 or locked_at < unixepoch() - 60) as free \
    from kiseri_migration_lock where id = 1";
const TAKE_LOCK: &str = "update kiseri_migration_lock set locked_at = unixepoch(), locked_by = lower(hex(randomblob(16))) \
    where id = 1 and (locked_at = 0 or locked_at < unixepoch() - 60) returning locked_by";
/// The fence: no row comes back when another run owns the lock now.
const RENEW_LOCK: &str =
    "update kiseri_migration_lock set locked_at = unixepoch() where id = 1 and locked_by = ? returning id";
/// Frees the lock only while the caller still owns it.
const RELEASE_LOCK: &str =
    "update kiseri_migration_lock set locked_at = 0, locked_by = null where id = 1 and locked_by = ?";

/// How long a migrator waits for the lock before it gives up, as the Postgres adapter waits.
const LOCK_TIMEOUT: Duration = Duration::from_secs(60 * 60);
/// The first pause between attempts, which doubles up to [`MAX_POLL_INTERVAL`].
const MIN_POLL_INTERVAL: Duration = Duration::from_millis(250);
const MAX_POLL_INTERVAL: Duration = Duration::from_secs(2);

/// A random 64-bit number from the standard library's per-process random hash keys; no
/// dependency is needed, and the pause it jitters is no secret.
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

/// The owner id the server made when the run took the lock: what the adapter keeps in its
/// `MigrationLock`.
struct Owner(String);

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

    /// Takes the one row of `kiseri_migration_lock` with a conditional `update`, trying again after
    /// a pause that grows from 250 ms to 2 s (jittered), for at most an hour. A lock whose lease
    /// (60 seconds) lapsed belongs to a run that died, and the next run takes it over. The lock is a
    /// row, not a session lock, because a libSQL stream ends on its own after 10 idle seconds and
    /// holds nothing for the migrator.
    ///
    /// The statements run in autocommit on the migrator's connection, before its transaction begins,
    /// so the lock is visible to other runs.
    fn acquire_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<MigrationLock>> {
        Box::pin(async move {
            // Writes only when the table or the row is missing, which no running migration can
            // be holding a write transaction over.
            if query(db, AssertSqlSafe(TABLE_EXISTS), Vec::new()).await?.is_empty() {
                query(db, AssertSqlSafe(CREATE_LOCK_TABLE), Vec::new()).await?;
            }
            let started = Instant::now();
            let mut attempt = 0u32;
            loop {
                let rows = query(db, AssertSqlSafe(PEEK_LOCK), Vec::new()).await?;
                match rows.first() {
                    None => {
                        query(db, AssertSqlSafe(SEED_LOCK_ROW), Vec::new()).await?;
                        continue;
                    }
                    Some(row) if row.get::<i64>("free")? == 1 => {
                        let taken = query(db, AssertSqlSafe(TAKE_LOCK), Vec::new()).await?;
                        if let Some(row) = taken.first() {
                            return Ok(MigrationLock::new(Owner(row.get::<String>("locked_by")?)));
                        }
                    }
                    Some(_) => {}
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

    /// The fence: moves the lease forward while this run owns the lock, and fails with
    /// [`MigrationError::LockLost`] when another run took it over. The migrator calls it inside the
    /// migration's own transaction, so a lock that lapsed between two migrations stops the run
    /// before the next one, and the check and the migration commit or roll back together.
    fn renew_migration_lock<'a>(&'a self, db: &'a QueryCreator, lock: &'a MigrationLock) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let Some(Owner(owner)) = lock.state::<Owner>() else {
                return Err(MigrationError::LockLost.into());
            };
            let rows = query(db, AssertSqlSafe(RENEW_LOCK), vec![Value::from(owner.as_str())]).await?;
            if rows.is_empty() {
                return Err(MigrationError::LockLost.into());
            }
            Ok(())
        })
    }

    /// Frees the lock if this run still owns it; a lock another run took over is left alone.
    fn release_migration_lock<'a>(&'a self, db: &'a QueryCreator, lock: MigrationLock) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let Some(Owner(owner)) = lock.state::<Owner>() else {
                return Ok(());
            };
            query(db, AssertSqlSafe(RELEASE_LOCK), vec![Value::from(owner.as_str())])
                .await
                .map(drop)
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
}
