//! MySQL errors mapped onto `kiseri`'s error type.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use deadpool::managed::PoolError;
use kiseri::{DatabaseError, DatabaseErrorKind, Error};
use mysql_async::Error as MyError;
use mysql_async::UrlError;

use crate::pool::ConnectError;

/// `ER_DUP_ENTRY` and `ER_DUP_ENTRY_WITH_KEY_NAME`.
const UNIQUE_CODES: [u16; 2] = [1062, 1586];
/// `ER_BAD_NULL_ERROR`.
const NOT_NULL_CODE: u16 = 1048;
/// `ER_ROW_IS_REFERENCED_2` (a parent row still has children) and `ER_NO_REFERENCED_ROW_2` (a
/// child row names no parent).
const FOREIGN_KEY_CODES: [u16; 2] = [1451, 1452];
/// `ER_CHECK_CONSTRAINT_VIOLATED` on MySQL, and `ER_CONSTRAINT_FAILED` on MariaDB, which reports a
/// failed check as 4025.
const CHECK_CODES: [u16; 2] = [3819, 4025];
/// `ER_QUERY_INTERRUPTED`, the answer to `KILL QUERY`, and `ER_QUERY_TIMEOUT`, the answer to
/// `max_execution_time`.
const CANCELLED_CODES: [u16; 2] = [1317, 3024];
/// `ER_LOCK_DEADLOCK`: the server rolled the whole transaction back.
const DEADLOCK_CODE: &str = "1213";

/// An error the MySQL server sent for a query: the error number, the SQLSTATE, the message, and the
/// constraint and table involved. [`Error::Database`] holds it, and [`DatabaseError::as_any`]
/// downcasts to this type.
///
/// [`code`](DatabaseError::code) is the error number as text (`"1062"`), the number MySQL's own
/// clients show, not the five-character SQLSTATE, which MySQL shares between many errors
/// ([`sql_state`](Self::sql_state)).
///
/// The message is the server's, with one change: a duplicate entry error names the value that
/// collided (`Duplicate entry 'harry@hogwarts.example' for key 'wizard.email'`), and an error that
/// is logged or sent to a client must not carry row values, so the value is left out
/// (`Duplicate entry for key 'wizard.email'`). Other messages can still quote a value the server
/// failed to parse (`Incorrect integer value: 'abc' for column ..`).
///
/// Since v0.3.0.
#[derive(Clone)]
pub struct MysqlError {
    number: u16,
    code: String,
    state: String,
    message: String,
    constraint: Option<String>,
    table: Option<String>,
}

impl MysqlError {
    pub(crate) fn from_server(error: &mysql_async::ServerError) -> Self {
        let (message, constraint, table) = parse_message(error.code, &error.message);
        Self {
            number: error.code,
            code: error.code.to_string(),
            state: error.state.clone(),
            message,
            constraint,
            table,
        }
    }

    /// The five-character SQLSTATE of the error. MySQL gives many errors the same one (`23000`
    /// for a unique, a not null, and a foreign key violation alike), so use
    /// [`code`](DatabaseError::code) or [`kind`](DatabaseError::kind) to tell them apart.
    ///
    /// Since v0.3.0.
    pub fn sql_state(&self) -> &str {
        &self.state
    }
}

impl fmt::Display for MysqlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "error {} ({}): {}", self.code, self.state, self.message)
    }
}

impl fmt::Debug for MysqlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MysqlError")
            .field("code", &self.code)
            .field("state", &self.state)
            .field("message", &self.message)
            .field("constraint", &self.constraint)
            .field("table", &self.table)
            .finish()
    }
}

impl std::error::Error for MysqlError {}

impl DatabaseError for MysqlError {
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
        if UNIQUE_CODES.contains(&self.number) {
            DatabaseErrorKind::UniqueViolation
        } else if FOREIGN_KEY_CODES.contains(&self.number) {
            DatabaseErrorKind::ForeignKeyViolation
        } else if self.number == NOT_NULL_CODE {
            DatabaseErrorKind::NotNullViolation
        } else if CHECK_CODES.contains(&self.number) {
            DatabaseErrorKind::CheckViolation
        } else {
            DatabaseErrorKind::Other
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The text between the first `open` and the next `close` after it, with `open` ending at `from`.
fn between<'a>(text: &'a str, open: &str, close: char) -> Option<&'a str> {
    let start = text.find(open)? + open.len();
    let end = text[start..].find(close)? + start;
    Some(&text[start..end])
}

/// The message with row values removed, and the constraint and table it names. The server gives
/// neither as a field, so they are read from the message, in the forms of MySQL 8.4 and 9.x.
fn parse_message(code: u16, message: &str) -> (String, Option<String>, Option<String>) {
    if UNIQUE_CODES.contains(&code) {
        // `Duplicate entry 'value' for key 'table.index'`: the value is quoted and may itself hold
        // `' for key '`, so the key is whatever follows the last one.
        if let Some(at) = message.rfind("' for key '") {
            let key = message[at + "' for key '".len()..].trim_end_matches('\'');
            let (table, index) = match key.split_once('.') {
                Some((table, index)) => (Some(table.to_owned()), index.to_owned()),
                None => (None, key.to_owned()),
            };
            return (format!("Duplicate entry for key '{key}'"), Some(index), table);
        }
    } else if FOREIGN_KEY_CODES.contains(&code) {
        // `.. foreign key constraint fails (`db`.`child`, CONSTRAINT `fk` FOREIGN KEY ..`
        let constraint = between(message, "CONSTRAINT `", '`').map(str::to_owned);
        let table = between(message, "(`", '`').and_then(|_| {
            let after_schema = message.split_once("(`")?.1.split_once("`.`")?.1;
            Some(after_schema.split_once('`')?.0.to_owned())
        });
        return (message.to_owned(), constraint, table);
    } else if CHECK_CODES.contains(&code) {
        // MySQL: `Check constraint 'name' is violated.`; MariaDB: ``CONSTRAINT `name` failed for
        // `db`.`table```.
        let constraint = between(message, "Check constraint '", '\'')
            .or_else(|| between(message, "CONSTRAINT `", '`'))
            .map(str::to_owned);
        let table = message
            .split_once(" failed for `")
            .and_then(|(_, rest)| rest.split_once("`.`"))
            .and_then(|(_, rest)| rest.split_once('`'))
            .map(|(table, _)| table.to_owned());
        return (message.to_owned(), constraint, table);
    }
    (message.to_owned(), None, None)
}

/// A text-protocol statement that is not exactly one control statement. `mysql_async` sets
/// `CLIENT_MULTI_STATEMENTS`, so a second statement after `;` would otherwise run.
pub(crate) fn multiple_statements() -> Error {
    Error::Driver(Arc::new(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "Multiple statements provided",
    )))
}

/// A server error becomes [`Error::Database`], except a query the server interrupted (`KILL QUERY`,
/// `max_execution_time`), which is [`Error::Cancelled`]; anything else (I/O, a closed connection, a
/// value the server could not be sent) becomes [`Error::Driver`]. A URL parameter whose value
/// `mysql_async` rejects names the parameter and leaves the value out: the value can be a secret,
/// and the connection string never appears in an error.
pub(crate) fn map_error(error: MyError) -> Error {
    match &error {
        MyError::Server(server) if CANCELLED_CODES.contains(&server.code) => Error::Cancelled,
        MyError::Server(server) => Error::Database(Arc::new(MysqlError::from_server(server))),
        MyError::Url(UrlError::InvalidParamValue { param, .. }) => Error::Driver(Arc::new(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("Invalid value for connection URL parameter `{param}'"),
        ))),
        _ => Error::Driver(Arc::new(error)),
    }
}

/// A server error while opening a connection (a wrong password, an unknown database) keeps its
/// kind through [`map_error`]; waiting too long for a free pooled connection is
/// [`Error::ConnectionBusy`], decided where the wait is timed; everything else (an unreachable
/// host, a connect timeout, a refused MariaDB server, a closed pool) is [`Error::Driver`].
pub(crate) fn map_pool_error(error: PoolError<ConnectError>) -> Error {
    match error {
        PoolError::Backend(ConnectError::Mysql(error)) => map_error(error),
        other => Error::Driver(Arc::new(other)),
    }
}

/// Whether `error` is the server's report that it rolled the open transaction back.
pub(crate) fn is_deadlock(error: &Error) -> bool {
    matches!(error, Error::Database(error) if error.code() == Some(DEADLOCK_CODE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(code: u16, state: &str, message: &str) -> MyError {
        MyError::Server(mysql_async::ServerError {
            code,
            message: message.to_owned(),
            state: state.to_owned(),
        })
    }

    fn database(error: Error) -> Arc<dyn DatabaseError> {
        match error {
            Error::Database(error) => error,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_duplicate_entry_keeps_its_key_and_loses_its_value() {
        let error = database(map_error(server(
            1062,
            "23000",
            "Duplicate entry 'harry@hogwarts.example' for key 'wizard.email'",
        )));
        assert_eq!(error.kind(), DatabaseErrorKind::UniqueViolation);
        assert_eq!(error.code(), Some("1062"));
        assert_eq!(error.table(), Some("wizard"));
        assert_eq!(error.constraint(), Some("email"));
        assert_eq!(error.message(), "Duplicate entry for key 'wizard.email'");
        assert!(!error.to_string().contains("hogwarts.example"), "{error}");
    }

    #[test]
    fn a_value_that_holds_the_key_text_does_not_move_the_key() {
        let error = database(map_error(server(
            1062,
            "23000",
            "Duplicate entry 'a' for key 'b' for key 'wizard.PRIMARY'",
        )));
        assert_eq!(error.constraint(), Some("PRIMARY"));
        assert_eq!(error.table(), Some("wizard"));
        assert_eq!(error.message(), "Duplicate entry for key 'wizard.PRIMARY'");
    }

    #[test]
    fn a_foreign_key_names_its_constraint_and_table() {
        let error = database(map_error(server(
            1452,
            "23000",
            "Cannot add or update a child row: a foreign key constraint fails (`hogwarts`.`wizard`, \
             CONSTRAINT `wizard_house_fk` FOREIGN KEY (`house_id`) REFERENCES `house` (`id`))",
        )));
        assert_eq!(error.kind(), DatabaseErrorKind::ForeignKeyViolation);
        assert_eq!(error.constraint(), Some("wizard_house_fk"));
        assert_eq!(error.table(), Some("wizard"));
    }

    #[test]
    fn each_other_code_has_its_kind() {
        let kind = |code, message: &str| database(map_error(server(code, "23000", message))).kind();
        assert_eq!(kind(1048, "Column 'name' cannot be null"), DatabaseErrorKind::NotNullViolation);
        assert_eq!(
            kind(1451, "Cannot delete or update a parent row"),
            DatabaseErrorKind::ForeignKeyViolation
        );
        assert_eq!(
            kind(3819, "Check constraint 'power_positive' is violated."),
            DatabaseErrorKind::CheckViolation
        );
        assert_eq!(kind(1146, "Table 'hogwarts.owl' doesn't exist"), DatabaseErrorKind::Other);
        let check = database(map_error(server(
            3819,
            "HY000",
            "Check constraint 'power_positive' is violated.",
        )));
        assert_eq!(check.constraint(), Some("power_positive"));
        assert_eq!(database(map_error(server(1146, "42S02", "x"))).code(), Some("1146"));
    }

    #[test]
    fn mariadb_reports_a_failed_check_as_4025_and_names_the_constraint_and_table() {
        let error = database(map_error(server(
            4025,
            "23000",
            "CONSTRAINT `power_positive` failed for `hogwarts`.`wand`",
        )));
        assert_eq!(error.kind(), DatabaseErrorKind::CheckViolation);
        assert_eq!(error.code(), Some("4025"));
        assert_eq!(error.constraint(), Some("power_positive"));
        assert_eq!(error.table(), Some("wand"));
    }

    #[test]
    fn an_interrupted_query_is_cancelled() {
        assert!(matches!(
            map_error(server(1317, "70100", "Query execution was interrupted")),
            Error::Cancelled
        ));
        assert!(matches!(
            map_error(server(
                3024,
                "HY000",
                "Query execution was interrupted, maximum statement execution time exceeded"
            )),
            Error::Cancelled
        ));
    }

    #[test]
    fn a_deadlock_is_found_by_its_code() {
        assert!(is_deadlock(&map_error(server(
            1213,
            "40001",
            "Deadlock found when trying to get lock"
        ))));
        assert!(!is_deadlock(&map_error(server(
            1062,
            "23000",
            "Duplicate entry 'x' for key 'y'"
        ))));
    }

    #[test]
    fn an_io_failure_is_a_driver_error() {
        let io = std::io::Error::other("connection reset");
        assert!(matches!(map_error(MyError::Io(mysql_async::IoError::Io(io))), Error::Driver(_)));
    }

    #[test]
    fn a_bad_url_parameter_names_the_parameter_and_omits_the_value() {
        let error = map_error(MyError::Url(mysql_async::UrlError::InvalidParamValue {
            param: "require_ssl".to_owned(),
            value: "SECRETPW".to_owned(),
        }));
        let shown = error.to_string();
        assert!(shown.contains("require_ssl"), "{shown}");
        assert!(!shown.contains("SECRETPW"), "{shown}");
        let debug = format!("{error:?}");
        assert!(!debug.contains("SECRETPW"), "{debug}");
    }
}
