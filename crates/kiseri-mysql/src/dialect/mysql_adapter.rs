//! Mirrors Kysely's `mysql-adapter.ts`.

use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use kiseri::dialect::{DialectAdapter, MigrationLock};
use kiseri::driver::BoxFuture;
use kiseri::introspection::query;
use kiseri::migration::MigrationError;
use kiseri::sql::AssertSqlSafe;
use kiseri::{Error, QueryCreator, Result};

use super::Flavor;

// The lock name is `kiseri_migration_` and the database's name, cut to the 64 characters MySQL allows
// in a lock name (a longer one is error 4163). A lock name is global to the server, so the database
// is in it. The statements are literals because `query` takes only `'static` text, and they bind
// nothing: the name is built on the server from `database()`.
macro_rules! lock_name {
    () => {
        "left(concat('kiseri_migration_', coalesce(database(), '')), 64)"
    };
}

const TRY_LOCK_SQL: &str = concat!("select get_lock(", lock_name!(), ", 0) as locked");
const UNLOCK_SQL: &str = concat!("select release_lock(", lock_name!(), ") as released");
const SLEEP_SQL: &str = "select sleep(0.1) as slept";

/// How long a migrator waits for the lock: one hour, as the Postgres lock does.
const LOCK_TIMEOUT: Duration = Duration::from_secs(60 * 60);

/// The capabilities of MySQL: no `returning` and no transactional DDL, and a `get_lock` lock for
/// the migrator.
///
/// Since v0.3.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct MysqlAdapter {
    flavor: Flavor,
}

impl MysqlAdapter {
    #[cfg(test)]
    pub(crate) fn for_flavor(flavor: Flavor) -> Self {
        Self { flavor }
    }
}

impl DialectAdapter for MysqlAdapter {
    /// MariaDB runs `returning` on insert and delete; MySQL runs it nowhere.
    fn supports_returning(&self) -> bool {
        self.flavor == Flavor::Mariadb
    }

    /// DDL commits the open transaction on MySQL, so a migration cannot be undone as a whole.
    fn supports_transactional_ddl(&self) -> bool {
        false
    }

    /// `database()` is `null` when the connection selected no database, and a lock name made from
    /// it would be `null` too.
    fn current_schema_query(&self) -> &'static str {
        "select database() as `schema`"
    }

    /// Takes a session-level lock by trying `get_lock(name, 0)` and sleeping 100 ms on the server
    /// between attempts, for at most an hour. A second migrator polls here until the first ends.
    ///
    /// `get_lock` answers `1` when it took the lock, `0` when another session holds it, and `null`
    /// on an error; Kysely reads none of that and goes on without the lock. A waiter that blocked
    /// in `get_lock(name, 3600)` could not be cancelled except by killing its session, so this
    /// one never waits inside the statement. The lock belongs to the session and goes with it,
    /// and `COM_RESET_CONNECTION` frees it.
    fn acquire_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<MigrationLock>> {
        Box::pin(async move {
            let started = Instant::now();
            loop {
                let rows = query(db, AssertSqlSafe(TRY_LOCK_SQL), Vec::new()).await?;
                let answer = match rows.first() {
                    Some(row) => row.get::<Option<i64>>("locked")?,
                    None => None,
                };
                match answer {
                    Some(1) => return Ok(MigrationLock::none()),
                    Some(_) => {}
                    None => {
                        return Err(Error::Driver(Arc::new(io::Error::other(
                            "`get_lock` returned null: the server could not take the migration lock",
                        ))));
                    }
                }
                if started.elapsed() >= LOCK_TIMEOUT {
                    return Err(MigrationError::LockTimeout {
                        waited: started.elapsed(),
                    }
                    .into());
                }
                query(db, AssertSqlSafe(SLEEP_SQL), Vec::new()).await?;
            }
        })
    }

    /// The lock belongs to the session and cannot lapse while the migrator holds it, so there is
    /// nothing to renew.
    fn release_migration_lock<'a>(&'a self, db: &'a QueryCreator, _lock: MigrationLock) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move { query(db, AssertSqlSafe(UNLOCK_SQL), Vec::new()).await.map(drop) })
    }
}

#[cfg(test)]
mod tests {
    use kiseri::Value;

    use super::*;
    use crate::test_driver::{Script, block_on, kiseri, row};

    fn locked(answer: Value) -> Vec<kiseri::Row> {
        vec![row(&["locked"], vec![answer])]
    }

    #[test]
    fn the_statements_name_the_lock_the_same_way() {
        assert_eq!(
            TRY_LOCK_SQL,
            "select get_lock(left(concat('kiseri_migration_', coalesce(database(), '')), 64), 0) as locked"
        );
        assert_eq!(
            UNLOCK_SQL,
            "select release_lock(left(concat('kiseri_migration_', coalesce(database(), '')), 64)) as released"
        );
    }

    #[test]
    fn mariadb_reports_returning_and_neither_flavor_has_transactional_ddl() {
        assert!(!MysqlAdapter::for_flavor(Flavor::Mysql).supports_returning());
        assert!(MysqlAdapter::for_flavor(Flavor::Mariadb).supports_returning());
        assert!(!MysqlAdapter::for_flavor(Flavor::Mariadb).supports_transactional_ddl());
    }

    #[test]
    fn a_free_lock_is_taken_with_one_statement_and_released_with_one() {
        let script = Script::new([locked(Value::I64(1))]);
        let db = kiseri(Flavor::Mysql, &script);
        let adapter = MysqlAdapter::default();
        block_on(async {
            let lock = adapter.acquire_migration_lock(&db).await.unwrap();
            adapter.release_migration_lock(&db, lock).await.unwrap();
        });
        assert_eq!(script.statements(), [TRY_LOCK_SQL, UNLOCK_SQL]);
    }

    #[test]
    fn a_held_lock_is_polled_with_a_short_sleep_between_tries() {
        let script = Script::new([
            locked(Value::I64(0)),
            vec![row(&["slept"], vec![Value::I64(0)])],
            locked(Value::I64(0)),
            vec![row(&["slept"], vec![Value::I64(0)])],
            locked(Value::I64(1)),
        ]);
        let db = kiseri(Flavor::Mysql, &script);
        block_on(MysqlAdapter::default().acquire_migration_lock(&db)).unwrap();
        assert_eq!(
            script.statements(),
            [TRY_LOCK_SQL, SLEEP_SQL, TRY_LOCK_SQL, SLEEP_SQL, TRY_LOCK_SQL]
        );
    }

    #[test]
    fn a_null_answer_is_an_error_and_not_a_lock() {
        let script = Script::new([locked(Value::Null)]);
        let db = kiseri(Flavor::Mysql, &script);
        let error = block_on(MysqlAdapter::default().acquire_migration_lock(&db)).unwrap_err();
        assert!(matches!(error, Error::Driver(_)), "{error:?}");
        assert_eq!(script.statements(), [TRY_LOCK_SQL]);
    }
}
