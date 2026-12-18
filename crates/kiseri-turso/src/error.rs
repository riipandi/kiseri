//! Mapping `turso` errors to Kiseri's.
//!
//! `turso::Error` carries a message and no extended result code, so `code()` is `None` and the kind
//! comes from the message, as SQLite words it.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use kiseri::{DatabaseError, DatabaseErrorKind, Error};

/// An error Turso reported: the engine's message and the kind read from it.
#[derive(Debug)]
pub(crate) struct TursoError {
    message: String,
    kind: DatabaseErrorKind,
}

impl fmt::Display for TursoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for TursoError {}

impl DatabaseError for TursoError {
    fn message(&self) -> &str {
        &self.message
    }

    /// Turso sends no result code.
    fn code(&self) -> Option<&str> {
        None
    }

    /// For a `check` constraint, the engine names the constraint in its message.
    fn constraint(&self) -> Option<&str> {
        self.message.strip_prefix("CHECK constraint failed: ")
    }

    /// For unique, primary key, and `not null` failures, the engine names `table.column` in its
    /// message; the table is the part before the first dot.
    fn table(&self) -> Option<&str> {
        let failed = ["UNIQUE", "NOT NULL"]
            .iter()
            .find_map(|prefix| self.message.strip_prefix(&format!("{prefix} constraint failed: ")))?;
        failed.split(',').next()?.trim().split_once('.').map(|(table, _)| table)
    }

    fn kind(&self) -> DatabaseErrorKind {
        self.kind
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The kind of a constraint failure, from the start of the engine's message. A primary key
/// violation reads `UNIQUE constraint failed`, so it is a unique violation here, as in Kiseri's
/// SQLite driver.
fn constraint_kind(message: &str) -> DatabaseErrorKind {
    if message.starts_with("UNIQUE constraint failed") {
        DatabaseErrorKind::UniqueViolation
    } else if message.starts_with("FOREIGN KEY constraint failed") {
        DatabaseErrorKind::ForeignKeyViolation
    } else if message.starts_with("NOT NULL constraint failed") {
        DatabaseErrorKind::NotNullViolation
    } else if message.starts_with("CHECK constraint failed") {
        DatabaseErrorKind::CheckViolation
    } else {
        DatabaseErrorKind::Other
    }
}

/// An error the database reported is a [`Error::Database`], except an interrupt, which is
/// [`Error::Cancelled`]; anything else `turso` reports (a conversion failure, an I/O error) is an
/// [`Error::Driver`].
pub(crate) fn map_error(error: turso::Error) -> Error {
    use turso::Error as E;
    // The enum is not `#[non_exhaustive]` but gains variants between pre-releases, so the last arm
    // stays.
    let (message, kind) = match error {
        E::Interrupt(_) => return Error::Cancelled,
        E::Constraint(message) => {
            let kind = constraint_kind(&message);
            (message, kind)
        }
        E::Busy(message)
        | E::BusySnapshot(message)
        | E::Readonly(message)
        | E::Mismatch(message)
        | E::Error(message)
        | E::Misuse(message)
        | E::Corrupt(message)
        | E::DatabaseFull(message)
        | E::NotAdb(message) => (message, DatabaseErrorKind::Other),
        other => return Error::Driver(Arc::new(other)),
    };
    Error::Database(Arc::new(TursoError { message, kind }))
}

/// The worker thread is gone (a command panicked).
pub(crate) fn worker_stopped() -> Error {
    Error::Driver(Arc::new(std::io::Error::new(
        std::io::ErrorKind::BrokenPipe,
        "the Turso worker thread stopped",
    )))
}

/// A statement text that holds more than one statement: the engine would run the first and drop
/// the rest without a word, so the driver refuses it, with the message `rusqlite` gives.
pub(crate) fn multiple_statements() -> Error {
    Error::Driver(Arc::new(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "Multiple statements provided",
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database_error(error: turso::Error) -> Arc<dyn DatabaseError> {
        match map_error(error) {
            Error::Database(error) => error,
            other => panic!("expected a database error, got {other:?}"),
        }
    }

    #[test]
    fn constraint_messages_map_to_kinds() {
        let kind = |message: &str| database_error(turso::Error::Constraint(message.into())).kind();
        assert_eq!(kind("UNIQUE constraint failed: house.name"), DatabaseErrorKind::UniqueViolation);
        assert_eq!(kind("FOREIGN KEY constraint failed"), DatabaseErrorKind::ForeignKeyViolation);
        assert_eq!(
            kind("NOT NULL constraint failed: wizard.first_name"),
            DatabaseErrorKind::NotNullViolation
        );
        assert_eq!(
            kind("CHECK constraint failed: year_positive"),
            DatabaseErrorKind::CheckViolation
        );
        assert_eq!(kind("nope"), DatabaseErrorKind::Other);
    }

    #[test]
    fn only_a_constraint_variant_gets_a_constraint_kind() {
        let error = database_error(turso::Error::Error("UNIQUE constraint failed: house.name".into()));
        assert_eq!(error.kind(), DatabaseErrorKind::Other);
    }

    #[test]
    fn no_error_carries_a_code() {
        assert_eq!(database_error(turso::Error::Constraint("x".into())).code(), None);
        assert_eq!(database_error(turso::Error::Error("no such table: nope".into())).code(), None);
    }

    #[test]
    fn an_interrupt_is_a_cancel() {
        assert!(matches!(
            map_error(turso::Error::Interrupt("interrupted".into())),
            Error::Cancelled
        ));
    }

    #[test]
    fn other_errors_are_driver_errors() {
        assert!(matches!(map_error(turso::Error::QueryReturnedNoRows), Error::Driver(_)));
    }

    #[test]
    fn names_come_from_the_message() {
        let unique = database_error(turso::Error::Constraint(
            "UNIQUE constraint failed: wizard.first_name, wizard.last_name".into(),
        ));
        assert_eq!(unique.table(), Some("wizard"));
        let not_null = database_error(turso::Error::Constraint("NOT NULL constraint failed: house.name".into()));
        assert_eq!(not_null.table(), Some("house"));
        let check = database_error(turso::Error::Constraint("CHECK constraint failed: year_positive".into()));
        assert_eq!(check.constraint(), Some("year_positive"));
        assert_eq!(check.table(), None);
    }
}
