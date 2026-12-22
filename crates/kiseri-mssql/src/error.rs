//! SQL Server errors mapped onto `kiseri`'s error type.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use deadpool::managed::PoolError;
use kiseri::{DatabaseError, DatabaseErrorKind, Error};
use tiberius::error::Error as TdsError;

use crate::pool::ConnectError;

/// A primary key or unique constraint (2627) and a unique index (2601).
const UNIQUE_NUMBERS: [u32; 2] = [2627, 2601];
/// A `null` in a column that does not allow it.
const NOT_NULL_NUMBER: u32 = 515;
/// A foreign key or a check constraint: one number for both, told apart by the message.
const CONSTRAINT_NUMBER: u32 = 547;
/// "Cannot continue the execution because the session is in the kill state", the answer to `KILL`.
const KILLED_NUMBER: u32 = 596;
/// The text the server puts before the value of a duplicate key, at the end of the message.
const DUPLICATE_VALUE: &str = "The duplicate key value is";

/// An error the SQL Server sent for a query: the error number, the state and class (severity),
/// the message, and the constraint and table involved. [`Error::Database`] holds it, and
/// [`DatabaseError::as_any`] downcasts to this type.
///
/// [`code`](DatabaseError::code) is the error number as text (`"2627"`), the number SQL Server's own
/// clients show.
///
/// The message is the server's, with one change: a duplicate key error names the value that
/// collided (`The duplicate key value is (Gryffindor)`), and an error that is logged or sent to a
/// client must not carry row values, so that sentence is left out. A message in a language this
/// crate does not know is replaced by a fixed text for the same reason. Other messages can still
/// quote a value the server failed to convert (`Conversion failed when converting the nvarchar
/// value 'abc' to data type int`).
///
/// Since v0.7.0.
#[derive(Clone)]
pub struct MssqlError {
    number: u32,
    code: String,
    state: u8,
    class: u8,
    message: String,
    constraint: Option<String>,
    table: Option<String>,
}

impl MssqlError {
    pub(crate) fn from_server(error: &tiberius::error::TokenError) -> Self {
        let number = error.code();
        let (message, constraint, table) = parse_message(number, error.message());
        Self {
            number,
            code: number.to_string(),
            state: error.state(),
            class: error.class(),
            message,
            constraint,
            table,
        }
    }

    /// The error's state, which tells apart the places in the server that raise the same number.
    ///
    /// Since v0.7.0.
    pub fn state(&self) -> u8 {
        self.state
    }

    /// The error's class, its severity: 11 to 16 can be fixed by the caller, 20 and above end the
    /// connection.
    ///
    /// Since v0.7.0.
    pub fn class(&self) -> u8 {
        self.class
    }
}

impl fmt::Display for MssqlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "error {} (state {}, class {}): {}",
            self.code, self.state, self.class, self.message
        )
    }
}

impl fmt::Debug for MssqlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MssqlError")
            .field("code", &self.code)
            .field("state", &self.state)
            .field("class", &self.class)
            .field("message", &self.message)
            .field("constraint", &self.constraint)
            .field("table", &self.table)
            .finish()
    }
}

impl std::error::Error for MssqlError {}

impl DatabaseError for MssqlError {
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
        if UNIQUE_NUMBERS.contains(&self.number) {
            DatabaseErrorKind::UniqueViolation
        } else if self.number == NOT_NULL_NUMBER {
            DatabaseErrorKind::NotNullViolation
        } else if self.number == CONSTRAINT_NUMBER {
            // One number covers a foreign key (from either side: `FOREIGN KEY` on an insert or
            // update of the child, `REFERENCE` on a delete or update of the parent) and a check.
            if self.message.contains("FOREIGN KEY constraint") || self.message.contains("REFERENCE constraint") {
                DatabaseErrorKind::ForeignKeyViolation
            } else if self.message.contains("CHECK constraint") {
                DatabaseErrorKind::CheckViolation
            } else {
                DatabaseErrorKind::Other
            }
        } else {
            DatabaseErrorKind::Other
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The text between the first `open` and the next `close` after it.
fn between<'a>(text: &'a str, open: &str, close: char) -> Option<&'a str> {
    let start = text.find(open)? + open.len();
    let end = text[start..].find(close)? + start;
    Some(&text[start..end])
}

/// A name the server prints as `db.schema.table`, `schema.table`, or `table`: the table alone.
fn table_name(qualified: &str) -> String {
    qualified.rsplit('.').next().unwrap_or(qualified).to_owned()
}

/// The message with row values removed, and the constraint and table it names. The server gives
/// neither as a field, so they are read from the message, in the English forms of SQL Server 2022
/// and 2025.
fn parse_message(number: u32, message: &str) -> (String, Option<String>, Option<String>) {
    if UNIQUE_NUMBERS.contains(&number) {
        // 2627: `Violation of PRIMARY KEY constraint 'PK_x'. Cannot insert duplicate key in object
        // 'dbo.t'. The duplicate key value is (v).`
        // 2601: `Cannot insert duplicate key row in object 'dbo.t' with unique index 'ix'. The duplicate
        // key value is (v).`
        // The value ends the message, and may hold `)`, `.`, and quotes, so everything from the
        // sentence on is cut.
        let Some(at) = message.find(DUPLICATE_VALUE) else {
            return (
                "Cannot insert duplicate key (the server's message is withheld because it can name the value)"
                    .to_owned(),
                None,
                None,
            );
        };
        let constraint = between(message, "constraint '", '\'')
            .or_else(|| between(message, "unique index '", '\''))
            .map(str::to_owned);
        let table = between(message, "in object '", '\'').map(table_name);
        return (message[..at].trim_end().to_owned(), constraint, table);
    }
    if number == NOT_NULL_NUMBER {
        // `Cannot insert the value NULL into column 'c', table 'db.dbo.t'; column does not allow nulls.`
        let table = between(message, "table '", '\'').map(table_name);
        return (message.to_owned(), None, table);
    }
    if number == CONSTRAINT_NUMBER {
        // `The INSERT statement conflicted with the FOREIGN KEY constraint "FK_x". The conflict
        // occurred in database "db", table "dbo.t", column 'c'.`
        let constraint = between(message, "constraint \"", '"').map(str::to_owned);
        let table = between(message, "table \"", '"').map(table_name);
        return (message.to_owned(), constraint, table);
    }
    (message.to_owned(), None, None)
}

/// A server error becomes [`Error::Database`], except a query the server killed, which is
/// [`Error::Cancelled`]; anything else (I/O, TLS, a value the server could not be sent) becomes
/// [`Error::Driver`].
pub(crate) fn map_error(error: TdsError) -> Error {
    match &error {
        TdsError::Server(server) if server.code() == KILLED_NUMBER => Error::Cancelled,
        TdsError::Server(server) => Error::Database(Arc::new(MssqlError::from_server(server))),
        _ => Error::Driver(Arc::new(error)),
    }
}

/// A server error while opening a connection (a wrong password, an unknown database) keeps its kind
/// through [`map_error`]; waiting too long for a free pooled connection is
/// [`Error::ConnectionBusy`], decided where the wait is timed; everything else (an unreachable
/// host, a connect timeout, a failed TLS handshake, a closed pool) is [`Error::Driver`].
pub(crate) fn map_pool_error(error: PoolError<ConnectError>) -> Error {
    match error {
        PoolError::Backend(ConnectError::Tds(error)) => map_error(error),
        other => Error::Driver(Arc::new(other)),
    }
}

/// Whether the server's answer leaves the connection unusable: anything but a server error (the
/// server's errors end a statement, and the connection goes on).
pub(crate) fn is_fatal(error: &TdsError) -> bool {
    match error {
        TdsError::Server(server) => server.class() >= 20,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapped(number: u32, message: &str) -> MssqlError {
        let (message, constraint, table) = parse_message(number, message);
        MssqlError {
            number,
            code: number.to_string(),
            state: 1,
            class: 14,
            message,
            constraint,
            table,
        }
    }

    #[test]
    fn a_primary_key_error_loses_the_value_and_names_the_constraint_and_table() {
        let error = mapped(
            2627,
            "Violation of PRIMARY KEY constraint 'PK__house__3213E83F0A1B2C3D'. Cannot insert duplicate key in object \
             'dbo.house'. The duplicate key value is (Gryffindor).",
        );
        assert_eq!(error.kind(), DatabaseErrorKind::UniqueViolation);
        assert_eq!(error.code(), Some("2627"));
        assert_eq!(error.constraint(), Some("PK__house__3213E83F0A1B2C3D"));
        assert_eq!(error.table(), Some("house"));
        assert_eq!(
            error.message(),
            "Violation of PRIMARY KEY constraint 'PK__house__3213E83F0A1B2C3D'. Cannot insert duplicate key in object \
             'dbo.house'."
        );
        assert!(!error.to_string().contains("Gryffindor"));
    }

    #[test]
    fn a_unique_index_error_names_the_index() {
        let error = mapped(
            2601,
            "Cannot insert duplicate key row in object 'dbo.wizard' with unique index 'ux_wizard_email'. The \
             duplicate key value is (harry@hogwarts.example).",
        );
        assert_eq!(error.kind(), DatabaseErrorKind::UniqueViolation);
        assert_eq!(error.constraint(), Some("ux_wizard_email"));
        assert_eq!(error.table(), Some("wizard"));
        assert!(!error.to_string().contains("harry@"));
    }

    #[test]
    fn a_value_with_a_paren_a_dot_and_a_quote_is_cut_whole() {
        let error = mapped(
            2627,
            "Violation of UNIQUE KEY constraint 'UQ_x'. Cannot insert duplicate key in object 'dbo.t'. The duplicate \
             key value is (a). b', c).",
        );
        assert!(!error.to_string().contains("a). b"), "{error}");
        assert_eq!(error.table(), Some("t"));
    }

    #[test]
    fn a_message_in_another_language_is_withheld() {
        let error = mapped(
            2627,
            "Verletzung der PRIMARY KEY-Einschraenkung. Doppelter Schluessel (Gryffindor).",
        );
        assert_eq!(error.kind(), DatabaseErrorKind::UniqueViolation);
        assert!(!error.to_string().contains("Gryffindor"), "{error}");
        assert_eq!(error.constraint(), None);
    }

    #[test]
    fn a_not_null_error_names_the_table_without_its_database() {
        let error = mapped(
            515,
            "Cannot insert the value NULL into column 'name', table 'kiseri_test.dbo.wizard'; column does not allow \
             nulls. INSERT fails.",
        );
        assert_eq!(error.kind(), DatabaseErrorKind::NotNullViolation);
        assert_eq!(error.table(), Some("wizard"));
    }

    #[test]
    fn number_547_is_a_foreign_key_or_a_check_by_its_message() {
        let child = mapped(
            547,
            "The INSERT statement conflicted with the FOREIGN KEY constraint \"FK_wizard_house\". The conflict \
             occurred in database \"kiseri_test\", table \"dbo.house\", column 'id'.",
        );
        assert_eq!(child.kind(), DatabaseErrorKind::ForeignKeyViolation);
        assert_eq!(child.constraint(), Some("FK_wizard_house"));
        assert_eq!(child.table(), Some("house"));
        let parent = mapped(
            547,
            "The DELETE statement conflicted with the REFERENCE constraint \"FK_wizard_house\". The conflict \
             occurred in database \"kiseri_test\", table \"dbo.wizard\", column 'house_id'.",
        );
        assert_eq!(parent.kind(), DatabaseErrorKind::ForeignKeyViolation);
        let check = mapped(
            547,
            "The INSERT statement conflicted with the CHECK constraint \"CK_wand_length\". The conflict occurred in \
             database \"kiseri_test\", table \"dbo.wand\", column 'length'.",
        );
        assert_eq!(check.kind(), DatabaseErrorKind::CheckViolation);
        assert_eq!(check.constraint(), Some("CK_wand_length"));
        assert_eq!(check.table(), Some("wand"));
    }

    #[test]
    fn other_errors_keep_their_message_and_kind() {
        let error = mapped(208, "Invalid object name 'dbo.hogwarts'.");
        assert_eq!(error.kind(), DatabaseErrorKind::Other);
        assert_eq!(error.code(), Some("208"));
        assert_eq!(error.message(), "Invalid object name 'dbo.hogwarts'.");
    }
}
