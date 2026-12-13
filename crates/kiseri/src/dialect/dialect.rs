//! Mirrors Kysely's `dialect/dialect.ts`.

use std::sync::Arc;

use super::DialectAdapter;
use crate::driver::{CancelStrategy, Driver};
use crate::introspection::DatabaseIntrospector;
use crate::query_compiler::QueryCompiler;

/// A database flavor: the compiler that writes its SQL and the adapter that states what it
/// supports (Kysely's `Dialect`).
///
/// The trait is object-safe, so a program can pick a dialect at run time and hold a
/// `Box<dyn Dialect>`. A dialect with a driver runs queries; one made with `compile_only()` has a
/// driver that fails every query with [`Error::NoDriver`](crate::Error::NoDriver).
///
/// Since v0.1.0.
pub trait Dialect: Send + Sync {
    /// Creates the compiler every query of one [`Kiseri`](crate::Kiseri) instance shares.
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler>;

    /// Creates the adapter every query of one [`Kiseri`](crate::Kiseri) instance shares.
    fn create_adapter(&self) -> Arc<dyn DialectAdapter>;

    /// Creates the introspector that reads the database's tables and columns.
    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector>;

    /// Creates the driver every query of one [`Kiseri`](crate::Kiseri) instance shares.
    fn create_driver(&self) -> Arc<dyn Driver>;

    /// What happens to a query whose future or stream is dropped before it finishes, unless the
    /// builder says otherwise. The default is [`CancelStrategy::CancelQuery`].
    fn default_cancel_strategy(&self) -> CancelStrategy {
        CancelStrategy::default()
    }
}
