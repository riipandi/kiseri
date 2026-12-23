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
/// check of a connection that sat idle for 30 seconds, and no TLS. With the `neon` feature, a host
/// under `neon.tech` gets TLS and the pooler setting its endpoint needs.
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
    transaction_pooler: Option<bool>,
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
            .field("transaction_pooler", &self.transaction_pooler)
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
            transaction_pooler: None,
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
    /// run prepares its statement first, which a pooler that does not track prepared statements
    /// needs (PgBouncer before 1.21, or with `max_prepared_statements = 0`).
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

    /// Whether the server is a pooler in transaction mode, such as PgBouncer with
    /// `pool_mode = transaction`, which gives a server connection to another client after each
    /// transaction. Set it for every such pooler: without it, dropping a query can cancel or end
    /// the query of another client.
    ///
    /// With it, the driver keeps nothing that belongs to the server's session: a dropped query is
    /// cancelled with a request the pooler routes to that query, and its connection to the pooler is
    /// closed ([`PostgresDriver`] says how each cancel strategy behaves).
    ///
    /// A [`Migrator`](kiseri::Migrator) on this driver refuses to run
    /// ([`MigrationError::NoSession`](kiseri::migration::MigrationError::NoSession)): its lock needs a
    /// session of its own. Give migrations a driver that connects to the database directly.
    ///
    /// The pooler shares prepared statements between its clients by their SQL text, so one that a
    /// schema change has outdated would keep failing (SQLSTATE `0A000`). The driver prepares such a
    /// query again with a comment at its end, which makes the text new: a query or a stream outside
    /// a transaction succeeds on the first call, and one inside a transaction fails once.
    ///
    /// Name the columns instead of `select *` where the schema may change under a running program.
    /// The pooler can run a statement on a server connection that plans it for the new schema
    /// without a word: rows with another number of columns fail once, but when one column replaced
    /// another of the same type, its values arrive under the old column's name.
    ///
    /// The setting does not make session state work: a temporary table, a `set`, or a session
    /// advisory lock made outside a transaction may be gone at the next statement, also inside
    /// [`Kiseri::connection`](kiseri::Kiseri::connection). Keep such work in one transaction, or
    /// connect to the database directly.
    ///
    /// Off by default. With the `neon` feature it is on by itself for Neon's pooled endpoints
    /// (`ep-..-pooler.<region>.<cloud>.neon.tech`), and a call to this method wins over that.
    ///
    /// Since v0.8.0.
    pub fn transaction_pooler(mut self, enabled: bool) -> Self {
        self.transaction_pooler = Some(enabled);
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
    /// name. Without this call the connection is in the clear, except to a host under `neon.tech`
    /// with the `neon` feature: that one is always encrypted, and the server's certificate is
    /// checked against the Mozilla roots and the host name, whatever the `sslmode` says. A connector
    /// given here replaces the built-in one.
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
        #[cfg(feature = "neon")]
        let (pooled, neon) = (crate::neon::names_a_pooler(&config), crate::neon::names_neon(&config));
        #[cfg(not(feature = "neon"))]
        let pooled = false;
        let manager = Manager::new(config, runtime)
            .connect_timeout(Some(self.connect_timeout))
            .wait_timeout(Some(self.wait_timeout))
            .statement_cache_size(self.statement_cache_size)
            .health_check_after(self.health_check_after)
            .transaction_pooler(self.transaction_pooler.unwrap_or(pooled));
        #[cfg(feature = "tls")]
        let manager = match self.tls {
            Some(tls) => manager.connector(tls),
            #[cfg(feature = "neon")]
            None if neon => manager.connector(Box::new(crate::neon::NeonTls::new()?)),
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
    #[cfg(feature = "runtime-tokio")]
    use kiseri::driver::Driver;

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

    #[cfg(feature = "runtime-tokio")]
    #[test]
    fn the_pooler_setting_follows_the_host_unless_it_is_set() {
        const POOLED: &str = "postgres://hermione@ep-owl-pooler.eu-central-1.aws.neon.tech/hogwarts";
        const OTHER: &str = "postgres://hermione@db-pooler.example.com/hogwarts";
        let pooled = |url: &str, set: Option<bool>| {
            let mut builder = PostgresDriver::builder(url).runtime(crate::TokioRuntime::new());
            if let Some(set) = set {
                builder = builder.transaction_pooler(set);
            }
            !builder.build().unwrap().keeps_session()
        };
        assert_eq!(pooled(POOLED, None), cfg!(feature = "neon"));
        assert!(!pooled(OTHER, None));
        for url in [POOLED, OTHER] {
            assert!(pooled(url, Some(true)));
            assert!(!pooled(url, Some(false)));
        }
        let connected = PostgresDriver::connect(POOLED).unwrap();
        assert_eq!(!connected.keeps_session(), cfg!(feature = "neon"));
    }
}
