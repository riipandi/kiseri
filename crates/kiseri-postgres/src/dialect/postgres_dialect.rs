//! Mirrors Kysely's `dialect/postgres/postgres-dialect.ts`, with the driver passed in.

use std::sync::Arc;

use kiseri::dialect::{Dialect, DialectAdapter};
use kiseri::driver::{CancelStrategy, Driver, NoDriver};
use kiseri::introspection::DatabaseIntrospector;
use kiseri::query_compiler::QueryCompiler;

use super::{PostgresAdapter, PostgresIntrospector, PostgresQueryCompiler};

/// The Postgres dialect.
///
/// Since v0.1.0.
#[derive(Clone)]
pub struct PostgresDialect {
    driver: Arc<dyn Driver>,
    cancel_strategy: CancelStrategy,
}

impl PostgresDialect {
    /// A dialect that runs queries on `driver`, from the driver crate (`kiseri-postgres`).
    ///
    /// Since v0.1.0.
    pub fn new(driver: impl Driver + 'static) -> Self {
        Self {
            driver: Arc::new(driver),
            cancel_strategy: CancelStrategy::default(),
        }
    }

    /// Sets what happens to a query whose future or stream is dropped before it finishes. The
    /// default is [`CancelStrategy::CancelQuery`]; a builder's `cancel_strategy` overrides it for
    /// one query.
    ///
    /// Since v0.1.0.
    pub fn cancel_strategy(mut self, strategy: CancelStrategy) -> Self {
        self.cancel_strategy = strategy;
        self
    }

    /// A dialect that compiles queries and has no driver: running one returns
    /// [`Error::NoDriver`](kiseri::Error::NoDriver).
    ///
    /// Since v0.1.0.
    pub fn compile_only() -> Self {
        Self::new(NoDriver)
    }
}

impl std::fmt::Debug for PostgresDialect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PostgresDialect").finish_non_exhaustive()
    }
}

impl Dialect for PostgresDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        Arc::new(PostgresQueryCompiler)
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(PostgresAdapter)
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        Arc::new(PostgresIntrospector)
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        Arc::clone(&self.driver)
    }

    fn default_cancel_strategy(&self) -> CancelStrategy {
        self.cancel_strategy
    }
}
