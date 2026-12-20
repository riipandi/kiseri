//! Mirrors Kysely's `mysql-dialect.ts`, with the driver passed in.

use std::sync::Arc;

use kiseri::dialect::{Dialect, DialectAdapter};
use kiseri::driver::{CancelStrategy, Driver, NoDriver};
use kiseri::introspection::DatabaseIntrospector;
use kiseri::query_compiler::QueryCompiler;

use super::{MysqlAdapter, MysqlIntrospector, MysqlQueryCompiler};

/// The MySQL dialect.
///
/// Since v0.3.0.
#[derive(Clone)]
pub struct MysqlDialect {
    driver: Arc<dyn Driver>,
    cancel_strategy: CancelStrategy,
}

impl MysqlDialect {
    /// A dialect that runs queries on `driver`, from the driver crate (`kiseri-mysql`).
    ///
    /// Since v0.3.0.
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
    /// Since v0.3.0.
    pub fn cancel_strategy(mut self, strategy: CancelStrategy) -> Self {
        self.cancel_strategy = strategy;
        self
    }

    /// A dialect that compiles queries and has no driver: running one returns
    /// [`Error::NoDriver`](kiseri::Error::NoDriver).
    ///
    /// Since v0.3.0.
    pub fn compile_only() -> Self {
        Self::new(NoDriver)
    }
}

impl std::fmt::Debug for MysqlDialect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MysqlDialect").finish_non_exhaustive()
    }
}

impl Dialect for MysqlDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        Arc::new(MysqlQueryCompiler::default())
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(MysqlAdapter::default())
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        Arc::new(MysqlIntrospector::default())
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        Arc::clone(&self.driver)
    }

    fn default_cancel_strategy(&self) -> CancelStrategy {
        self.cancel_strategy
    }
}
