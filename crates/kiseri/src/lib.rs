//! A runtime-agnostic, database-agnostic SQL query builder for Rust.
//!
//! Queries are built as an operation-node tree, passed through plugins, and compiled by a dialect
//! into SQL text plus bound parameters. This crate carries the [`Dialect`](dialect::Dialect)
//! traits and the default compiler; each database has its own crate with its dialect and its
//! driver: `kiseri-sqlite`, `kiseri-postgres`, and later `kiseri-turso`.
//!
//! The crate is at an early stage: it has the query tree, values, errors, the default
//! compiler, [`Kiseri`] with select, insert, update, and delete builders that compile what they
//! build, the [`schema`] builders (`create table`, `alter table`, `drop table`, `create index`,
//! `drop index`), the [`migration`] module (SQL and Rust migrations, run by a [`Migrator`] with
//! batches, checksums, and a lock), and the [`driver`] contracts and the execute methods that run a query on a driver
//! (`kiseri-sqlite` and `kiseri-postgres` provide them). Queries run one by one, in a
//! [`transaction`](Kiseri::transaction), or on a pinned [`connection`](Kiseri::connection), and
//! `stream` yields rows one at a time. A dropped query future or stream is cancelled on the
//! database as its [`CancelStrategy`] says.
//!
//! # Features
//!
//! None is on by default. `json` adds `Value::Json` (`serde_json`), `uuid` adds `Value::Uuid`
//! (`uuid`), and `jiff` adds `Value::Date`, `Value::Time`, `Value::DateTime`, and
//! `Value::Timestamp` (`jiff`). `macros` re-exports `#[derive(FromRow)]`, `#[derive(Table)]` (as `kiseri::table::Table`), `migrations!`, and `seeds!` from `kiseri-macros`; the
//! derive's `#[kiseri(json)]` field attribute also needs `json`, and the field's type implements
//! `serde::Deserialize`. `tracing` emits one `tracing` event per executed query, on the
//! `kiseri::query` target: `DEBUG` when it succeeds and `ERROR` when it fails, with the SQL, the
//! duration, the rows, the query id, and the outcome. Bound parameters are added only after
//! `Kiseri::log_parameters(true)`.

// docs.rs builds with `--cfg docsrs` on nightly, which labels each item with the feature it needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod dialect;
pub mod driver;
mod error;
mod executor;
pub mod expression;
pub mod introspection;
mod kiseri;
pub mod migration;
pub mod operation_node;
mod parser;
pub mod plugin;
pub mod query_builder;
pub mod query_compiler;
mod query_creator;
mod query_id;
#[cfg(feature = "tracing")]
mod query_log;
mod raw_builder;
mod row;
pub mod schema;
pub mod table;
mod transaction;
mod value;

pub use driver::{AccessMode, CancelStrategy, IsolationLevel};
pub use error::{DatabaseError, DatabaseErrorKind, Error, Result};
pub use expression::{AliasedExpression, Expression, ExpressionBuilder};
pub use kiseri::Kiseri;
#[cfg(feature = "macros")]
pub use kiseri_macros::{FromRow, migrations, seeds};
pub use migration::Migrator;
pub use operation_node::{ExplainFormat, Op};
pub use parser::data_type_parser::IntoDataType;
pub use parser::insert_values_parser::{IntoRow, IntoRows};
pub use parser::order_by_parser::{IntoOrderBy, OrderByDirection};
pub use parser::reference_parser::{IntoArguments, IntoNames, IntoReference};
pub use parser::set_operation_parser::IntoSetOperands;
pub use parser::table_parser::{IntoTable, IntoWriteTable, IntoWriteTables};
pub use parser::update_set_parser::IntoAssignments;
pub use parser::value_parser::IntoOperand;
pub use query_builder::JsonOp;
pub use query_compiler::{Clause, CompiledQuery, DefaultQueryCompiler, QueryCompiler};
pub use query_creator::QueryCreator;
pub use query_id::QueryId;
pub use raw_builder::sql;
pub use row::{FromRow, FromValue, Row, RowIndex};
pub use transaction::{
    Connection, ControlledTransaction, ControlledTransactionBuilder, Transaction, TransactionBuilder,
};
pub use value::Value;

/// Support for code that `#[derive(FromRow)]` generates; not part of the API.
#[doc(hidden)]
pub mod __private {
    #[cfg(feature = "json")]
    pub use serde_json;
}

/// Doc tests of `migrations!` over the folders in `tests/fixtures`: one that compiles, and the
/// four mistakes the macro reports at compile time.
#[cfg(all(doctest, feature = "macros"))]
mod migrations_doctests {
    /// ```
    /// let migrations = kiseri::migrations!("tests/fixtures/migrations_ok");
    /// assert_eq!(migrations[0].name(), "00000001_create_wizard");
    /// assert!(migrations[0].has_down());
    /// ```
    ///
    /// A file name that is not `<version>_<name>`:
    ///
    /// ```compile_fail
    /// let _ = kiseri::migrations!("tests/fixtures/migrations_bad_name");
    /// ```
    ///
    /// Two files with one version:
    ///
    /// ```compile_fail
    /// let _ = kiseri::migrations!("tests/fixtures/migrations_duplicate");
    /// ```
    ///
    /// A Rust file without `up`:
    ///
    /// ```compile_fail
    /// let _ = kiseri::migrations!("tests/fixtures/migrations_no_up");
    /// ```
    ///
    /// A sequence number and a timestamp in one folder:
    ///
    /// ```compile_fail
    /// let _ = kiseri::migrations!("tests/fixtures/migrations_mixed");
    /// ```
    ///
    /// A folder that leaves the crate:
    ///
    /// ```compile_fail
    /// let _ = kiseri::migrations!("../outside");
    /// ```
    fn fixtures() {}
}

/// Doc tests of `seeds!` over the folders in `tests/fixtures`: one that compiles, and three mistakes
/// the macro reports at compile time.
#[cfg(all(doctest, feature = "macros"))]
mod seeds_doctests {
    /// ```
    /// let seeds = kiseri::seeds!("tests/fixtures/seeds_ok");
    /// assert_eq!(seeds[0].name(), "a_houses");
    /// assert_eq!(seeds[1].file(), "b_wizards.rs");
    /// ```
    ///
    /// A Rust file without `seed`:
    ///
    /// ```compile_fail
    /// let _ = kiseri::seeds!("tests/fixtures/seeds_no_seed");
    /// ```
    ///
    /// A `.sql` and an `.rs` file of one name:
    ///
    /// ```compile_fail
    /// let _ = kiseri::seeds!("tests/fixtures/seeds_duplicate");
    /// ```
    ///
    /// A folder that does not exist:
    ///
    /// ```compile_fail
    /// let _ = kiseri::seeds!("tests/fixtures/seeds_missing");
    /// ```
    fn fixtures() {}
}
