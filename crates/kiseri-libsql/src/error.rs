//! Mapping `libsql` errors to Kiseri's.
//!
//! A remote failure is `libsql::Error::Hrana` holding an error type that is not public, so the
//! driver reads its text. The server sends the primary result code only (`SQLITE_CONSTRAINT` for
//! every constraint), so `code()` is `None` and the kind comes from the message, as SQLite words
//! it.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use kiseri::{DatabaseError, DatabaseErrorKind, Error};

/// An error the server reported: its message and the kind read from it.
#[derive(Debug)]
pub(crate) struct LibsqlError {
    message: String,
    kind: DatabaseErrorKind,
}

impl fmt::Display for LibsqlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for LibsqlError {}

impl DatabaseError for LibsqlError {
    fn message(&self) -> &str {
        &self.message
    }

    /// The server sends no extended result code.
    fn code(&self) -> Option<&str> {
        None
    }

    /// For a `check` constraint, the message names the constraint.
    fn constraint(&self) -> Option<&str> {
        self.message.strip_prefix("CHECK constraint failed: ")
    }

    /// For unique, primary key, and `not null` failures, the message names `table.column`; the table
    /// is the part before the first dot.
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

/// The kind of a failure, from the start of the message. A primary key violation reads `UNIQUE
/// constraint failed`, so it is a unique violation here, as in Kiseri's SQLite driver.
fn kind_of(message: &str) -> DatabaseErrorKind {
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

/// What a failed call tells the driver besides the error.
pub(crate) struct Mapped {
    pub(crate) error: Error,
    /// The stream is gone or unusable (the server expired it, ended the transaction, or no longer
    /// knows the baton), so the connection must not be used again.
    pub(crate) stream_lost: bool,
}

/// The text a server error carries after `SQLite error: `, without the framing of the shapes the
/// client builds around it:
///
/// - `stream error: Error { message: "SQLite error: ...", code: "SQLITE_CONSTRAINT" }`
/// - `cursor error: error at step 0: (error code: SQLITE_CONSTRAINT) SQLite error: ...`
/// - `api error: SQLite error: ...`
fn server_message(text: &str) -> Option<String> {
    // `SQL input error` is how the server words a statement SQLite cannot parse.
    const MARKS: [&str; 2] = ["SQLite error: ", "SQL input error: "];
    let (start, mark) = MARKS.iter().find_map(|mark| text.find(mark).map(|at| (at, mark)))?;
    let rest = &text[start + mark.len()..];
    let end = rest.find("\", code: \"").unwrap_or(rest.len());
    // `libsql::Error::Hrana` displays as Hrana: `<text>`, so the text ends before a closing backtick.
    let message = rest[..end].trim_end();
    Some(message.strip_suffix('`').unwrap_or(message).trim_end().to_owned())
}

/// Whether the text says the server dropped the stream of this connection.
fn is_stream_loss(text: &str) -> bool {
    ["STREAM_EXPIRED", "TRANSACTION_TIMEOUT", "invalid baton"]
        .iter()
        .any(|marker| text.contains(marker))
}

/// An error the server reported is an [`Error::Database`], except an interrupt, which is
/// [`Error::Cancelled`]; a transaction or stream the server ended is
/// [`Error::TransactionAborted`] when `in_transaction`; anything else (a connection, DNS, or TLS
/// failure, a client-side refusal) is an [`Error::Driver`].
pub(crate) fn map_error(error: libsql::Error, in_transaction: bool) -> Mapped {
    use libsql::Error as E;
    let text = error.to_string();
    if is_stream_loss(&text) {
        let error = if in_transaction {
            Error::TransactionAborted
        } else {
            Error::Driver(Arc::new(std::io::Error::new(
                std::io::ErrorKind::ConnectionReset,
                "the server ended the stream of this connection",
            )))
        };
        return Mapped {
            error,
            stream_lost: true,
        };
    }
    let error = match &error {
        E::Hrana(_) => match server_message(&text) {
            Some(_) if text.contains("SQLITE_INTERRUPT") => Error::Cancelled,
            Some(message) => database(message),
            None => Error::Driver(Arc::new(error)),
        },
        // The client parses SQL before it sends it, and refuses what it cannot read.
        E::Sqlite3SyntaxError(..) | E::Sqlite3UnsupportedStatement | E::Sqlite3ParserError(_) => database(text),
        _ => Error::Driver(Arc::new(error)),
    };
    Mapped {
        error,
        stream_lost: false,
    }
}

fn database(message: String) -> Error {
    let kind = kind_of(&message);
    Error::Database(Arc::new(LibsqlError { message, kind }))
}

/// A statement text that holds more than one statement: the client runs the first and drops the
/// rest without a word, so the driver refuses it, with the message `rusqlite` gives.
pub(crate) fn multiple_statements() -> Error {
    Error::Driver(Arc::new(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "Multiple statements provided",
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hrana(text: &str) -> libsql::Error {
        libsql::Error::Hrana(text.to_owned().into())
    }

    fn database_error(text: &str) -> Arc<dyn DatabaseError> {
        match map_error(hrana(text), false).error {
            Error::Database(error) => error,
            other => panic!("expected a database error, got {other:?}"),
        }
    }

    #[test]
    fn every_shape_of_a_constraint_failure_maps_to_its_kind() {
        let shapes = [
            "stream error: Error { message: \"SQLite error: UNIQUE constraint failed: house.name\", code: \"SQLITE_CONSTRAINT\" }",
            "cursor error: error at step 0: (error code: SQLITE_CONSTRAINT) SQLite error: UNIQUE constraint failed: house.name",
            "api error: SQLite error: UNIQUE constraint failed: house.name",
        ];
        for shape in shapes {
            let error = database_error(shape);
            assert_eq!(error.kind(), DatabaseErrorKind::UniqueViolation, "{shape}");
            assert_eq!(error.message(), "UNIQUE constraint failed: house.name", "{shape}");
            assert_eq!(error.table(), Some("house"));
            assert_eq!(error.code(), None);
        }
    }

    #[test]
    fn the_other_constraint_kinds_come_from_the_message() {
        let kind = |message: &str| database_error(&format!("api error: SQLite error: {message}")).kind();
        assert_eq!(kind("FOREIGN KEY constraint failed"), DatabaseErrorKind::ForeignKeyViolation);
        assert_eq!(
            kind("NOT NULL constraint failed: wizard.first_name"),
            DatabaseErrorKind::NotNullViolation
        );
        assert_eq!(
            kind("CHECK constraint failed: year_positive"),
            DatabaseErrorKind::CheckViolation
        );
        assert_eq!(kind("no such table: nope"), DatabaseErrorKind::Other);
    }

    #[test]
    fn a_check_constraint_is_named() {
        let error = database_error("api error: SQLite error: CHECK constraint failed: year_positive");
        assert_eq!(error.constraint(), Some("year_positive"));
        assert_eq!(error.table(), None);
    }

    #[test]
    fn a_syntax_error_the_server_found_is_a_database_error() {
        let error = database_error(
            "stream error: Error { message: \"SQL input error: near \\\"1\\\": syntax error (at offset 38)\", code: \"SQL_INPUT_ERROR\" }",
        );
        assert_eq!(error.kind(), DatabaseErrorKind::Other);
        assert!(error.message().starts_with("near"), "{}", error.message());
    }

    #[test]
    fn an_interrupt_is_a_cancel() {
        let text = "stream error: Error { message: \"SQLite error: interrupted\", code: \"SQLITE_INTERRUPT\" }";
        assert!(matches!(map_error(hrana(text), false).error, Error::Cancelled));
    }

    #[test]
    fn an_expired_stream_is_lost_and_ends_a_transaction() {
        let text = "api error: status=400 Bad Request, body={\"message\":\"The stream has expired due to inactivity\",\"code\":\"STREAM_EXPIRED\"}";
        let outside = map_error(hrana(text), false);
        assert!(outside.stream_lost);
        assert!(matches!(outside.error, Error::Driver(_)));
        let inside = map_error(hrana(text), true);
        assert!(inside.stream_lost);
        assert!(matches!(inside.error, Error::TransactionAborted));
        assert!(map_error(hrana("api error: Received an invalid baton"), true).stream_lost);
    }

    #[test]
    fn a_connection_failure_is_a_driver_error() {
        let mapped = map_error(
            hrana("http error: error trying to connect: tcp connect error: Connection refused"),
            false,
        );
        assert!(!mapped.stream_lost);
        assert!(matches!(mapped.error, Error::Driver(_)));
    }

    #[test]
    fn a_client_side_syntax_error_is_a_database_error() {
        let mapped = map_error(libsql::Error::Sqlite3SyntaxError(1, 5, "selec".into()), false);
        assert!(matches!(mapped.error, Error::Database(_)));
    }
}
