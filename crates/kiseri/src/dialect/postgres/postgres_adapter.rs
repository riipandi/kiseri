//! Mirrors Kysely's `dialect/postgres/postgres-adapter.ts`.

use std::time::Duration;

use crate::dialect::DialectAdapter;
use crate::driver::BoxFuture;
use crate::introspection::query;
use crate::{QueryCreator, Result};

/// The key of the advisory lock the migrator takes, the one Kysely uses.
const LOCK_KEY: i64 = 3_853_314_791_062_309_107;

/// How long `pg_advisory_lock` waits: one hour, as in Kysely.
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

    /// Takes a session-level `pg_advisory_lock` in one round trip, with a `lock_timeout` of one
    /// hour that holds for that statement. A second migrator waits here until the first ends.
    ///
    /// `pg_advisory_lock` returns `void`, which has no `Value`, so the statement selects a
    /// boolean from it instead.
    fn acquire_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let sql = format!(
                "with set_timeout as (select set_config('lock_timeout', '{}', true) as config_val) \
                 select pg_advisory_lock({LOCK_KEY}) is not null as locked from set_timeout",
                LOCK_TIMEOUT.as_millis()
            );
            query(db, &sql, Vec::new()).await.map(drop)
        })
    }

    fn release_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let sql = format!("select pg_advisory_unlock({LOCK_KEY})");
            query(db, &sql, Vec::new()).await.map(drop)
        })
    }
}
