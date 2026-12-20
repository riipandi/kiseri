//! What `MysqlDialect` and `MariadbDialect` share: a driver, a cancel strategy, and a flavor that
//! decides which compiler, adapter, and introspector they build.

use std::sync::Arc;

use kiseri::dialect::DialectAdapter;
use kiseri::driver::{CancelStrategy, Driver};
use kiseri::introspection::DatabaseIntrospector;
use kiseri::query_compiler::QueryCompiler;

use super::{Flavor, MysqlAdapter, MysqlIntrospector, MysqlQueryCompiler};

#[derive(Clone)]
pub(crate) struct Parts {
    driver: Arc<dyn Driver>,
    cancel_strategy: CancelStrategy,
    flavor: Flavor,
}

impl Parts {
    pub(crate) fn new(driver: impl Driver + 'static, flavor: Flavor) -> Self {
        // A `MysqlDriver` learns which flavor was picked and logs a warning when the server it
        // reaches is the other one; the pick itself is never changed.
        #[cfg(feature = "driver")]
        if let Some(mysql) = (&driver as &dyn std::any::Any).downcast_ref::<crate::MysqlDriver>() {
            mysql.expect_flavor(flavor);
        }
        Self {
            driver: Arc::new(driver),
            cancel_strategy: CancelStrategy::default(),
            flavor,
        }
    }

    pub(crate) fn cancel_strategy(mut self, strategy: CancelStrategy) -> Self {
        self.cancel_strategy = strategy;
        self
    }

    pub(crate) fn default_cancel_strategy(&self) -> CancelStrategy {
        self.cancel_strategy
    }

    pub(crate) fn compiler(&self) -> Arc<dyn QueryCompiler> {
        Arc::new(MysqlQueryCompiler::for_flavor(self.flavor))
    }

    pub(crate) fn adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(MysqlAdapter::for_flavor(self.flavor))
    }

    pub(crate) fn introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        Arc::new(MysqlIntrospector::for_flavor(self.flavor))
    }

    pub(crate) fn driver(&self) -> Arc<dyn Driver> {
        Arc::clone(&self.driver)
    }
}
