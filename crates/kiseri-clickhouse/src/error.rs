//! ClickHouse errors mapped onto `kiseri`'s error type.

use std::any::Any;
use std::fmt;
use std::io;
use std::sync::Arc;

use clickhouse::error::Error as ClientError;
use kiseri::{DatabaseError, DatabaseErrorKind, Error};

/// A null in a column that is not nullable, whatever else went wrong.
const NOT_NULL_CODE: &str = "349";
/// A value of the wrong type, which is a null in a column that is not nullable when the message
/// says so: `TYPE_MISMATCH` and `CANNOT_CONVERT_TYPE`.
const MISMATCH_CODES: [&str; 2] = ["53", "70"];
/// `VIOLATED_CONSTRAINT`.
const CHECK_CODE: &str = "469";
/// `QUERY_WAS_CANCELLED` and `QUERY_WAS_CANCELLED_BY_CLIENT`.
const CANCELLED_CODES: [&str; 2] = ["394", "735"];

/// An error the ClickHouse server sent for a statement: its code, the message, and the constraint
/// and table involved. [`Error::Database`] holds it, and [`DatabaseError::as_any`] downcasts to
/// this type.
///
/// [`code`](DatabaseError::code) is ClickHouse's error number as text (`"60"` for a table that does
/// not exist).
///
/// The message is the server's, with one change: a failed check and a row that does not parse print
/// the values of the row, and an error that is logged or sent to a client must not carry them, so
/// they are left out. Other messages can still quote a value the server failed to convert (`Cannot
/// parse string 'abc' as Int32`).
///
/// Since v0.9.0.
#[derive(Clone, Debug)]
pub struct ClickhouseError {
    code: String,
    message: String,
    constraint: Option<String>,
    table: Option<String>,
}

impl ClickhouseError {
    /// Reads `Code: 60. DB::Exception: message`; `None` for text that is not the server's, such as
    /// a proxy's error page.
    fn parse(text: &str) -> Option<Self> {
        let rest = &text[text.find("Code: ")? + "Code: ".len()..];
        let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        let (code, rest) = rest.split_at(digits);
        if code.is_empty() {
            return None;
        }
        let message = rest.trim_start_matches(['.', ',', ' ']);
        let message = message.strip_prefix("DB::Exception: ").unwrap_or(message);
        let failed_check = code == CHECK_CODE;
        Some(Self {
            code: code.to_owned(),
            message: without_row_values(message).to_owned(),
            constraint: failed_check
                .then(|| between(message, "Constraint `", "`"))
                .flatten()
                .map(str::to_owned),
            // `for table database.name (uuid) is violated`
            table: failed_check
                .then(|| between(message, " for table ", " "))
                .flatten()
                .map(|name| name.rsplit('.').next().unwrap_or(name).to_owned()),
        })
    }
}

/// `message` up to the row values: `Column values: k = -5` of a failed check, and the listing of
/// the row's columns under `Row 1:` when a row does not parse, which quotes the text before it too.
fn without_row_values(message: &str) -> &str {
    let mut end = message.len();
    for start in [" Column values: ", " before: ", "(at row ", "\nRow "] {
        end = end.min(message.find(start).unwrap_or(end));
    }
    message[..end].trim_end_matches([' ', ':', '\n'])
}

fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let rest = &text[text.find(open)? + open.len()..];
    Some(&rest[..rest.find(close)?])
}

impl fmt::Display for ClickhouseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "error {}: {}", self.code, self.message)
    }
}

impl std::error::Error for ClickhouseError {}

impl DatabaseError for ClickhouseError {
    fn message(&self) -> &str {
        &self.message
    }

    fn code(&self) -> Option<&str> {
        Some(&self.code)
    }

    fn constraint(&self) -> Option<&str> {
        self.constraint.as_deref()
    }

    fn table(&self) -> Option<&str> {
        self.table.as_deref()
    }

    fn kind(&self) -> DatabaseErrorKind {
        let code = self.code.as_str();
        if code == NOT_NULL_CODE || (MISMATCH_CODES.contains(&code) && self.message.contains("NULL")) {
            DatabaseErrorKind::NotNullViolation
        } else if code == CHECK_CODE {
            DatabaseErrorKind::CheckViolation
        } else {
            DatabaseErrorKind::Other
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// An error the server sent becomes [`Error::Database`], except a statement it cancelled, which is
/// [`Error::Cancelled`]; anything else (the network, a proxy's answer) is [`Error::Driver`].
pub(crate) fn map_error(error: ClientError) -> Error {
    if let ClientError::BadResponse(text) = &error
        && let Some(database) = ClickhouseError::parse(text)
    {
        if CANCELLED_CODES.contains(&database.code.as_str()) {
            return Error::Cancelled;
        }
        return Error::Database(Arc::new(database));
    }
    Error::Driver(Arc::new(error))
}

pub(crate) fn invalid(message: impl Into<String>) -> Error {
    Error::Driver(Arc::new(io::Error::new(io::ErrorKind::InvalidInput, message.into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database(text: &str) -> Arc<dyn DatabaseError> {
        match map_error(ClientError::BadResponse(text.to_owned())) {
            Error::Database(error) => error,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_failed_check_names_its_constraint_and_table_and_loses_the_values() {
        let error = database(
            "Code: 469. DB::Exception: Constraint `positive` for table hogwarts.wizard \
             (3c794484-f90f-4c17-916c-1e8ec73b6fb4) is violated at row 1. Expression: (k > 0). Column values: k = -5: \
             While executing WaitForAsyncInsert. (VIOLATED_CONSTRAINT) (version 26.8.73.10 (official build))",
        );
        assert_eq!(error.kind(), DatabaseErrorKind::CheckViolation);
        assert_eq!(error.code(), Some("469"));
        assert_eq!(error.constraint(), Some("positive"));
        assert_eq!(error.table(), Some("wizard"));
        assert!(error.message().ends_with("Expression: (k > 0)."), "{error}");
    }

    #[test]
    fn a_row_that_does_not_parse_loses_its_values() {
        let error = database(
            "Code: 27. DB::Exception: Cannot parse input: expected '\"' before: 'alohomora\"]': (while reading the value of \
             key c2): (at row 1)\n: \nRow 1:\nColumn 1,   name: c2, type: Int64, parsed text: \"alohomora\"",
        );
        assert_eq!(error.message(), "Cannot parse input: expected '\"'");
        assert!(!format!("{error:?}").contains("alohomora"));
    }

    #[test]
    fn a_null_in_a_column_that_is_not_nullable_has_its_kind() {
        for text in [
            "Code: 349. DB::Exception: Cannot convert NULL value to non-Nullable type",
            "Code: 53. DB::Exception: Cannot insert NULL value into a column of type 'Int32'",
            "Code: 70. DB::Exception: Cannot convert NULL to a non-nullable type",
        ] {
            assert_eq!(database(text).kind(), DatabaseErrorKind::NotNullViolation, "{text}");
        }
        let error = database("Code: 53. DB::Exception: Cannot convert string 'abc' to type Int32");
        assert_eq!(error.kind(), DatabaseErrorKind::Other);
    }

    #[test]
    fn a_missing_table_a_form_error_and_a_cancelled_query() {
        let error = database("Code: 60. DB::Exception: Unknown table expression identifier 'azkaban'.");
        assert_eq!((error.code(), error.kind()), (Some("60"), DatabaseErrorKind::Other));
        let error = database("Poco::Exception. Code: 1000, e.code() = 0, HTML Form Exception: Field value too long");
        assert_eq!(error.code(), Some("1000"));
        let error = map_error(ClientError::BadResponse("Code: 394. DB::Exception: Query was cancelled".into()));
        assert!(matches!(error, Error::Cancelled));
        let error = map_error(ClientError::BadResponse("502 Bad Gateway".into()));
        assert!(matches!(error, Error::Driver(_)));
    }
}
