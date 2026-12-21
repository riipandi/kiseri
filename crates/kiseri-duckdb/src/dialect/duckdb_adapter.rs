//! The capability flags of DuckDB. The migrator takes no lock: the driver keeps one writer
//! connection, which serializes a process's migrations, and DuckDB's file lock refuses a second
//! process.

use kiseri::dialect::DialectAdapter;

/// The capabilities of DuckDB: `returning` and transactional DDL, and neither savepoints nor
/// isolation levels (a transaction can only be `read only`).
///
/// Since v0.6.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct DuckdbAdapter;

impl DialectAdapter for DuckdbAdapter {
    fn supports_returning(&self) -> bool {
        true
    }

    fn supports_transactional_ddl(&self) -> bool {
        true
    }

    fn supports_savepoints(&self) -> bool {
        false
    }

    fn supports_isolation_levels(&self) -> bool {
        false
    }
}
