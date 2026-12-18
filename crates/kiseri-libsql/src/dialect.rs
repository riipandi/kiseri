//! The libSQL dialect: SQLite's compiler and introspector, and an adapter of its own.

use std::sync::Arc;

use kiseri::dialect::{Dialect, DialectAdapter};
use kiseri::driver::{CancelStrategy, Driver, NoDriver};
use kiseri::introspection::DatabaseIntrospector;
use kiseri::query_compiler::QueryCompiler;
use kiseri_sqlite::{SqliteIntrospector, SqliteQueryCompiler};

/// The adapter of a remote libSQL database. It supports `returning` and transactional DDL as SQLite
/// does.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LibsqlAdapter;

impl DialectAdapter for LibsqlAdapter {
    fn supports_returning(&self) -> bool {
        true
    }

    fn supports_transactional_ddl(&self) -> bool {
        true
    }
}

/// The dialect that runs Kiseri queries on a remote libSQL database: the SQLite compiler and
/// introspector (from `kiseri-sqlite`, without its driver), an adapter of its own, and the driver it
/// is given.
///
/// ```no_run
/// use kiseri::Kiseri;
/// use kiseri_libsql::{LibsqlDialect, LibsqlDriver};
///
/// # async fn run() -> kiseri::Result<()> {
/// let driver = LibsqlDriver::connect("http://127.0.0.1:8080", "").await?;
/// let db = Kiseri::new(LibsqlDialect::new(driver));
/// let wizards = db.select_from("wizard").select_all().execute().await?;
/// # Ok(())
/// # }
/// ```
///
/// Since v0.2.0.
#[derive(Clone)]
pub struct LibsqlDialect {
    driver: Arc<dyn Driver>,
    cancel_strategy: CancelStrategy,
}

impl LibsqlDialect {
    /// A dialect that runs queries through `driver`.
    ///
    /// Since v0.2.0.
    pub fn new(driver: impl Driver + 'static) -> Self {
        Self {
            driver: Arc::new(driver),
            cancel_strategy: CancelStrategy::default(),
        }
    }

    /// Sets the cancel strategy for a query whose future is dropped. A libSQL connection has no way
    /// to leave a statement running, so every strategy discards the connection.
    ///
    /// Since v0.2.0.
    pub fn cancel_strategy(mut self, strategy: CancelStrategy) -> Self {
        self.cancel_strategy = strategy;
        self
    }

    /// A dialect with no driver: it compiles queries but cannot run them.
    ///
    /// Since v0.2.0.
    pub fn compile_only() -> Self {
        Self::new(NoDriver)
    }
}

impl std::fmt::Debug for LibsqlDialect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibsqlDialect").finish_non_exhaustive()
    }
}

impl Dialect for LibsqlDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        Arc::new(SqliteQueryCompiler)
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(LibsqlAdapter)
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        Arc::new(SqliteIntrospector)
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        Arc::clone(&self.driver)
    }

    fn default_cancel_strategy(&self) -> CancelStrategy {
        self.cancel_strategy
    }
}
