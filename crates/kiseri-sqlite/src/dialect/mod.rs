//! The SQLite dialect: its query compiler, adapter, introspector, and the [`SqliteDialect`] that
//! ties them to a driver. The Turso and libSQL crates use the same compiler.
//!
//! Since v0.1.0.

mod sqlite_adapter;
mod sqlite_dialect;
mod sqlite_introspector;
mod sqlite_query_compiler;

pub use sqlite_adapter::SqliteAdapter;
pub use sqlite_dialect::SqliteDialect;
pub use sqlite_introspector::SqliteIntrospector;
pub use sqlite_query_compiler::SqliteQueryCompiler;
