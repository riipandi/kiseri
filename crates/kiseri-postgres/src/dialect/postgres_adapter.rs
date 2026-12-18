//! Mirrors Kysely's `postgres-adapter.ts`.

use std::time::{Duration, Instant};

use kiseri::dialect::{DialectAdapter, MigrationLock};
use kiseri::driver::BoxFuture;
use kiseri::introspection::query;
use kiseri::migration::MigrationError;
use kiseri::sql::AssertSqlSafe;
use kiseri::{QueryCreator, Result};

// The key of the advisory lock the migrator takes, the one Kysely uses (3853314791062309107). The
// statements are literals because `query` takes only `'static` text.
const TRY_LOCK_SQL: &str = "select pg_try_advisory_lock(3853314791062309107) as locked";
const UNLOCK_SQL: &str = "select pg_advisory_unlock(3853314791062309107)";

/// How long a migrator waits for the lock: one hour, as in Kysely.
const LOCK_TIMEOUT: Duration = Duration::from_secs(60 * 60);

/// The capabilities of Postgres: `returning` and transactional DDL, and an advisory lock for the
/// migrator.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct PostgresAdapter;

impl DialectAdapter for PostgresAdapter {
    fn supports_returning(&self) -> bool {
        true
    }

    fn supports_transactional_ddl(&self) -> bool {
        true
    }

    /// Takes a session-level advisory lock by trying `pg_try_advisory_lock` and sleeping 100 ms on
    /// the server between attempts, for at most an hour. A second migrator polls here until the
    /// first ends.
    ///
    /// A blocking `pg_advisory_lock` would keep the waiter's snapshot open while it waits, and the
    /// holder's `create index concurrently` waits for every older snapshot: each would wait for
    /// the other. A sleeping statement holds its snapshot for 100 ms at most and waits on no
    /// lock, so the cycle cannot form.
    ///
    /// `pg_sleep` returns `void`, which has no `Value`, so the statement selects a boolean from it.
    fn acquire_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<MigrationLock>> {
        Box::pin(async move {
            let started = Instant::now();
            loop {
                let rows = query(db, AssertSqlSafe(TRY_LOCK_SQL), Vec::new()).await?;
                if rows
                    .first()
                    .is_some_and(|row| row.get::<bool>("locked").unwrap_or(false))
                {
                    return Ok(MigrationLock::none());
                }
                if started.elapsed() >= LOCK_TIMEOUT {
                    return Err(MigrationError::LockTimeout {
                        waited: started.elapsed(),
                    }
                    .into());
                }
                query(db, AssertSqlSafe("select pg_sleep(0.1) is not null as slept"), Vec::new()).await?;
            }
        })
    }

    /// The advisory lock belongs to the session and cannot lapse while the migrator holds it, so
    /// there is nothing to renew.
    fn release_migration_lock<'a>(&'a self, db: &'a QueryCreator, _lock: MigrationLock) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move { query(db, AssertSqlSafe(UNLOCK_SQL), Vec::new()).await.map(drop) })
    }
}
