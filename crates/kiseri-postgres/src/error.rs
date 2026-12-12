//! Postgres errors mapped onto `kiseri`'s error type.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use deadpool_postgres::tokio_postgres::Error as PgError;
use deadpool_postgres::tokio_postgres::error::{DbError, SqlState};
use deadpool_postgres::{PoolError, TimeoutType};
use kiseri::{DatabaseError, DatabaseErrorKind, Error};

/// An error the Postgres server sent for a query: the SQLSTATE, the message, and the constraint
/// and table involved. [`Error::Database`] holds it, and [`DatabaseError::as_any`] downcasts to
/// this type for the rest of the server's fields.
///
/// Since v0.1.0.
#[derive(Clone, Debug)]
pub struct PostgresError(DbError);

impl PostgresError {
    /// The error as `tokio-postgres` reports it: severity, detail, hint, schema, column, and the
    /// other fields of the server's error response.
    ///
    /// Since v0.1.0.
    pub fn db_error(&self) -> &DbError {
        &self.0
    }
}

impl fmt::Display for PostgresError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl std::error::Error for PostgresError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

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

/// Waiting too long for a free pooled connection is [`Error::ConnectionBusy`]; a timeout while
/// opening or recycling one, and every other pool failure, is [`Error::Driver`].
pub(crate) fn map_pool_error(error: PoolError) -> Error {
    match error {
        PoolError::Timeout(TimeoutType::Wait) => Error::ConnectionBusy,
        PoolError::Backend(error) => map_error(error),
        other => Error::Driver(Arc::new(other)),
    }
}
