//! The builder that turns a connection string and a few settings into a [`PostgresDriver`].

use std::fmt;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use kiseri::{Error, Result};
use tokio_postgres::Config;

use crate::driver::PostgresDriver;
use crate::error::map_error;
use crate::pool::{Connect, DEFAULT_HEALTH_CHECK_AFTER, DEFAULT_STATEMENT_CACHE_SIZE, Manager, Pool};
use crate::runtime::Runtime;

/// How long a query waits for a free connection and a new connection takes to open, unless the
/// builder says otherwise.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

/// Builds a [`PostgresDriver`]: the pool's size and timeouts, the TLS connector, and the
/// [`Runtime`] it runs on. Get one from [`PostgresDriver::builder`].
///
/// A [`Runtime`] is required, unless the `runtime-tokio` feature is on and you call
/// [`PostgresDriver::connect`] instead. Everything else has a default: the pool size `deadpool`
/// picks (two connections per logical CPU), five seconds for a query to wait for a free connection, five
/// seconds for a connection to open, a cache of 100 prepared statements per connection, a health
/// check of a connection that sat idle for 30 seconds, and no TLS.
///
/// Since v0.1.0.
#[must_use]
pub struct PostgresDriverBuilder {
    url: String,
    max_size: Option<usize>,
    wait_timeout: Duration,
    connect_timeout: Duration,
    statement_cache_size: usize,
    health_check_after: Option<Duration>,
    tls: Option<Box<dyn Connect>>,
    runtime: Option<Arc<dyn Runtime>>,
}

// Not derived: the connection string can hold a password, which the printout must not show.
impl fmt::Debug for PostgresDriverBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PostgresDriverBuilder")
            .field("max_size", &self.max_size)
            .field("wait_timeout", &self.wait_timeout)
            .field("connect_timeout", &self.connect_timeout)
            .field("statement_cache_size", &self.statement_cache_size)
            .field("health_check_after", &self.health_check_after)
            .field("tls", &self.tls.is_some())
            .field("runtime", &self.runtime)
            .finish_non_exhaustive()
    }
}

impl PostgresDriverBuilder {
    pub(crate) fn new(url: &str) -> Self {
        Self {
            url: url.to_owned(),
            max_size: None,
            wait_timeout: DEFAULT_TIMEOUT,
            connect_timeout: DEFAULT_TIMEOUT,
            statement_cache_size: DEFAULT_STATEMENT_CACHE_SIZE,
            health_check_after: Some(DEFAULT_HEALTH_CHECK_AFTER),
            tls: None,
            runtime: None,
        }
    }

    /// The most connections the pool holds open. Zero is refused by [`build`](Self::build).
    ///
    /// Since v0.1.0.
    pub fn max_size(mut self, max_size: usize) -> Self {
        self.max_size = Some(max_size);
        self
    }

    /// The longest a query waits for a free connection when the pool is full, before it fails
    /// with [`Error::ConnectionBusy`]. A connection that is being opened is not a wait for a
    /// free one: it is bounded by the [connect timeout](Self::connect_timeout).
    ///
    /// A wait always has a limit: the default is 5 s, and there is no way to wait for ever, so a
    /// pool that is stuck fails its callers instead of hanging them.
    ///
    /// Since v0.1.0.
    pub fn wait_timeout(mut self, timeout: Duration) -> Self {
        self.wait_timeout = timeout;
        self
    }

    /// The longest one attempt to open a connection to one host takes: name lookup, TLS, and
    /// login included. A `connect_timeout` in the connection string applies too, and the shorter
    /// of the two wins.
    ///
    /// An attempt always has a limit: the default is 5 s, and there is no way to turn it off.
    ///
    /// Since v0.1.0.
    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// How many prepared statements each connection keeps, by SQL text. A statement that runs
    /// again skips the prepare round trip; when the cache is full, the least recently used
    /// statement is closed on the server. The default is 100. `0` turns the cache off, so every
    /// run prepares its statement first, which a proxy that does not keep statements across
    /// queries (PgBouncer in transaction mode) needs.
    ///
    /// A statement the server rejects because the schema changed under it (SQLSTATE `0A000`) is
    /// dropped from the cache. A query outside a transaction is then prepared again and run once
    /// more; a stream, or a query inside a transaction (which that error aborts, as any failed
    /// statement does), returns the error, and the next run prepares afresh. A schema statement
    /// or raw SQL that returns no columns clears the cache of the connection that ran it.
    ///
    /// Since v0.1.0.
    pub fn statement_cache_size(mut self, size: usize) -> Self {
        self.statement_cache_size = size;
        self
    }

    /// How long a pooled connection may sit idle before the next checkout checks it: an empty
    /// query that must be answered within the [connect timeout](Self::connect_timeout). A
    /// connection that fails the check is closed and the pool opens a new one, so a link that died
    /// without a reset (a firewall that dropped the mapping, a server host that vanished) costs one
    /// timeout, not the system's minutes of retransmission. The default is 30 s; `None` never
    /// checks, and a connection is only tested for being open. TCP keepalive from the connection
    /// string (`keepalives_idle`, `keepalives_interval`, `keepalives_retries`) does the same job
    /// for a connection that is in use, and this check also covers a Unix socket.
    ///
    /// The idle time is counted from the connection's last checkout, so a connection that was
    /// used for a while may be checked once more than needed. A check is one round trip.
    ///
    /// Since v0.1.0.
    pub fn health_check_after(mut self, after: Option<Duration>) -> Self {
        self.health_check_after = after;
        self
    }

    /// Secures every connection, and the cancel requests sent for a dropped query, with
    /// `connector`: a `MakeTlsConnect` from a crate such as `postgres-native-tls` or
    /// `tokio-postgres-rustls`. Whether TLS is used, and how strictly, follows the `sslmode` of
    /// the connection string: `sslmode=require` makes a server that does not offer TLS an
    /// error, and without it `tokio-postgres` uses TLS only when the server offers it.
    ///
    /// The connector is asked for a TLS session with the `host` name of the connection string,
    /// also when `hostaddr` gives the address to dial, so a certificate is checked against the
    /// name. Without this call the connection is in the clear.
    ///
    /// Needs the `tls` feature.
    ///
    /// Since v0.1.0.
    #[cfg(feature = "tls")]
    pub fn tls<C>(mut self, connector: C) -> Self
    where
        C: tokio_postgres::tls::MakeTlsConnect<crate::Socket> + Send + 'static,
        C::Stream: Send + 'static,
        C::TlsConnect: Send + 'static,
        <C::TlsConnect as tokio_postgres::tls::TlsConnect<crate::Socket>>::Future: Send,
    {
        self.tls = Some(Box::new(crate::pool::Tls(std::sync::Mutex::new(connector))));
        self
    }

    /// The runtime that spawns the driver's tasks, times its waits, and opens its sockets:
    /// `TokioRuntime` (feature `runtime-tokio`), `SmolRuntime` (feature `runtime-smol`), or your own.
    ///
    /// Since v0.1.0.
    pub fn runtime(mut self, runtime: impl Runtime) -> Self {
        self.runtime = Some(Arc::new(runtime));
        self
    }

    /// Builds the driver. The pool opens connections on first use, so a wrong host or password
    /// fails the first query, not this call.
    ///
    /// # Errors
    ///
    /// [`Error::Driver`] when the connection string does not parse, no [`runtime`](Self::runtime)
    /// was set, or [`max_size`](Self::max_size) is zero.
    ///
    /// Since v0.1.0.
    pub fn build(self) -> Result<PostgresDriver> {
        let config: Config = self.url.parse().map_err(map_error)?;
        let runtime = self
            .runtime
            .ok_or_else(|| invalid("no runtime: call `PostgresDriverBuilder::runtime`"))?;
        if self.max_size == Some(0) {
            return Err(invalid("max_size must be at least 1"));
        }
        let manager = Manager::new(config, runtime)
            .connect_timeout(Some(self.connect_timeout))
            .wait_timeout(Some(self.wait_timeout))
            .statement_cache_size(self.statement_cache_size)
            .health_check_after(self.health_check_after);
        #[cfg(feature = "tls")]
        let manager = match self.tls {
            Some(tls) => manager.connector(tls),
            None => manager,
        };
        let mut pool = Pool::builder(manager);
        if let Some(max_size) = self.max_size {
            pool = pool.max_size(max_size);
        }
        let pool = pool.build().map_err(|error| Error::Driver(Arc::new(error)))?;
        Ok(PostgresDriver::with_pool(pool))
    }
}

fn invalid(message: &str) -> Error {
    Error::Driver(Arc::new(io::Error::new(io::ErrorKind::InvalidInput, message.to_owned())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_driver_without_a_runtime_is_an_error_not_a_panic() {
        let error = PostgresDriver::builder("postgres://hermione:crookshanks@db.example.com/hogwarts")
            .build()
            .unwrap_err();
        assert!(
            matches!(&error, Error::Driver(inner) if inner.to_string().contains("no runtime")),
            "{error:?}"
        );
    }

    #[test]
    fn debug_leaves_out_the_connection_string() {
        let shown = format!(
            "{:?}",
            PostgresDriver::builder("postgres://hermione:crookshanks@db.example.com/hogwarts")
        );
        assert!(!shown.contains("crookshanks") && !shown.contains("hermione"), "{shown}");
    }

    #[cfg(feature = "runtime-tokio")]
    #[test]
    fn a_pool_of_zero_connections_is_refused() {
        let error = PostgresDriver::builder("postgres://hermione:crookshanks@db.example.com/hogwarts")
            .runtime(crate::TokioRuntime::new())
            .max_size(0)
            .build()
            .unwrap_err();
        assert!(
            matches!(&error, Error::Driver(inner) if inner.to_string().contains("max_size")),
            "{error:?}"
        );
    }
}
