//! The error type of the crate.
//!
//! Kysely throws plain `Error` strings from its parsers; Kiseri's builders never fail, so each
//! input mistake is stored and returned from `compile()` as one of these variants. Running a
//! query adds the variants a driver, the executor, and row decoding return.

use std::any::Any;
use std::sync::Arc;

use thiserror::Error;

/// An error returned by Kiseri.
///
/// It is `Clone` so a builder can return its stored input error from each `compile()`; the
/// variants that wrap another error hold it in an `Arc`. It is not `PartialEq` (a driver error has
/// no equality): match on a variant instead.
///
/// Since v0.1.0.
#[derive(Clone, Debug, Error)]
#[non_exhaustive]
pub enum Error {
    /// A comparison used an operator outside the known list.
    #[error("invalid operator `{operator}`")]
    InvalidOperator {
        /// The operator as the caller wrote it.
        operator: String,
    },
    /// A table or column reference could not be parsed.
    #[error("invalid reference `{reference}`")]
    InvalidReference {
        /// The reference as the caller wrote it.
        reference: String,
    },
    /// An `as` alias could not be parsed.
    #[error("invalid alias `{alias}`")]
    InvalidAlias {
        /// The aliased expression as the caller wrote it.
        alias: String,
    },
    /// An order-by direction is neither `asc` nor `desc`.
    #[error("invalid order direction `{direction}`")]
    InvalidOrderDirection {
        /// The direction as the caller wrote it.
        direction: String,
    },
    /// A `select` query selects nothing.
    #[error("select from `{table}` has no selection")]
    EmptySelection {
        /// The table selected from; empty when the query has none.
        table: String,
    },
    /// An `insert` query has neither rows nor `default values`.
    #[error("insert into `{table}` has no values")]
    EmptyInsert {
        /// The table inserted into.
        table: String,
    },
    /// An `update` query assigns no column.
    #[error("update of `{table}` has no `set`")]
    EmptyUpdate {
        /// The table updated.
        table: String,
    },
    /// An immediate value cannot be written into SQL text: bytes, a float that is not finite, or
    /// text given to a literal helper, which takes numbers, booleans, and `null` only.
    #[error("cannot write `{value}` into SQL text")]
    InvalidImmediateValue {
        /// The value, as `Debug` prints it.
        value: String,
    },
    /// A column data type is not one of the listed types. Any other type goes through an
    /// [`Expression`](crate::Expression), as in `sql::raw("int4range")`.
    #[error("invalid data type `{data_type}`")]
    InvalidDataType {
        /// The data type as the caller wrote it.
        data_type: String,
    },
    /// A column definition asks for something its other parts cannot give: `on_delete` or
    /// `on_update` without `references`, or `stored` without a generating expression.
    #[error("invalid column definition: {message}")]
    InvalidColumnDefinition {
        /// What is wrong.
        message: String,
    },
    /// A join is incomplete: a join callback that adds no condition, a join in an `update` with no
    /// `from`, or a join in a `delete` with no `using`.
    #[error("invalid join: {message}")]
    InvalidJoin {
        /// What is wrong.
        message: String,
    },
    /// A function name is not `name` or `schema.name` made of letters, digits, and underscores. A
    /// function name is written into the SQL as it is, so anything else is refused.
    #[error("invalid function name `{name}`")]
    InvalidFunctionName {
        /// The name as given.
        name: String,
    },
    /// A JSON path `ArrayLocation` is not an integer or `#-` plus digits. The builder writes that
    /// form; any other text is refused so a hand-built node cannot change the path.
    ///
    /// Since v0.10.0.
    #[error("invalid JSON array location `{value}`")]
    InvalidJsonArrayLocation {
        /// The location as the node held it.
        value: String,
    },
    /// A `case` expression is incomplete: it has no `when`, or a `when` has no `then`.
    #[error("invalid case: {message}")]
    InvalidCase {
        /// What is wrong.
        message: String,
    },
    /// An `on conflict` clause is incomplete or ambiguous: it has no action, both actions, an
    /// update with no assignment, or more than one kind of target.
    #[error("invalid on conflict: {message}")]
    InvalidOnConflict {
        /// What is wrong.
        message: String,
    },
    /// A `merge` query is incomplete: it has no `when`, or a `when` sets or inserts nothing.
    #[error("invalid merge: {message}")]
    InvalidMerge {
        /// What is wrong.
        message: String,
    },
    /// The dialect's database cannot run a clause the query uses, such as a lateral join on SQLite.
    #[error("{dialect} cannot run {clause}")]
    UnsupportedClause {
        /// The clause, as [`Clause`](crate::query_compiler::Clause) names it.
        clause: &'static str,
        /// The database, as its dialect names it.
        dialect: &'static str,
    },
    /// A migration could not be read or validated, or failed to run.
    #[error("migration error: {0}")]
    Migration(#[source] Arc<crate::migration::MigrationError>),
    /// The database rejected a query: a constraint failed, the SQL was invalid, and so on.
    #[error("database error: {0}")]
    Database(#[source] Arc<dyn DatabaseError>),
    /// A query that must return a row returned none (`execute_take_first_or_throw`).
    #[error("the query returned no row")]
    NoResult,
    /// The dialect has no driver, as with `compile_only()`, so the query cannot run.
    #[error("the dialect has no driver; it can compile queries but not run them")]
    NoDriver,
    /// The driver's single connection (or its pool) stayed busy past the driver's timeout. A
    /// query that uses the outer `Kiseri` inside a SQLite transaction gets this instead of
    /// waiting forever.
    #[error("the connection is busy")]
    ConnectionBusy,
    /// The transaction was rolled back, or the database ended it after an earlier error, so it
    /// accepts no more queries. `commit` returns it when the database rolled back instead of
    /// committing.
    #[error("the transaction was aborted")]
    TransactionAborted,
    /// The transaction was already committed.
    #[error("the transaction is already committed")]
    TransactionCommitted,
    /// The database cancelled the query before it finished, whether this client asked (a dropped
    /// future that cancels in flight) or another session did (`pg_cancel_backend`).
    #[error("the query was cancelled")]
    Cancelled,
    /// A row has no column with this name or index.
    #[error("no column `{column}` in the row")]
    ColumnNotFound {
        /// The name or index the caller asked for.
        column: String,
    },
    /// A column value cannot be converted to the requested Rust type.
    #[error("cannot decode column `{column}`: {message}")]
    Decode {
        /// The column whose value failed to decode.
        column: String,
        /// Why: the value found and the type expected.
        message: String,
    },
    /// A driver failure that is not the database rejecting a query: I/O, a pool, a closed
    /// connection.
    #[error("driver error: {0}")]
    Driver(#[source] Arc<dyn std::error::Error + Send + Sync>),
}

/// The part of an [`Error::Database`] that is the same for every database: a message, a code,
/// the constraint and table involved, and a [`kind`](Self::kind) to match on.
///
/// A driver implements it for its database error; `as_any` lets a caller downcast to the driver's
/// own type for anything more.
///
/// Since v0.1.0.
pub trait DatabaseError: std::error::Error + Send + Sync + 'static {
    /// The message the database gave.
    fn message(&self) -> &str;

    /// The code the database gave: a SQLSTATE on Postgres, the extended result code on SQLite.
    fn code(&self) -> Option<&str> {
        None
    }

    /// The name of the constraint that failed, when the database reports it.
    fn constraint(&self) -> Option<&str> {
        None
    }

    /// The table the error concerns, when the database reports it.
    fn table(&self) -> Option<&str> {
        None
    }

    /// The category of the failure.
    fn kind(&self) -> DatabaseErrorKind {
        DatabaseErrorKind::Other
    }

    /// The error as `Any`, to downcast to the driver's own error type.
    fn as_any(&self) -> &dyn Any;
}

/// The category of a [`DatabaseError`].
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DatabaseErrorKind {
    /// A unique or primary key constraint failed.
    UniqueViolation,
    /// A foreign key constraint failed.
    ForeignKeyViolation,
    /// A `not null` constraint failed.
    NotNullViolation,
    /// A `check` constraint failed.
    CheckViolation,
    /// Any other failure.
    Other,
}

impl From<crate::migration::MigrationError> for Error {
    fn from(error: crate::migration::MigrationError) -> Self {
        Self::Migration(Arc::new(error))
    }
}

/// Lets a builder take an [`Op`](crate::Op) and a string through one `TryInto<Op>` bound.
impl From<std::convert::Infallible> for Error {
    fn from(never: std::convert::Infallible) -> Self {
        match never {}
    }
}

/// A `Result` whose error is [`enum@Error`].
///
/// Since v0.1.0.
pub type Result<T> = std::result::Result<T, Error>;
