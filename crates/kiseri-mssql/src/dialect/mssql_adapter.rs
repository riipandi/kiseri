//! The capability flags of SQL Server.

use kiseri::dialect::{DialectAdapter, SavepointCommand};

/// The capabilities of SQL Server: `returning` (as `output`), transactional DDL, savepoints, and
/// isolation levels. It has no `create table if not exists`, so the migrator looks for its table
/// first, and T-SQL's savepoints differ from the standard ones: `save transaction` creates one, a
/// rollback consumes it (so Kiseri creates it again), and there is no release.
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
}
