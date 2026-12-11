//! A SQL query builder for Rust.
//!
//! Queries are built as an operation-node tree, passed through plugins, and compiled by a dialect
//! into SQL text plus bound parameters. This crate carries every dialect's compiler,
//! adapter, and introspector (SQLite, Postgres); the drivers live in their own crates:
//! `kiseri-sqlite`, `kiseri-turso`, and `kiseri-postgres`.
//!
//! The crate is at its first scaffold and exposes no API yet.
