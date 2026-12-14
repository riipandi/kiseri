//! Mirrors Kysely's `dialect/sqlite/sqlite-adapter.ts`. SQLite has one connection, which the
//! migrator holds for its run, so the lock methods keep the trait's default of doing nothing.

use kiseri::dialect::DialectAdapter;

/// The capabilities of SQLite: `returning` and transactional DDL.
///
/// Kysely reports no transactional DDL for SQLite, out of caution; SQLite does roll back
/// `create table`, `alter table`, and `drop table` with the transaction, and the migrator relies
/// on it.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct SqliteAdapter;

impl DialectAdapter for SqliteAdapter {
    fn supports_returning(&self) -> bool {
        true
    }

    fn supports_transactional_ddl(&self) -> bool {
        true
    }
}
