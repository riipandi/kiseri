//! Mapping `duckdb` errors to Kiseri's.
//!
//! The `duckdb` crate drops the error category of a failed statement: every execution failure is
//! `ErrorCode::Unknown` with the engine's message, and the C API has one `CONSTRAINT` category for
//! unique, primary key, not null, check, and foreign key failures alike. So `code()` is `None` and
//! the kind comes from the message text, which the tests pin to DuckDB 2.0.1's wording.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use kiseri::{DatabaseError, DatabaseErrorKind, Error};

/// An error DuckDB reported: the engine's message and the kind read from it.
#[derive(Debug)]
pub(crate) struct DuckdbError {
    message: String,
    kind: DatabaseErrorKind,
}

impl fmt::Display for DuckdbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for DuckdbError {}

impl DatabaseError for DuckdbError {
    fn message(&self) -> &str {
        &self.message
    }

    /// DuckDB sends no result code.
    fn code(&self) -> Option<&str> {
        None
    }

    /// For `not null` failures the message names `table."column"` (`schema.table."column"` for a
    /// table outside `main`), and for a `check` failure it names the table in quotes.
    fn table(&self) -> Option<&str> {
        if let Some(failed) = self
            .message
            .split_once("NOT NULL constraint failed: ")
            .map(|(_, rest)| rest)
        {
            let mut parts = failed.trim().split('.');
            let (first, second, third) = (parts.next()?, parts.next(), parts.next());
            return match (second, third) {
                (Some(_), None) => Some(first),
                (Some(table), Some(_)) => Some(table),
                _ => None,
            };
        }
        let after = self.message.split_once("CHECK constraint failed on table \"")?.1;
        after.split_once('"').map(|(table, _)| table)
    }

    fn kind(&self) -> DatabaseErrorKind {
        self.kind
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The kind of a failure, from the engine's message. Only a `Constraint Error` has a kind.
fn kind(message: &str) -> DatabaseErrorKind {
    if !message.starts_with("Constraint Error:") {
        DatabaseErrorKind::Other
    } else if message.contains("violates primary key constraint") || message.contains("violates unique constraint") {
        DatabaseErrorKind::UniqueViolation
    } else if message.contains("NOT NULL constraint failed") {
        DatabaseErrorKind::NotNullViolation
    } else if message.contains("CHECK constraint failed") {
        DatabaseErrorKind::CheckViolation
    } else if message.contains("Violates foreign key constraint") {
        DatabaseErrorKind::ForeignKeyViolation
    } else {
        DatabaseErrorKind::Other
    }
}

/// The message with the row's key values taken out. A duplicate key and a foreign key failure quote
/// the key as `"column: value, ..."`, which would put a stored value in a log line or an error page;
/// the rest of the sentence stays, so the kind and the tests that pin it do not change. The closing
/// quote is the last one before the fixed words that follow the key, so a value that holds a quote
/// stays inside the hidden part.
fn hide_key_values(message: String) -> String {
    const KEYS: [(&str, &[&str]); 2] = [
        (
            "Duplicate key \"",
            &["\" violates primary key constraint", "\" violates unique constraint"],
        ),
        (
            "because key \"",
            &[
                "\" does not exist in the referenced table",
                "\" is still referenced by a foreign key",
            ],
        ),
    ];
    for (opening, closings) in KEYS {
        let Some(start) = message.find(opening) else {
            continue;
        };
        let from = start + opening.len();
        let end = closings
            .iter()
            .filter_map(|closing| message[from..].rfind(closing))
            .max();
        if let Some(end) = end {
            return format!("{}(key hidden){}", &message[..from - 1], &message[from + end + 1..]);
        }
        // The key is quoted but its end is not where it should be: hide the rest of the line.
        return format!("{}(key hidden)", &message[..from - 1]);
    }
    message
}

/// A failure DuckDB reported is a [`Error::Database`], except an interrupt, which is
/// [`Error::Cancelled`]; anything else `duckdb` reports (a wrong parameter count, a conversion) is
/// an [`Error::Driver`].
pub(crate) fn map_error(error: duckdb::Error) -> Error {
    let message = match &error {
        duckdb::Error::DuckDBFailure(_, Some(message)) => message.clone(),
        _ => return Error::Driver(Arc::new(error)),
    };
    if message.starts_with("INTERRUPT Error") {
        return Error::Cancelled;
    }
    let message = hide_key_values(message);
    Error::Database(Arc::new(DuckdbError {
        kind: kind(&message),
        message,
    }))
}

/// The worker thread is gone (a command panicked).
pub(crate) fn worker_stopped() -> Error {
    Error::Driver(Arc::new(std::io::Error::new(
        std::io::ErrorKind::BrokenPipe,
        "the DuckDB worker thread stopped",
    )))
}

/// A statement text that holds more than one statement, which `duckdb` would run in full.
pub(crate) fn multiple_statements() -> Error {
    Error::Driver(Arc::new(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "Multiple statements provided",
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database_error(message: &str) -> Arc<dyn DatabaseError> {
        let failure = duckdb::Error::DuckDBFailure(duckdb::ffi::Error::new(1), Some(message.to_owned()));
        match map_error(failure) {
            Error::Database(error) => error,
            other => panic!("expected a database error, got {other:?}"),
        }
    }

    #[test]
    fn a_key_value_never_reaches_the_message() {
        let message = |text: &str| database_error(text).message().to_owned();
        assert_eq!(
            message(r#"Constraint Error: Duplicate key "name: Horcrux" violates unique constraint."#),
            "Constraint Error: Duplicate key (key hidden) violates unique constraint."
        );
        assert_eq!(
            message(r#"Constraint Error: Duplicate key "a: 1, b: 2" violates primary key constraint."#),
            "Constraint Error: Duplicate key (key hidden) violates primary key constraint."
        );
        // A value with a quote and the closing words inside it stays hidden.
        assert_eq!(
            message(
                r#"Constraint Error: Duplicate key "n: x" violates unique constraint" violates unique constraint."#
            ),
            "Constraint Error: Duplicate key (key hidden) violates unique constraint."
        );
        assert_eq!(
            message(
                r#"Constraint Error: Violates foreign key constraint because key "id: 99" does not exist in the referenced table"#
            ),
            "Constraint Error: Violates foreign key constraint because key (key hidden) does not exist in the referenced table"
        );
        assert_eq!(
            message(
                r#"Constraint Error: Violates foreign key constraint because key "h: 1" is still referenced by a foreign key in a different table. If this is unexpected, see the documentation"#
            ),
            "Constraint Error: Violates foreign key constraint because key (key hidden) is still referenced by a foreign key in a different table. If this is unexpected, see the documentation"
        );
        // Without the closing words the rest of the line goes.
        assert_eq!(
            message(r#"Constraint Error: Duplicate key "n: secret" in an unknown shape"#),
            "Constraint Error: Duplicate key (key hidden)"
        );
        assert!(
            !database_error(r#"Constraint Error: Duplicate key "n: secret" violates unique constraint."#)
                .to_string()
                .contains("secret")
        );
    }

    /// The strings DuckDB 2.0.1 writes for each constraint kind.
    #[test]
    fn constraint_messages_map_to_kinds() {
        let kind = |message: &str| database_error(message).kind();
        assert_eq!(
            kind(r#"Constraint Error: Duplicate key "id: 1" violates primary key constraint."#),
            DatabaseErrorKind::UniqueViolation
        );
        assert_eq!(
            kind(r#"Constraint Error: Duplicate key "name: Gryffindor" violates unique constraint."#),
            DatabaseErrorKind::UniqueViolation
        );
        assert_eq!(
            kind(r#"Constraint Error: NOT NULL constraint failed: house."name""#),
            DatabaseErrorKind::NotNullViolation
        );
        assert_eq!(
            kind(r#"Constraint Error: CHECK constraint failed on table "house" with expression CHECK((points >= 0))"#),
            DatabaseErrorKind::CheckViolation
        );
        assert_eq!(
            kind(
                r#"Constraint Error: Violates foreign key constraint because key "id: 99" does not exist in the referenced table"#
            ),
            DatabaseErrorKind::ForeignKeyViolation
        );
        assert_eq!(
            kind(
                r#"Constraint Error: Violates foreign key constraint because key "house_id: 1" is still referenced by a foreign key in a different table. If this is an unexpected constraint violation, please refer to our foreign key limitations in the documentation"#
            ),
            DatabaseErrorKind::ForeignKeyViolation
        );
    }

    #[test]
    fn other_errors_have_no_kind() {
        let kind = |message: &str| database_error(message).kind();
        for message in [
            r#"Parser Error: syntax error at or near "SELEC""#,
            "Catalog Error: Table with name nope does not exist!",
            "Binder Error: Referenced column \"x\" not found",
            "Conversion Error: Could not convert string 'abc' to INT32",
            "Out of Range Error: Overflow in addition of INT32 (2147483647 + 1)!",
            "TransactionContext Error: Conflict on update!",
            "TransactionContext Error: Current transaction is aborted (please ROLLBACK)",
            "IO Error: Could not set lock on file",
            // The words of a constraint failure outside a `Constraint Error` are not one.
            "Binder Error: the text says violates unique constraint",
        ] {
            assert_eq!(kind(message), DatabaseErrorKind::Other, "{message}");
        }
    }

    #[test]
    fn an_interrupt_is_a_cancel() {
        let failure =
            duckdb::Error::DuckDBFailure(duckdb::ffi::Error::new(1), Some("INTERRUPT Error: Interrupted!".to_owned()));
        assert!(matches!(map_error(failure), Error::Cancelled));
    }

    #[test]
    fn no_error_carries_a_code() {
        assert_eq!(database_error("Parser Error: syntax error").code(), None);
        assert_eq!(
            database_error("Constraint Error: NOT NULL constraint failed: house.\"name\"").code(),
            None
        );
    }

    #[test]
    fn the_table_comes_from_a_not_null_or_check_message() {
        let table = |message: &str| database_error(message).table().map(str::to_owned);
        assert_eq!(
            table(r#"Constraint Error: NOT NULL constraint failed: house."name""#).as_deref(),
            Some("house")
        );
        assert_eq!(
            table(r#"Constraint Error: NOT NULL constraint failed: hogwarts.house."name""#).as_deref(),
            Some("house")
        );
        assert_eq!(
            table(r#"Constraint Error: CHECK constraint failed on table "house" with expression CHECK((points >= 0))"#)
                .as_deref(),
            Some("house")
        );
        assert_eq!(
            table(r#"Constraint Error: Duplicate key "id: 1" violates primary key constraint."#),
            None
        );
    }

    #[test]
    fn a_failure_without_a_message_and_other_variants_are_driver_errors() {
        let failure = duckdb::Error::DuckDBFailure(duckdb::ffi::Error::new(1), None);
        assert!(matches!(map_error(failure), Error::Driver(_)));
        assert!(matches!(map_error(duckdb::Error::QueryReturnedNoRows), Error::Driver(_)));
    }
}
