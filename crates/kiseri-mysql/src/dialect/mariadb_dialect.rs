//! The MariaDB dialect: MySQL's compiler core, adapter, and introspector with MariaDB's flavor.

use std::sync::Arc;

use kiseri::dialect::{Dialect, DialectAdapter};
use kiseri::driver::{CancelStrategy, Driver, NoDriver};
use kiseri::introspection::DatabaseIntrospector;
use kiseri::query_compiler::QueryCompiler;

use super::{Flavor, parts::Parts};

/// The MariaDB dialect.
///
/// It compiles what MySQL does, with MariaDB's differences. `returning` is allowed on an insert and
/// a delete and refused on an update at compile time (MariaDB 11.4 rejects it there). `create index
/// if not exists` and `drop index if exists` are allowed. A lateral join and a JSON path (`->` and
/// `->>`) are refused, because MariaDB runs neither. The introspector reads MariaDB's catalog,
/// which names its columns in lower case and reports a missing default as the text `NULL`, and a
/// failed check constraint is error 4025.
///
/// Pass a [`MysqlDriver`](crate::MysqlDriver) built for a MariaDB server. With the `driver`
/// feature, [`connect`](crate::connect) reads the server's flavor and returns the matching dialect.
/// A dialect that does not match the server it reaches still runs, and the driver logs a
/// `tracing` warning once: the pick wins.
///
/// Since v0.4.0.
#[derive(Clone)]
pub struct MariadbDialect {
    parts: Parts,
}

impl MariadbDialect {
    /// A dialect that runs queries on `driver`, from the driver crate (`kiseri-mysql`).
    ///
    /// Since v0.4.0.
    pub fn new(driver: impl Driver + 'static) -> Self {
        Self {
            parts: Parts::new(driver, Flavor::Mariadb),
        }
    }

    /// Sets what happens to a query whose future or stream is dropped before it finishes. The
    /// default is [`CancelStrategy::CancelQuery`]; a builder's `cancel_strategy` overrides it for
    /// one query.
    ///
    /// Since v0.4.0.
    pub fn cancel_strategy(mut self, strategy: CancelStrategy) -> Self {
        self.parts = self.parts.cancel_strategy(strategy);
        self
    }

    /// A dialect that compiles queries and has no driver: running one returns
    /// [`Error::NoDriver`](kiseri::Error::NoDriver).
    ///
    /// Since v0.4.0.
    pub fn compile_only() -> Self {
        Self::new(NoDriver)
    }
}

impl std::fmt::Debug for MariadbDialect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MariadbDialect").finish_non_exhaustive()
    }
}

impl Dialect for MariadbDialect {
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
