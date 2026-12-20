//! The dialect [`connect`](crate::connect) returns: MySQL's or MariaDB's, whichever the server is.

use std::sync::Arc;

use kiseri::dialect::{Dialect, DialectAdapter};
use kiseri::driver::{CancelStrategy, Driver};
use kiseri::introspection::DatabaseIntrospector;
use kiseri::query_compiler::QueryCompiler;

use super::{MariadbDialect, MysqlDialect};

/// Either dialect of the crate, for code that learns the server's flavor at run time.
/// [`connect`](crate::connect) returns it; match on it to see which one the server turned out to be.
///
/// Since v0.4.0.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum AnyMysqlDialect {
    /// The server is MySQL.
    Mysql(MysqlDialect),
    /// The server is MariaDB.
    Mariadb(MariadbDialect),
}

impl AnyMysqlDialect {
    /// Sets what happens to a query whose future or stream is dropped before it finishes, as
    /// [`MysqlDialect::cancel_strategy`] does.
    ///
    /// Since v0.4.0.
    pub fn cancel_strategy(self, strategy: CancelStrategy) -> Self {
        match self {
            Self::Mysql(dialect) => Self::Mysql(dialect.cancel_strategy(strategy)),
            Self::Mariadb(dialect) => Self::Mariadb(dialect.cancel_strategy(strategy)),
        }
    }

    fn inner(&self) -> &dyn Dialect {
        match self {
            Self::Mysql(dialect) => dialect,
            Self::Mariadb(dialect) => dialect,
        }
    }
}

impl Dialect for AnyMysqlDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        self.inner().create_query_compiler()
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        self.inner().create_adapter()
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        self.inner().create_introspector()
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        self.inner().create_driver()
    }

    fn default_cancel_strategy(&self) -> CancelStrategy {
        self.inner().default_cancel_strategy()
    }
}
