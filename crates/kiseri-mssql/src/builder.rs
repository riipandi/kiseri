//! The builder that turns a connection string and a few settings into a [`MssqlDriver`].

use std::fmt;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use kiseri::{Error, Result};
use tokio::runtime::Handle;

use crate::config;
use crate::driver::MssqlDriver;
use crate::pool::{DEFAULT_TIMEOUT, Manager, Pool};

/// Builds a [`MssqlDriver`]: the pool's size and wait. Get one from [`MssqlDriver::builder`].
///
/// Everything has a default: the pool size `deadpool` picks (two connections per logical CPU),
/// five seconds for a query to wait for a free connection, five seconds for a connection to open,
/// and a check of a connection that sat idle for 30 seconds. [`build`](Self::build) must run
/// inside a tokio runtime.
///
/// The connection string carries the rest, TLS included: `encrypt` (`true` by default) and
/// `trust_server_certificate` in a URL, `Encrypt` and `TrustServerCertificate` in an ADO string.
///
/// Since v0.7.0.
#[must_use]
pub struct MssqlDriverBuilder {
    url: String,
    max_size: Option<usize>,
    wait_timeout: Duration,
}

// Not derived: the connection string can hold a password, which the printout must not show.
impl fmt::Debug for MssqlDriverBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MssqlDriverBuilder")
            .field("max_size", &self.max_size)
            .field("wait_timeout", &self.wait_timeout)
            .finish_non_exhaustive()
    }
}

impl MssqlDriverBuilder {
    pub(crate) fn new(url: &str) -> Self {
        Self {
            url: url.to_owned(),
            max_size: None,
            wait_timeout: DEFAULT_TIMEOUT,
        }
    }

    /// The most connections the pool holds open. Zero is refused by [`build`](Self::build).
    ///
    /// Since v0.7.0.
    pub fn max_size(mut self, max_size: usize) -> Self {
        self.max_size = Some(max_size);
        self
    }

    /// The longest a query waits for a free connection when the pool is full, before it fails
    /// with [`Error::ConnectionBusy`]. A connection that is being opened is not a wait for a
    /// free one: it is bounded by its own five-second limit.
    ///
    /// A wait always has a limit: the default is 5 s, and there is no way to wait for ever, so a
    /// pool that is stuck fails its callers instead of hanging them.
    ///
    /// Since v0.7.0.
    pub fn wait_timeout(mut self, timeout: Duration) -> Self {
        self.wait_timeout = timeout;
        self
    }

    /// Builds the driver. The pool opens connections on first use, so a wrong host or password
    /// fails the first query, not this call.
    ///
    /// # Errors
    ///
    /// [`Error::Driver`] when the connection string does not parse (the message never repeats
    /// it), no tokio runtime is running, or [`max_size`](Self::max_size) is zero.
    ///
    /// Since v0.7.0.
    pub fn build(self) -> Result<MssqlDriver> {
        let target = config::parse(&self.url).map_err(|message| invalid(&message))?;
        let handle = Handle::try_current()
            .map_err(|_| invalid("no tokio runtime: build the SQL Server driver inside one, and use it there"))?;
        if self.max_size == Some(0) {
            return Err(invalid("max_size must be at least 1"));
        }
        let manager = Manager::new(target.config, target.addr, handle, self.wait_timeout);
        let mut pool = Pool::builder(manager);
        if let Some(max_size) = self.max_size {
            pool = pool.max_size(max_size);
        }
        let pool = pool.build().map_err(|error| Error::Driver(Arc::new(error)))?;
        Ok(MssqlDriver::with_pool(pool))
    }
}

fn invalid(message: &str) -> Error {
    Error::Driver(Arc::new(io::Error::new(io::ErrorKind::InvalidInput, message.to_owned())))
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "mssql://hermione:crookshanks@db.example.com/hogwarts";

    #[test]
    fn a_driver_outside_a_runtime_is_an_error_not_a_panic() {
        let error = MssqlDriver::builder(URL).build().unwrap_err();
        assert!(
            matches!(&error, Error::Driver(inner) if inner.to_string().contains("no tokio runtime")),
            "{error:?}"
        );
    }

    #[test]
    fn debug_leaves_out_the_connection_string() {
        let shown = format!("{:?}", MssqlDriver::builder(URL));
        assert!(!shown.contains("crookshanks") && !shown.contains("hermione"), "{shown}");
    }

    #[tokio::test]
    async fn a_pool_of_zero_connections_is_refused() {
        let error = MssqlDriver::builder(URL).max_size(0).build().unwrap_err();
        assert!(
            matches!(&error, Error::Driver(inner) if inner.to_string().contains("max_size")),
            "{error:?}"
        );
    }

    #[tokio::test]
    async fn a_url_that_does_not_parse_is_an_error_without_the_password() {
        let error = MssqlDriver::builder("postgres://hermione:crookshanks@db.example.com/hogwarts")
            .build()
            .unwrap_err();
        assert!(matches!(&error, Error::Driver(_)), "{error:?}");
        assert!(!error.to_string().contains("crookshanks"), "{error}");
    }

    #[tokio::test]
    async fn a_valid_url_and_an_ado_string_build_without_connecting() {
        let driver = MssqlDriver::builder(URL).max_size(2).build().unwrap();
        assert!(!format!("{driver:?}").contains("crookshanks"));
        MssqlDriver::builder("server=tcp:db.example.com,1433;user=hermione;password=crookshanks;database=hogwarts")
            .build()
            .unwrap();
    }
}
