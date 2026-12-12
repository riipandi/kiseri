//! Mirrors Kysely's `dialect/postgres/postgres-adapter.ts`, without the migration lock methods.

use crate::dialect::DialectAdapter;

/// The capabilities of Postgres: `returning` and transactional DDL.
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
}
