//! The error type of the crate.
//!
//! Kysely throws plain `Error` strings from its parsers; kiseri's builders never fail, so each
//! input mistake is stored and returned from `compile()` as one of these variants.

use thiserror::Error;

/// An error returned by kiseri.
///
/// Since v0.1.0.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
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
