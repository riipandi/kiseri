//! Mirrors Kysely's `dialect/dialect-adapter.ts`: the capability flags and the migration lock
//! methods, which pass a [`MigrationLock`] from the acquire to the renew and the release, and
//! leave out the lock options and the flags the schema builders do not read.

use std::any::Any;
use std::future::ready;

use crate::QueryCreator;
use crate::Result;
use crate::driver::BoxFuture;

/// What a database supports, for the code that has to work around the gaps.
///
/// Since v0.1.0.
pub trait DialectAdapter: Send + Sync {
    /// Whether the database accepts `returning` on insert, update, and delete.
    fn supports_returning(&self) -> bool {
        false
    }

    /// Whether DDL statements can run inside a transaction and roll back with it.
    fn supports_transactional_ddl(&self) -> bool {
        false
    }

    /// Whether the database has transactions. When it has none (ClickHouse), a
    /// [`Seed`](crate::migration::Seed) runs without one, so a seed that fails keeps the rows it
    /// already wrote; starting a transaction yourself fails in the driver. The default is `true`.
    ///
    /// Since v0.9.0.
    fn supports_transactions(&self) -> bool {
        true
    }

    /// Whether a transaction can take savepoints. When it cannot, `savepoint`,
    /// `rollback_to_savepoint`, and `release_savepoint` fail with
    /// [`Error::UnsupportedClause`](crate::Error::UnsupportedClause) before any SQL is sent: on
    /// some databases even the parse error aborts the open transaction. The default is `true`.
    ///
    /// Since v0.6.0.
    fn supports_savepoints(&self) -> bool {
        true
    }

    /// Whether a transaction can set an isolation level. When it cannot, a transaction that sets
    /// one fails with [`Error::UnsupportedClause`](crate::Error::UnsupportedClause) before it
    /// begins; an access mode is not affected. The default is `true`.
    ///
    /// Since v0.6.0.
    fn supports_isolation_levels(&self) -> bool {
        true
    }

    /// Whether `create table if not exists` runs. When it does not (T-SQL), the migrator looks for
    /// its table first and creates it without the clause; a builder that writes
    /// `if not exists` is refused by the compiler, through [`Clause::CreateTableIfNotExists`](crate::query_compiler::Clause::CreateTableIfNotExists). The
    /// default is `true`.
    ///
    /// Since v0.7.0.
    fn supports_create_if_not_exists(&self) -> bool {
        true
    }

    /// The statements a savepoint command sends, each the text before the quoted savepoint name.
    /// The default is `savepoint `, `rollback to `, and `release `. A database whose syntax
    /// differs says so here: T-SQL creates with `save transaction `, rolls back with `rollback
    /// transaction ` and then creates the savepoint again, because the rollback consumes it, and
    /// has no release, which is the empty list. Each statement is sent on its own, in order.
    ///
    /// Since v0.7.0.
    fn savepoint_statements(&self, command: SavepointCommand) -> &'static [&'static str] {
        match command {
            SavepointCommand::Create => &["savepoint "],
            SavepointCommand::RollbackTo => &["rollback to "],
            SavepointCommand::Release => &["release "],
        }
    }

    /// The statement that returns the schema an unqualified table is created in, as one row with
    /// one column named `schema`. The migrator runs it to find its own table. The default is
    /// Postgres's `select current_schema() as schema`; MySQL says `database()` instead.
    ///
    /// Since v0.3.0.
    fn current_schema_query(&self) -> &'static str {
        "select current_schema() as schema"
    }

    /// Takes the lock that keeps two migrators from running at once. `db` runs on the connection
    /// the migrator holds for the whole run. The returned [`MigrationLock`] carries whatever the
    /// adapter needs to know its own lock again (an owner id, say); the migrator hands it back to
    /// [`renew_migration_lock`](Self::renew_migration_lock) and
    /// [`release_migration_lock`](Self::release_migration_lock). The default takes no lock and
    /// returns [`MigrationLock::none`], which is right for a database whose single connection the
    /// migrator already holds.
    fn acquire_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<MigrationLock>> {
        let _ = db;
        Box::pin(ready(Ok(MigrationLock::none())))
    }

    /// Whether the migration lock lives in a database session, so that a driver whose
    /// [`keeps_session`](crate::driver::Driver::keeps_session) is false cannot hold it and the
    /// migrator refuses to run. Say no only for a lock every session sees until the release
    /// removes it, such as a table (ClickHouse, over HTTP, has no session). The default is `true`.
    ///
    /// Since v0.9.0.
    fn migration_lock_needs_session(&self) -> bool {
        true
    }

    /// Proves the run still owns the lock, and extends a lease that has one. The migrator calls it
    /// as the first statement of every migration, on the connection the migration runs on, inside
    /// the migration's transaction when it has one, so the check and the migration commit or roll
    /// back together. It fails with [`MigrationError::LockLost`](crate::migration::MigrationError::LockLost)
    /// when another run took the lock over, which stops this run before the migration. The default
    /// does nothing, which is right for a lock that cannot lapse while the connection lives (a
    /// Postgres session lock).
    ///
    /// Since v0.2.0.
    fn renew_migration_lock<'a>(&'a self, db: &'a QueryCreator, lock: &'a MigrationLock) -> BoxFuture<'a, Result<()>> {
        let _ = (db, lock);
        Box::pin(ready(Ok(())))
    }

    /// Releases the lock [`acquire_migration_lock`](Self::acquire_migration_lock) took. Free only
    /// what `lock` names: a run whose lock was taken over must leave the new owner's lock alone.
    fn release_migration_lock<'a>(&'a self, db: &'a QueryCreator, lock: MigrationLock) -> BoxFuture<'a, Result<()>> {
        let _ = (db, lock);
        Box::pin(ready(Ok(())))
    }
}

/// What a transaction asks of its database for a savepoint, as
/// [`DialectAdapter::savepoint_statements`] takes it.
///
/// Since v0.7.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SavepointCommand {
    /// `Transaction::savepoint`.
    Create,
    /// `Transaction::rollback_to_savepoint`.
    RollbackTo,
    /// `Transaction::release_savepoint`.
    Release,
}

/// What an adapter keeps of the migration lock it took, between
/// [`acquire_migration_lock`](DialectAdapter::acquire_migration_lock) and
/// [`release_migration_lock`](DialectAdapter::release_migration_lock). Only the adapter that made
/// it reads it, through [`state`](Self::state).
///
/// Since v0.2.0.
pub struct MigrationLock(Option<Box<dyn Any + Send + Sync>>);

impl MigrationLock {
    /// A lock that holds nothing: what an adapter with no lock returns.
    ///
    /// Since v0.2.0.
    pub fn none() -> Self {
        Self(None)
    }

    /// A lock that holds `state`.
    ///
    /// Since v0.2.0.
    pub fn new(state: impl Any + Send + Sync) -> Self {
        Self(Some(Box::new(state)))
    }

    /// The state this lock holds, when it holds a `T`.
    ///
    /// Since v0.2.0.
    pub fn state<T: Any>(&self) -> Option<&T> {
        self.0.as_deref().and_then(|state| state.downcast_ref())
    }
}

impl std::fmt::Debug for MigrationLock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MigrationLock").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_gives_its_state_back_only_as_the_type_it_holds() {
        let lock = MigrationLock::new(String::from("Hogwarts"));
        assert_eq!(lock.state::<String>().map(String::as_str), Some("Hogwarts"));
        assert!(lock.state::<u64>().is_none());
        assert!(MigrationLock::none().state::<String>().is_none());
    }
}
