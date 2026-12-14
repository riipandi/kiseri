//! The driver of a compile-only dialect: it has no database, so acquiring a connection fails.
//! Kysely's `DummyDriver` returns empty results instead; a query that silently returns nothing
//! hides a missing driver.

use super::{BoxFuture, DatabaseConnection, Driver};
use crate::{Error, Result};

/// A driver with no database: acquiring a connection returns [`Error::NoDriver`]. A dialect's
/// `compile_only()` is built on it.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoDriver;

impl Driver for NoDriver {
    fn acquire_connection(&self) -> BoxFuture<'_, Result<Box<dyn DatabaseConnection>>> {
        Box::pin(async { Err(Error::NoDriver) })
    }

    fn release_connection(&self, _connection: Box<dyn DatabaseConnection>) -> BoxFuture<'_, Result<()>> {
        Box::pin(async { Ok(()) })
    }
}
