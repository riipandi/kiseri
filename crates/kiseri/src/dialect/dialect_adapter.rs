//! Mirrors Kysely's `dialect/dialect-adapter.ts`, without the migration lock methods.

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
}
