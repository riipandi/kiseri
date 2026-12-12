//! A SQL query builder for Rust.
//!
//! Queries are built as an operation-node tree, passed through plugins, and compiled by a dialect
//! into SQL text plus bound parameters. This crate carries every dialect's compiler,
//! adapter, and introspector (SQLite, Postgres); the drivers live in their own crates:
//! `kiseri-sqlite`, `kiseri-turso`, and `kiseri-postgres`.
//!
//! The crate is at an early stage: it has the query tree, values, errors, the SQLite and Postgres
//! compilers, and [`Kiseri`] with builders that only compile what they are started with.

pub mod dialect;
mod error;
mod kiseri;
pub mod operation_node;
mod parser;
pub mod query_builder;
pub mod query_compiler;
mod query_creator;
mod query_id;
mod value;

pub use error::{Error, Result};
pub use kiseri::Kiseri;
pub use operation_node::Op;
pub use query_compiler::{CompiledQuery, DefaultQueryCompiler, QueryCompiler};
pub use query_creator::QueryCreator;
pub use query_id::QueryId;
pub use value::Value;
