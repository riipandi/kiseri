//! Mirrors Kysely's `mysql-dialect.ts`, with the driver passed in.

use std::sync::Arc;

use kiseri::dialect::{Dialect, DialectAdapter};
use kiseri::driver::{CancelStrategy, Driver, NoDriver};
use kiseri::introspection::DatabaseIntrospector;
use kiseri::query_compiler::QueryCompiler;

use super::{Flavor, parts::Parts};

/// The MySQL dialect.
///
/// For a MariaDB server use [`MariadbDialect`](crate::MariadbDialect), which allows `returning` on
/// an insert and a delete and refuses what MariaDB does not run. With the `driver` feature,
/// [`connect`](crate::connect) reads the server's flavor and returns the matching dialect.
///
/// Since v0.3.0.
#[derive(Clone)]
pub struct MysqlDialect {
    parts: Parts,
}

impl MysqlDialect {
    /// A dialect that runs queries on `driver`, from the driver crate (`kiseri-mysql`).
    ///
    /// Since v0.3.0.
    pub fn new(driver: impl Driver + 'static) -> Self {
        Self {
            parts: Parts::new(driver, Flavor::Mysql),
        }
    }

    /// Sets what happens to a query whose future or stream is dropped before it finishes. The
    /// default is [`CancelStrategy::CancelQuery`]; a builder's `cancel_strategy` overrides it for
    /// one query.
    ///
    /// Since v0.3.0.
    pub fn cancel_strategy(mut self, strategy: CancelStrategy) -> Self {
        self.parts = self.parts.cancel_strategy(strategy);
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
        self.parts.compiler()
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        self.parts.adapter()
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        self.parts.introspector()
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        self.parts.driver()
    }

    fn default_cancel_strategy(&self) -> CancelStrategy {
        self.parts.default_cancel_strategy()
    }
}
