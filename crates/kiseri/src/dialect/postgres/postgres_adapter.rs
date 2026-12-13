//! Mirrors Kysely's `dialect/postgres/postgres-adapter.ts`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::dialect::DialectAdapter;
use crate::driver::BoxFuture;
use crate::introspection::query;
use crate::{Error, QueryCreator, Result};

/// The key of the advisory lock the migrator takes, the one Kysely uses.
const LOCK_KEY: i64 = 3_853_314_791_062_309_107;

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
    fn acquire_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let started = Instant::now();
            let try_lock = format!("select pg_try_advisory_lock({LOCK_KEY}) as locked");
            loop {
                let rows = query(db, &try_lock, Vec::new()).await?;
                if rows
                    .first()
                    .is_some_and(|row| row.get::<bool>("locked").unwrap_or(false))
                {
                    return Ok(());
                }
                if started.elapsed() >= LOCK_TIMEOUT {
                    return Err(Error::Driver(Arc::new(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        format!(
                            "timed out after {} s waiting for the migration lock (Postgres advisory lock {LOCK_KEY}); \
                             another migrator holds it",
                            LOCK_TIMEOUT.as_secs()
                        ),
                    ))));
                }
                query(db, "select pg_sleep(0.1) is not null as slept", Vec::new()).await?;
            }
        })
    }

    fn release_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let sql = format!("select pg_advisory_unlock({LOCK_KEY})");
            query(db, &sql, Vec::new()).await.map(drop)
        })
    }
}
