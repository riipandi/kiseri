//! Mirrors Kysely's `dialect/dialect-adapter.ts`: the capability flags and the migration lock
//! methods, without the lock options (Kiseri keeps no lock table) and the flags the schema
//! builders do not read.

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

    /// Takes the lock that keeps two migrators from running at once. `db` runs on the connection
    /// the migrator holds for the whole run, and the lock is released on that connection by
    /// [`release_migration_lock`](Self::release_migration_lock). The default takes none, which
    /// is right for a database whose single connection the migrator already holds.
    fn acquire_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<()>> {
        let _ = db;
        Box::pin(ready(Ok(())))
    }

    /// Releases the lock [`acquire_migration_lock`](Self::acquire_migration_lock) took.
    fn release_migration_lock<'a>(&'a self, db: &'a QueryCreator) -> BoxFuture<'a, Result<()>> {
        let _ = db;
        Box::pin(ready(Ok(())))
    }
}
