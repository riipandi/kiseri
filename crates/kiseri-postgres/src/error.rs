//! Postgres errors mapped onto `kiseri`'s error type.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use deadpool::managed::PoolError;
use kiseri::{DatabaseError, DatabaseErrorKind, Error};
use tokio_postgres::Error as PgError;
use tokio_postgres::error::{DbError, SqlState};

use crate::pool::ConnectError;

/// An error the Postgres server sent for a query: the SQLSTATE, the message, and the constraint
/// and table involved. [`Error::Database`] holds it, and [`DatabaseError::as_any`] downcasts to
/// this type for the rest of the server's fields.
///
/// `Display` and `Debug` print the severity, code, and message, and leave out the server's
/// `DETAIL` and `HINT`: for a unique, foreign key, or check violation the detail names the row's
/// values (`Key (email)=(hermione.granger@example.com) already exists`), and an error that is
/// logged or sent to a client must not carry them. The message can still quote a value the server
/// failed to parse (`invalid input syntax for type integer: "abc"`). [`db_error`](Self::db_error)
/// returns everything, detail included, for a caller that wants it.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct PostgresError(DbError);

impl PostgresError {
    /// The error as `tokio-postgres` reports it: severity, detail, hint, schema, column, and the
    /// other fields of the server's error response. The detail and hint can hold row values.
    ///
    /// Since v0.1.0.
    pub fn db_error(&self) -> &DbError {
        &self.0
    }
}

impl fmt::Display for PostgresError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.0.severity(), self.0.message())
    }
}

impl fmt::Debug for PostgresError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PostgresError")
            .field("severity", &self.0.severity())
            .field("code", &self.0.code().code())
            .field("message", &self.0.message())
            .field("constraint", &self.0.constraint())
            .field("table", &self.0.table())
            .finish()
    }
}

// No `source`: the `DbError` underneath prints its detail, and an error-chain printer walks sources.
impl std::error::Error for PostgresError {}

impl DatabaseError for PostgresError {
    fn message(&self) -> &str {
        self.0.message()
    }

    fn code(&self) -> Option<&str> {
        Some(self.0.code().code())
    }

    fn constraint(&self) -> Option<&str> {
        self.0.constraint()
    }

    fn table(&self) -> Option<&str> {
        self.0.table()
    }

    fn kind(&self) -> DatabaseErrorKind {
        let code = self.0.code();
        if *code == SqlState::UNIQUE_VIOLATION {
            DatabaseErrorKind::UniqueViolation
        } else if *code == SqlState::FOREIGN_KEY_VIOLATION {
            DatabaseErrorKind::ForeignKeyViolation
        } else if *code == SqlState::NOT_NULL_VIOLATION {
            DatabaseErrorKind::NotNullViolation
        } else if *code == SqlState::CHECK_VIOLATION {
            DatabaseErrorKind::CheckViolation
        } else {
            DatabaseErrorKind::Other
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A server error becomes [`Error::Database`], except a cancelled query (SQLSTATE `57014`), which is
/// [`Error::Cancelled`]; anything else (I/O, a closed connection, a value
/// that cannot be encoded) becomes [`Error::Driver`].
pub(crate) fn map_error(error: PgError) -> Error {
    match error.as_db_error() {
        Some(db) if *db.code() == SqlState::QUERY_CANCELED => Error::Cancelled,
        Some(db) => Error::Database(Arc::new(PostgresError(db.clone()))),
        None => Error::Driver(Arc::new(error)),
    }
}

/// A server error while opening a connection (a wrong password, an unknown database) keeps its
/// kind through [`map_error`]; waiting too long for a free pooled connection is
/// [`Error::ConnectionBusy`], decided where the wait is timed; everything else (an unreachable
/// host, a connect timeout, a closed pool) is [`Error::Driver`].
pub(crate) fn map_pool_error(error: PoolError<ConnectError>) -> Error {
    match error {
        PoolError::Backend(ConnectError::Postgres(error)) => map_error(error),
        other => Error::Driver(Arc::new(other)),
    }
}
