//! Mirrors Kysely's `dialect/sqlite/sqlite-dialect.ts`, without the driver.

use std::sync::Arc;

use super::{SqliteAdapter, SqliteQueryCompiler};
use crate::dialect::{Dialect, DialectAdapter};
use crate::query_compiler::QueryCompiler;

/// The SQLite dialect.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug)]
pub struct SqliteDialect(());

impl SqliteDialect {
    /// A dialect that compiles queries and has no driver, so nothing can run them.
    ///
    /// Since v0.1.0.
    pub fn compile_only() -> Self {
        Self(())
    }
}

impl Dialect for SqliteDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        Arc::new(SqliteQueryCompiler)
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(SqliteAdapter)
    }
}
