//! Mirrors Kysely's `dialect/postgres/postgres-dialect.ts`, without the driver.

use std::sync::Arc;

use super::{PostgresAdapter, PostgresQueryCompiler};
use crate::dialect::{Dialect, DialectAdapter};
use crate::query_compiler::QueryCompiler;

/// The Postgres dialect.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug)]
pub struct PostgresDialect(());

impl PostgresDialect {
    /// A dialect that compiles queries and has no driver, so nothing can run them.
    ///
    /// Since v0.1.0.
    pub fn compile_only() -> Self {
        Self(())
    }
}

impl Dialect for PostgresDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        Arc::new(PostgresQueryCompiler)
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(PostgresAdapter)
    }
}
