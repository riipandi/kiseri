//! The capability flags of ClickHouse and its migration lock.

use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use kiseri::dialect::{DialectAdapter, MigrationLock};
use kiseri::driver::BoxFuture;
use kiseri::introspection::query;
use kiseri::migration::MigrationError;
use kiseri::sql::AssertSqlSafe;
use kiseri::{Error, QueryCreator, Result};

/// The table that is the lock while it exists.
pub(super) const LOCK_TABLE: &str = "kiseri_migration_lock";

const LOCK_SQL: &str = "create table kiseri_migration_lock (locked_at DateTime) engine = MergeTree order by tuple() \
    comment 'Exists while a Kiseri migrator runs. Drop it only when none does.'";
const OWNER_SQL: &str = "select toString(uuid) as owner from system.tables \
    where database = currentDatabase() and name = 'kiseri_migration_lock'";
const UNLOCK_SQL: &str = "drop table if exists kiseri_migration_lock";
const SLEEP_SQL: &str = "select sleep(0.2) as slept";
/// `TABLE_ALREADY_EXISTS`.
const EXISTS_CODE: &str = "57";

/// How long a migrator waits for the lock. A run that died leaves the lock behind, so the wait is
/// short: it ends with an error that says what to do.
const LOCK_TIMEOUT: Duration = Duration::from_secs(60);

/// The capabilities of ClickHouse, which has no `returning` and no transactions: no transactional
/// DDL, no savepoints, and no isolation levels.
///
/// ClickHouse has no lock a client can hold, so the migrator's lock is a table,
/// `kiseri_migration_lock`: `create table` succeeds for one migrator only. The run drops it at its
/// end. A run that dies or is cancelled leaves it, and the next one waits a minute and fails with an
/// error that names the table to drop.
///
/// Since v0.9.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClickhouseAdapter;

/// The id the server gave the lock table when it was created, which tells this run's lock from one
/// a later run took after somebody dropped the table.
struct Owner(String);

async fn owner(db: &QueryCreator) -> Result<Option<String>> {
    let rows = query(db, AssertSqlSafe(OWNER_SQL), Vec::new()).await?;
    rows.first().map(|row| row.get("owner")).transpose()
}

async fn unlock(db: &QueryCreator) -> Result<()> {
    query(db, AssertSqlSafe(UNLOCK_SQL), Vec::new()).await.map(drop)
}

impl DialectAdapter for ClickhouseAdapter {
    fn supports_transactions(&self) -> bool {
        false
    }

    fn supports_savepoints(&self) -> bool {
        false
    }

    fn supports_isolation_levels(&self) -> bool {
        false
    }

    fn current_schema_query(&self) -> &'static str {
        "select currentDatabase() as schema"
    }

    /// Creates the lock table, and tries again every 200 ms for a minute while another run has it.
    fn acquire_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<MigrationLock>> {
        Box::pin(async move {
            let started = Instant::now();
            loop {
                match query(db, AssertSqlSafe(LOCK_SQL), Vec::new()).await {
                    Ok(_) => break,
                    Err(Error::Database(error)) if error.code() == Some(EXISTS_CODE) => {}
                    Err(error) => return Err(error),
                }
                if started.elapsed() >= LOCK_TIMEOUT {
                    return Err(Error::Driver(Arc::new(io::Error::new(
                        io::ErrorKind::TimedOut,
                        format!(
                            "waited {} seconds for the migration lock, the table `{LOCK_TABLE}`: another migrator is \
                             running, or one ended without releasing it. If none is running, run `drop table \
                             {LOCK_TABLE}` and migrate again",
                            LOCK_TIMEOUT.as_secs()
                        ),
                    ))));
                }
                query(db, AssertSqlSafe(SLEEP_SQL), Vec::new()).await?;
            }
            match owner(db).await {
                Ok(Some(owner)) => Ok(MigrationLock::new(Owner(owner))),
                Ok(None) => Err(MigrationError::LockLost.into()),
                Err(error) => {
                    // The lock is this run's, made a moment ago; the error matters more than
                    // whether it goes away.
                    let _ = unlock(db).await;
                    Err(error)
                }
            }
        })
    }

    /// The lock is a table, which every statement sees whatever session it runs in.
    fn migration_lock_needs_session(&self) -> bool {
        false
    }

    /// The lock does not lapse; it is lost only when somebody drops the table during the run.
    fn renew_migration_lock<'a>(&'a self, db: &'a QueryCreator, lock: &'a MigrationLock) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let mine = lock.state::<Owner>().map(|owner| owner.0.as_str());
            if mine.is_some() && owner(db).await?.as_deref() == mine {
                Ok(())
            } else {
                Err(MigrationError::LockLost.into())
            }
        })
    }

    fn release_migration_lock<'a>(&'a self, db: &'a QueryCreator, lock: MigrationLock) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            match self.renew_migration_lock(db, &lock).await {
                Ok(()) => unlock(db).await,
                // Another run's lock, or none.
                Err(Error::Migration(_)) => Ok(()),
                Err(error) => Err(error),
            }
        })
    }
}
