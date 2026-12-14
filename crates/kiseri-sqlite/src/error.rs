//! Mapping `rusqlite` errors to Kiseri's.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use kiseri::{DatabaseError, DatabaseErrorKind, Error};
use rusqlite::ffi;

/// An error SQLite reported, with its extended result code.
#[derive(Debug)]
pub(crate) struct SqliteError {
    code: i32,
    code_text: String,
    message: String,
}

impl fmt::Display for SqliteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (code {})", self.message, self.code)
    }
}

impl std::error::Error for SqliteError {}

impl DatabaseError for SqliteError {
    fn message(&self) -> &str {
        &self.message
    }

    fn code(&self) -> Option<&str> {
        Some(&self.code_text)
    }

    /// For a `check` constraint, SQLite names the constraint in its message.
    fn constraint(&self) -> Option<&str> {
        self.message.strip_prefix("CHECK constraint failed: ")
    }

    /// For unique, primary key, and `not null` failures, SQLite names `table.column` in its
    /// message; the table is the part before the first dot.
    fn table(&self) -> Option<&str> {
        let failed = ["UNIQUE", "NOT NULL"]
            .iter()
            .find_map(|prefix| self.message.strip_prefix(&format!("{prefix} constraint failed: ")))?;
        failed.split(',').next()?.trim().split_once('.').map(|(table, _)| table)
    }

    fn kind(&self) -> DatabaseErrorKind {
        match self.code {
            ffi::SQLITE_CONSTRAINT_UNIQUE | ffi::SQLITE_CONSTRAINT_PRIMARYKEY => DatabaseErrorKind::UniqueViolation,
            ffi::SQLITE_CONSTRAINT_FOREIGNKEY => DatabaseErrorKind::ForeignKeyViolation,
            ffi::SQLITE_CONSTRAINT_NOTNULL => DatabaseErrorKind::NotNullViolation,
            ffi::SQLITE_CONSTRAINT_CHECK => DatabaseErrorKind::CheckViolation,
            _ => DatabaseErrorKind::Other,
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// SQLite rejecting a statement is a [`Error::Database`], except an interrupt, which is
/// [`Error::Cancelled`]; anything else `rusqlite` reports (a
/// wrong parameter count, a bad column index) is an [`Error::Driver`].
pub(crate) fn map_error(error: rusqlite::Error) -> Error {
    // A syntax error while preparing comes as `SqlInputError`, with the message in its own field.
    let (failure, message) = match error {
        rusqlite::Error::SqliteFailure(failure, message) => (failure, message),
        rusqlite::Error::SqlInputError { error, msg, .. } => (error, Some(msg)),
        other => return Error::Driver(Arc::new(other)),
    };
    // `sqlite3_interrupt` ends the statement with this code.
    if failure.code == rusqlite::ErrorCode::OperationInterrupted {
        return Error::Cancelled;
    }
    let code = failure.extended_code.get();
    let message = message.unwrap_or_else(|| ffi::code_to_str(code).to_owned());
    Error::Database(Arc::new(SqliteError {
        code,
        code_text: code.to_string(),
        message,
    }))
}

/// The worker thread is gone (its connection failed to open, or a command panicked).
pub(crate) fn worker_stopped() -> Error {
    Error::Driver(Arc::new(std::io::Error::new(
        std::io::ErrorKind::BrokenPipe,
        "the SQLite worker thread stopped",
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database_error(code: i32, message: &str) -> SqliteError {
        SqliteError {
            code,
            code_text: code.to_string(),
            message: message.to_owned(),
        }
    }

    #[test]
    fn extended_codes_map_to_kinds() {
        let kind = |code| database_error(code, "").kind();
        assert_eq!(kind(ffi::SQLITE_CONSTRAINT_UNIQUE), DatabaseErrorKind::UniqueViolation);
        assert_eq!(kind(ffi::SQLITE_CONSTRAINT_PRIMARYKEY), DatabaseErrorKind::UniqueViolation);
        assert_eq!(kind(ffi::SQLITE_CONSTRAINT_FOREIGNKEY), DatabaseErrorKind::ForeignKeyViolation);
        assert_eq!(kind(ffi::SQLITE_CONSTRAINT_NOTNULL), DatabaseErrorKind::NotNullViolation);
        assert_eq!(kind(ffi::SQLITE_CONSTRAINT_CHECK), DatabaseErrorKind::CheckViolation);
        assert_eq!(kind(ffi::SQLITE_CONSTRAINT_TRIGGER), DatabaseErrorKind::Other);
        assert_eq!(kind(ffi::SQLITE_ERROR), DatabaseErrorKind::Other);
    }

    #[test]
    fn names_come_from_the_message() {
        let unique = database_error(2067, "UNIQUE constraint failed: wizard.first_name, wizard.last_name");
        assert_eq!(unique.table(), Some("wizard"));
        let not_null = database_error(1299, "NOT NULL constraint failed: house.name");
        assert_eq!(not_null.table(), Some("house"));
        let check = database_error(275, "CHECK constraint failed: year_positive");
        assert_eq!(check.constraint(), Some("year_positive"));
        assert_eq!(check.table(), None);
        assert_eq!(database_error(787, "FOREIGN KEY constraint failed").table(), None);
    }
}
