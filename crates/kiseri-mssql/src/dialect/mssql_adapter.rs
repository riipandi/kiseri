//! The capability flags of SQL Server, and the lock that keeps two migrators apart.

use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use kiseri::dialect::{DialectAdapter, MigrationLock, SavepointCommand};
use kiseri::driver::BoxFuture;
use kiseri::introspection::query;
use kiseri::migration::MigrationError;
use kiseri::sql::AssertSqlSafe;
use kiseri::{Error, QueryCreator, Result};

// The resource is `kiseri_migration_` and the database's name, cut to the 255 characters an
// application lock name allows. A lock is global to the server, so the database is in the name. The
// statements are literals because `query` takes only `'static` text, and they bind nothing: the name
// is built on the server from `db_name()`. `sp_getapplock` is a procedure, so its answer comes
// through a variable, and its resource through one too, since an `exec` argument is not an expression.
macro_rules! resource {
    () => {
        "declare @name nvarchar(255) = left(N'kiseri_migration_' + db_name(), 255); declare @result int; "
    };
}

const TRY_LOCK_SQL: &str = concat!(
    resource!(),
    "exec @result = sp_getapplock @Resource = @name, @LockMode = N'Exclusive', @LockOwner = N'Session', \
     @LockTimeout = 0; select @result as locked"
);
const UNLOCK_SQL: &str = concat!(
    resource!(),
    "exec @result = sp_releaseapplock @Resource = @name, @LockOwner = N'Session'; select @result as released"
);
const SLEEP_SQL: &str = "waitfor delay '00:00:00.100'";

/// How long a migrator waits for the lock: one hour, as the Postgres lock does.
const LOCK_TIMEOUT: Duration = Duration::from_secs(60 * 60);

/// The capabilities of SQL Server: `returning` (as `output`), transactional DDL, savepoints, and
/// isolation levels. It has no `create table if not exists`, so the migrator looks for its table
/// first, and T-SQL's savepoints differ from the standard ones: `save transaction` creates one, a
/// rollback consumes it (so Kiseri creates it again), and there is no release. The migrator's lock
/// is a session application lock (`sp_getapplock`).
///
/// Since v0.7.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct MssqlAdapter;

impl DialectAdapter for MssqlAdapter {
    fn supports_returning(&self) -> bool {
        true
    }

    fn supports_transactional_ddl(&self) -> bool {
        true
    }

    fn supports_create_if_not_exists(&self) -> bool {
        false
    }

    /// `schema` is a reserved word in T-SQL, and there is no `current_schema()`: the default
    /// schema of the session's user is `schema_name()`.
    fn current_schema_query(&self) -> &'static str {
        "select schema_name() as [schema]"
    }

    fn savepoint_statements(&self, command: SavepointCommand) -> &'static [&'static str] {
        match command {
            SavepointCommand::Create => &["save transaction "],
            // A rollback to a savepoint ends it in T-SQL, and a second rollback to the same name
            // is error 6401, so the savepoint is made again.
            SavepointCommand::RollbackTo => &["rollback transaction ", "save transaction "],
            SavepointCommand::Release => &[],
            _ => &[],
        }
    }

    /// Takes a session-level application lock by trying `sp_getapplock` with a timeout of zero and
    /// waiting 100 ms on the server between attempts, for at most an hour. A second migrator polls
    /// here until the first ends.
    ///
    /// `sp_getapplock` answers `0` when it took the lock, `-1` when another session holds it, and a
    /// lower number when the request failed (cancelled, a deadlock victim, a bad call); Kysely reads
    /// none of that and goes on without the lock. A waiter that blocked inside the call could not be
    /// cancelled except by killing its session, so this one never waits there. The lock belongs to
    /// the session and goes with it, and the migrator's dropped run kills its session.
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
                    Some(0 | 1) => return Ok(MigrationLock::none()),
                    Some(-1) => {}
                    other => {
                        return Err(Error::Driver(Arc::new(io::Error::other(format!(
                            "`sp_getapplock` answered {}: the server could not take the migration lock",
                            other.map_or_else(|| "nothing".to_owned(), |code| code.to_string())
                        )))));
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
        let name = "declare @name nvarchar(255) = left(N'kiseri_migration_' + db_name(), 255); declare @result int; ";
        assert_eq!(
            TRY_LOCK_SQL,
            format!(
                "{name}exec @result = sp_getapplock @Resource = @name, @LockMode = N'Exclusive', \
                 @LockOwner = N'Session', @LockTimeout = 0; select @result as locked"
            )
        );
        assert_eq!(
            UNLOCK_SQL,
            format!(
                "{name}exec @result = sp_releaseapplock @Resource = @name, @LockOwner = N'Session'; select @result as released"
            )
        );
    }

    #[test]
    fn a_free_lock_is_taken_with_one_statement_and_released_with_one() {
        let script = Script::new([locked(Value::I64(0))]);
        let db = kiseri(&script);
        let adapter = MssqlAdapter;
        block_on(async {
            let lock = adapter.acquire_migration_lock(&db).await.unwrap();
            adapter.release_migration_lock(&db, lock).await.unwrap();
        });
        assert_eq!(script.statements(), [TRY_LOCK_SQL, UNLOCK_SQL]);
    }

    #[test]
    fn a_held_lock_is_polled_with_a_short_sleep_between_tries() {
        let script = Script::new([
            locked(Value::I64(-1)),
            vec![],
            locked(Value::I64(-1)),
            vec![],
            locked(Value::I64(1)),
        ]);
        let db = kiseri(&script);
        block_on(MssqlAdapter.acquire_migration_lock(&db)).unwrap();
        assert_eq!(
            script.statements(),
            [TRY_LOCK_SQL, SLEEP_SQL, TRY_LOCK_SQL, SLEEP_SQL, TRY_LOCK_SQL]
        );
    }

    #[test]
    fn an_answer_that_is_neither_granted_nor_busy_is_an_error_and_not_a_lock() {
        for answer in [Value::Null, Value::I64(-3), Value::I64(-999)] {
            let script = Script::new([locked(answer)]);
            let db = kiseri(&script);
            let error = block_on(MssqlAdapter.acquire_migration_lock(&db)).unwrap_err();
            assert!(matches!(error, Error::Driver(_)), "{error:?}");
            assert_eq!(script.statements(), [TRY_LOCK_SQL]);
        }
    }
}
