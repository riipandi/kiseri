//! The builder that turns a connection string and a few settings into a [`MysqlDriver`].

use std::fmt;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use kiseri::{Error, Result};
use tokio::runtime::Handle;

use crate::driver::MysqlDriver;
use crate::error::map_error;
use crate::pool::{DEFAULT_STATEMENT_CACHE_SIZE, DEFAULT_TIMEOUT, Manager, Pool, options};

/// Builds a [`MysqlDriver`]: the pool's size and wait, and the statement cache. Get one from
/// [`MysqlDriver::builder`].
///
/// Everything has a default: the pool size `deadpool` picks (two connections per logical CPU), five
/// seconds for a query to wait for a free connection, five seconds for a connection to open, a
/// cache of 100 prepared statements per connection, and a check of a connection that sat idle for
/// 30 seconds. [`build`](Self::build) must run inside a tokio runtime.
///
/// Since v0.3.0.
#[must_use]
pub struct MysqlDriverBuilder {
    url: String,
    max_size: Option<usize>,
    wait_timeout: Duration,
    statement_cache_size: usize,
    root_certificates: Vec<Vec<u8>>,
}

// Not derived: the connection string can hold a password, which the printout must not show.
impl fmt::Debug for MysqlDriverBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MysqlDriverBuilder")
            .field("max_size", &self.max_size)
            .field("wait_timeout", &self.wait_timeout)
            .field("statement_cache_size", &self.statement_cache_size)
            .field("root_certificates", &self.root_certificates.len())
            .finish_non_exhaustive()
    }
}

impl MysqlDriverBuilder {
    pub(crate) fn new(url: &str) -> Self {
        Self {
            url: url.to_owned(),
            max_size: None,
            wait_timeout: DEFAULT_TIMEOUT,
            statement_cache_size: DEFAULT_STATEMENT_CACHE_SIZE,
            root_certificates: Vec::new(),
        }
    }

    /// The most connections the pool holds open. Zero is refused by [`build`](Self::build).
    ///
    /// Since v0.3.0.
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
    /// Since v0.3.0.
    pub fn wait_timeout(mut self, timeout: Duration) -> Self {
        self.wait_timeout = timeout;
        self
    }

    /// How many prepared statements each connection keeps, by SQL text. A statement that runs
    /// again skips the prepare round trip; when the cache is full, the least recently used
    /// statement is closed on the server. The default is 100. `0` turns the cache off, so every
    /// run prepares its statement first and closes it after.
    ///
    /// Since v0.3.0.
    pub fn statement_cache_size(mut self, size: usize) -> Self {
        self.statement_cache_size = size;
        self
    }

    /// Adds the certificates in `pem` (PEM text, one or more) to the roots that check the server's
    /// certificate, next to the built-in ones: how a server whose certificate a private authority
    /// signed is trusted. Call it again to add more files.
    ///
    /// The URL must ask for TLS (`require_ssl=true`) and the crate's `tls` feature must be on, or
    /// [`build`](Self::build) fails. The host name is still checked against the certificate: the
    /// `verify_identity=false` URL parameter does not turn that off: `mysql_async` 0.37.1 misses
    /// the name error `rustls` 0.23 returns.
    ///
    /// Since v0.5.0.
    pub fn root_certificate(mut self, pem: impl Into<Vec<u8>>) -> Self {
        self.root_certificates.push(pem.into());
        self
    }

    /// Builds the driver. The pool opens connections on first use, so a wrong host or password
    /// fails the first query, not this call.
    ///
    /// # Errors
    ///
    /// [`Error::Driver`] when the connection string does not parse, no tokio runtime is running,
    /// [`max_size`](Self::max_size) is zero, or a [`root_certificate`](Self::root_certificate) is
    /// set and the URL does not ask for TLS.
    ///
    /// Since v0.3.0.
    pub fn build(self) -> Result<MysqlDriver> {
        let url = mysql_scheme(&self.url);
        let opts = options(&url, self.statement_cache_size, &self.root_certificates).map_err(map_error)?;
        let handle = Handle::try_current()
            .map_err(|_| invalid("no tokio runtime: build the MySQL driver inside one, and use it there"))?;
        if self.max_size == Some(0) {
            return Err(invalid("max_size must be at least 1"));
        }
        let manager = Manager::new(opts, handle, self.wait_timeout);
        let mut pool = Pool::builder(manager);
        if let Some(max_size) = self.max_size {
            pool = pool.max_size(max_size);
        }
        let pool = pool.build().map_err(|error| Error::Driver(Arc::new(error)))?;
        Ok(MysqlDriver::with_pool(pool))
    }
}

/// `url` with a `mariadb://` scheme read as `mysql://`: the two servers speak one protocol, and
/// `mysql_async` accepts the second name only.
fn mysql_scheme(url: &str) -> String {
    let trimmed = url.trim_start();
    match trimmed.get(..8) {
        Some(scheme) if scheme.eq_ignore_ascii_case("mariadb:") => format!("mysql:{}", &trimmed[8..]),
        _ => url.to_owned(),
    }
}

fn invalid(message: &str) -> Error {
    Error::Driver(Arc::new(io::Error::new(io::ErrorKind::InvalidInput, message.to_owned())))
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "mysql://hermione:crookshanks@db.example.com/hogwarts";

    #[test]
    fn a_driver_outside_a_runtime_is_an_error_not_a_panic() {
        let error = MysqlDriver::builder(URL).build().unwrap_err();
        assert!(
            matches!(&error, Error::Driver(inner) if inner.to_string().contains("no tokio runtime")),
            "{error:?}"
        );
    }

    #[test]
    fn debug_leaves_out_the_connection_string() {
        let shown = format!("{:?}", MysqlDriver::builder(URL));
        assert!(!shown.contains("crookshanks") && !shown.contains("hermione"), "{shown}");
    }

    #[tokio::test]
    async fn a_root_certificate_needs_a_url_that_asks_for_tls() {
        let error = MysqlDriver::builder(URL).root_certificate("pem").build().unwrap_err();
        assert!(
            matches!(&error, Error::Driver(inner) if inner.to_string().contains("require_ssl")),
            "{error:?}"
        );
        assert!(!error.to_string().contains("crookshanks"), "{error}");
    }

    #[tokio::test]
    async fn a_pool_of_zero_connections_is_refused() {
        let error = MysqlDriver::builder(URL).max_size(0).build().unwrap_err();
        assert!(
            matches!(&error, Error::Driver(inner) if inner.to_string().contains("max_size")),
            "{error:?}"
        );
    }

    #[test]
    fn a_mariadb_scheme_is_read_as_the_mysql_one() {
        assert_eq!(
            mysql_scheme("mariadb://root:pw@db.example.com/hogwarts"),
            "mysql://root:pw@db.example.com/hogwarts"
        );
        assert_eq!(
            mysql_scheme("  MariaDB://root@db.example.com/hogwarts"),
            "mysql://root@db.example.com/hogwarts"
        );
        assert_eq!(
            mysql_scheme("mysql://root@db.example.com/hogwarts"),
            "mysql://root@db.example.com/hogwarts"
        );
        assert_eq!(mysql_scheme("maria"), "maria");
    }

    #[tokio::test]
    async fn a_mariadb_url_builds_a_driver() {
        MysqlDriver::builder("mariadb://hermione:crookshanks@db.example.com/hogwarts")
            .build()
            .unwrap();
    }

    #[tokio::test]
    async fn a_url_that_does_not_parse_is_an_error_without_the_password() {
        let error = MysqlDriver::builder("postgres://hermione:crookshanks@db.example.com/hogwarts")
            .build()
            .unwrap_err();
        assert!(matches!(&error, Error::Driver(_)), "{error:?}");
        assert!(!error.to_string().contains("crookshanks"), "{error}");
    }

    #[tokio::test]
    async fn a_bad_url_parameter_names_the_parameter_and_omits_the_value() {
        for (url, param) in [
            (
                "mysql://hermione:crookshanks@db.example.com/hogwarts?require_ssl=SECRETPW",
                "require_ssl",
            ),
            (
                "mysql://hermione:crookshanks@db.example.com/hogwarts?verify_identity=SECRETPW",
                "verify_identity",
            ),
            (
                "mariadb://hermione:crookshanks@db.example.com/hogwarts?require_ssl=SECRETPW",
                "require_ssl",
            ),
        ] {
            let error = MysqlDriver::builder(url).build().unwrap_err();
            let shown = error.to_string();
            assert!(matches!(&error, Error::Driver(_)), "{error:?}");
            assert!(shown.contains(param), "{shown}");
            assert!(!shown.contains("SECRETPW") && !shown.contains("crookshanks"), "{shown}");
            let debug = format!("{error:?}");
            assert!(!debug.contains("SECRETPW") && !debug.contains("crookshanks"), "{debug}");
        }
    }

    #[tokio::test]
    async fn a_valid_url_builds_without_connecting() {
        let driver = MysqlDriver::builder(URL)
            .max_size(2)
            .statement_cache_size(0)
            .build()
            .unwrap();
        assert!(!format!("{driver:?}").contains("crookshanks"));
    }
}
