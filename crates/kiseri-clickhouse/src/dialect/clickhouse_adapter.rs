//! The capability flags of ClickHouse.

use kiseri::dialect::DialectAdapter;

/// The capabilities of ClickHouse, which has no `returning` and no transactions: no transactional
/// DDL, no savepoints, and no isolation levels.
///
/// Since v0.9.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClickhouseAdapter;

impl DialectAdapter for ClickhouseAdapter {
    fn supports_savepoints(&self) -> bool {
        false
    }

    fn supports_isolation_levels(&self) -> bool {
        false
    }

    fn current_schema_query(&self) -> &'static str {
        "select currentDatabase() as schema"
    }
}
