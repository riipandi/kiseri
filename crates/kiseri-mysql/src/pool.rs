//! The pool's connection manager: it opens each connection, notes whether the server is MySQL or
//! MariaDB, and checks an idle connection before it is handed out.

use std::error::Error as StdError;
use std::fmt;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::task::Poll;
use std::time::Duration;

use deadpool::managed::{self, Metrics, RecycleError, RecycleResult};
use mysql_async::prelude::Queryable;
use mysql_async::{Conn, Error as MyError, Opts};
use tokio::runtime::Handle;
use tokio::time::{sleep, timeout};

use crate::dialect::Flavor;

/// How many prepared statements a connection keeps unless the builder says otherwise.
pub(crate) const DEFAULT_STATEMENT_CACHE_SIZE: usize = 100;

/// How long a query waits for a free connection and a new connection takes to open, unless the
/// builder says otherwise.
pub(crate) const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

/// How long a connection sits idle before the next checkout checks it.
const HEALTH_CHECK_AFTER: Duration = Duration::from_secs(30);

/// A pool of MySQL connections opened through a [`Manager`].
pub(crate) type Pool = managed::Pool<Manager>;

/// A connection checked out of a [`Pool`].
pub(crate) type Client = managed::Object<Manager>;

/// Why a connection could not be opened.
#[derive(Debug)]
pub(crate) enum ConnectError {
    /// The server, or the protocol, refused or failed.
    Mysql(MyError),
    /// Opening the connection took longer than the connect timeout.
    TimedOut,
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mysql(error) => write!(f, "cannot connect: {error}"),
            Self::TimedOut => f.write_str("connecting timed out"),
        }
    }
}

impl StdError for ConnectError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Mysql(error) => Some(error),
            Self::TimedOut => None,
        }
    }
}

/// What every connection runs on connect and again after `Conn::reset()`, which puts the session
/// back to the server's defaults:
///
/// - `utf8mb4`, so the text the driver sends and reads is UTF-8 whatever the server's default is;
/// - `time_zone = '+00:00'`, so a `timestamp` column reads and writes UTC;
/// - `sql_mode` without `NO_BACKSLASH_ESCAPES`, because with it `\` is an ordinary character in a
///   string literal, and the compiler writes a literal (a column default) with `\` doubled.
///
/// The `sql_mode` is edited, not replaced, so the server's other modes stay.
const SESSION_SETUP: &str = "set names utf8mb4, time_zone = '+00:00', \
     sql_mode = trim(both ',' from replace(concat(',', @@sql_mode, ','), ',NO_BACKSLASH_ESCAPES,', ','))";

/// The connection settings every connection of the pool uses: the URL's, plus the session setup,
/// the matched-row count of `update` (`CLIENT_FOUND_ROWS`, as the other drivers count), and the
/// statement cache. `prefer_socket` is off so a connection goes where the URL says, not to a Unix
/// socket the server announces.
pub(crate) fn options(url: &str, statement_cache_size: usize, root_certificates: &[Vec<u8>]) -> Result<Opts, MyError> {
    let opts = Opts::from_url(url)?;
    // Without a TLS backend `mysql_async` panics on the first connect when the URL asks for TLS.
    if !cfg!(feature = "tls") && opts.ssl_opts().is_some() {
        return Err(MyError::Other(
            "the URL asks for TLS, but this build has no TLS support (the `tls` feature of kiseri-mysql)".into(),
        ));
    }
    if opts.ssl_opts().is_some() {
        install_default_crypto_provider();
    }
    let ssl_opts = match (opts.ssl_opts(), root_certificates.is_empty()) {
        (Some(ssl), false) => {
            let mut roots = ssl.root_certs().to_vec();
            roots.extend(root_certificates.iter().map(|pem| pem.clone().into()));
            Some(ssl.clone().with_root_certs(roots))
        }
        (None, false) => {
            return Err(MyError::Other(
                "a root certificate needs a URL that asks for TLS (`require_ssl=true`)".into(),
            ));
        }
        (ssl, true) => ssl.cloned(),
    };
    Ok(mysql_async::OptsBuilder::from_opts(opts)
        .ssl_opts(ssl_opts)
        .client_found_rows(true)
        .prefer_socket(false)
        .stmt_cache_size(statement_cache_size)
        .setup(vec![SESSION_SETUP])
        .into())
}

/// Makes `ring` the process's rustls provider when the application has not picked one.
/// `mysql_async` builds its TLS configuration with `ClientConfig::builder()`, which reads the
/// process default and panics when none is set and the build links both `ring` and `aws-lc-rs`
/// (`kiseri-mssql` brings the second). An application's own `install_default` always wins.
#[cfg(feature = "tls")]
fn install_default_crypto_provider() {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        // A lost race means another thread installed one; either provider serves.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}

#[cfg(not(feature = "tls"))]
fn install_default_crypto_provider() {}

/// The flavor of the server the pool reaches and the flavor the dialect was picked for, each
/// learned at a different time (the first connection, the dialect's construction), so a mismatch
/// is found by whichever comes second.
#[derive(Debug, Default)]
struct FlavorWatch {
    server: AtomicU8,
    picked: AtomicU8,
    warned: AtomicBool,
}

impl FlavorWatch {
    // 0 is "not known yet".
    fn encode(flavor: Flavor) -> u8 {
        match flavor {
            Flavor::Mysql => 1,
            Flavor::Mariadb => 2,
        }
    }

    fn decode(code: u8) -> Option<Flavor> {
        match code {
            1 => Some(Flavor::Mysql),
            2 => Some(Flavor::Mariadb),
            _ => None,
        }
    }

    fn server(&self) -> Option<Flavor> {
        Self::decode(self.server.load(Ordering::Acquire))
    }

    fn set_server(&self, flavor: Flavor) {
        self.server.store(Self::encode(flavor), Ordering::Release);
        self.compare();
    }

    fn set_picked(&self, flavor: Flavor) {
        self.picked.store(Self::encode(flavor), Ordering::Release);
        self.compare();
    }

    /// Warns once when both are known and differ. The pick is never changed: it wins.
    fn compare(&self) {
        let (Some(server), Some(picked)) = (
            Self::decode(self.server.load(Ordering::Acquire)),
            Self::decode(self.picked.load(Ordering::Acquire)),
        ) else {
            return;
        };
        if server != picked && !self.warned.swap(true, Ordering::AcqRel) {
            tracing::warn!(
                picked = picked.name(),
                server = server.name(),
                "the dialect was picked for {} but the server is {}; the pick stays, and SQL it \
                 compiles for {} may fail on this server",
                picked.name(),
                server.name(),
                picked.name(),
            );
        }
    }
}

/// Opens, checks, and closes the pool's connections.
///
/// A connection is "recycled" before it is handed out: when it has sat idle for a while, a ping
/// proves the link still answers.
pub(crate) struct Manager {
    opts: Opts,
    handle: Handle,
    connect_timeout: Duration,
    wait_timeout: Duration,
    flavor: FlavorWatch,
    /// How many `create` calls and health checks are running, so a waiter's timer does not cut a
    /// connection short.
    creating: AtomicUsize,
}

impl fmt::Debug for Manager {
    // Not derived: the options hold the password.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Manager")
            .field("connect_timeout", &self.connect_timeout)
            .field("wait_timeout", &self.wait_timeout)
            .finish_non_exhaustive()
    }
}

impl Manager {
    pub(crate) fn new(opts: Opts, handle: Handle, wait_timeout: Duration) -> Self {
        Self {
            opts,
            handle,
            connect_timeout: DEFAULT_TIMEOUT,
            wait_timeout,
            flavor: FlavorWatch::default(),
            creating: AtomicUsize::new(0),
        }
    }

    /// The runtime the driver's tasks run on.
    pub(crate) fn handle(&self) -> &Handle {
        &self.handle
    }

    /// The flavor of the server, once a connection has opened.
    pub(crate) fn server_flavor(&self) -> Option<Flavor> {
        self.flavor.server()
    }

    /// Records the flavor a dialect was picked for, to warn when the server is the other one.
    pub(crate) fn expect_flavor(&self, flavor: Flavor) {
        self.flavor.set_picked(flavor);
    }

    pub(crate) fn connect_timeout(&self) -> Duration {
        self.connect_timeout
    }

    /// A connection outside the pool, for a statement that must not wait for a free one (a `KILL`).
    pub(crate) async fn open_detached(&self) -> Result<Conn, ConnectError> {
        match timeout(self.connect_timeout, Conn::new(self.opts.clone())).await {
            Ok(conn) => conn.map_err(ConnectError::Mysql),
            Err(_) => Err(ConnectError::TimedOut),
        }
    }

    /// Takes a connection from `pool`, waiting at most the wait timeout for one to be free.
    pub(crate) async fn checkout(pool: &Pool) -> Result<Client, kiseri::Error> {
        let manager = pool.manager();
        let limit = manager.wait_timeout;
        let mut get = pin!(pool.get());
        let mut timer = Box::pin(sleep(limit));
        poll_fn(|cx| {
            if let Poll::Ready(client) = get.as_mut().poll(cx) {
                return Poll::Ready(client.map_err(crate::error::map_pool_error));
            }
            if timer.as_mut().poll(cx).is_ready() {
                // A connection being opened is bounded by the connect timeout, and it is not a
                // wait for a free one: keep waiting, and look again later.
                if manager.creating.load(Ordering::Acquire) == 0 {
                    return Poll::Ready(Err(kiseri::Error::ConnectionBusy));
                }
                timer = Box::pin(sleep(limit));
                // The new timer is polled on the next round, so a zero limit cannot spin here.
                cx.waker().wake_by_ref();
            }
            Poll::Pending
        })
        .await
    }

    async fn connect(&self) -> Result<Conn, ConnectError> {
        let mut conn = self.open_detached().await?;
        // `Conn::server_version` is the number alone, and the flavor is private to `mysql_async`,
        // so the version string is read: MariaDB's has `MariaDB` in it.
        let version: Option<String> = match timeout(self.connect_timeout, conn.query_first("select version()")).await {
            Ok(version) => version.map_err(ConnectError::Mysql)?,
            Err(_) => return Err(ConnectError::TimedOut),
        };
        if let Some(version) = version {
            self.flavor.set_server(Flavor::of_version(&version));
        }
        Ok(conn)
    }
}

/// Counts a running `create`, also when its future is dropped.
struct Creating<'a>(&'a AtomicUsize);

impl<'a> Creating<'a> {
    fn new(count: &'a AtomicUsize) -> Self {
        count.fetch_add(1, Ordering::AcqRel);
        Self(count)
    }
}

impl Drop for Creating<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

impl managed::Manager for Manager {
    type Type = Conn;
    type Error = ConnectError;

    async fn create(&self) -> Result<Conn, ConnectError> {
        let _creating = Creating::new(&self.creating);
        self.connect().await
    }

    async fn recycle(&self, conn: &mut Conn, metrics: &Metrics) -> RecycleResult<ConnectError> {
        if conn.is_disconnected() {
            return Err(RecycleError::message("connection closed"));
        }
        // `last_used` counts from the last checkout, so it can only overstate the idle time: a
        // connection used for a while is checked once more than needed, never once too few.
        if metrics.last_used() < HEALTH_CHECK_AFTER {
            return Ok(());
        }
        // Counted with `create`: the wait for a free connection must not give up on a check that
        // the connect timeout already bounds.
        let _checking = Creating::new(&self.creating);
        match timeout(self.connect_timeout, conn.ping()).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => Err(RecycleError::Backend(ConnectError::Mysql(error))),
            Err(_) => Err(RecycleError::message("the health check timed out")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_options_carry_the_session_setup_and_the_counts() {
        let opts = options("mysql://hermione:crookshanks@db.example.com:3307/hogwarts", 7, &[]).unwrap();
        assert!(opts.client_found_rows());
        assert!(!opts.prefer_socket());
        assert_eq!(opts.stmt_cache_size(), 7);
        assert_eq!(opts.setup(), [SESSION_SETUP]);
        assert_eq!(opts.db_name(), Some("hogwarts"));
        assert_eq!(opts.tcp_port(), 3307);
    }

    #[test]
    fn a_url_that_is_not_mysql_is_refused_without_echoing_it() {
        let error = options("postgres://hermione:crookshanks@db.example.com/hogwarts", 7, &[]).unwrap_err();
        assert!(!error.to_string().contains("crookshanks"), "{error}");
    }

    #[cfg(not(feature = "tls"))]
    #[test]
    fn a_url_that_asks_for_tls_is_refused_without_a_tls_feature() {
        let error =
            options("mysql://hermione:crookshanks@db.example.com/hogwarts?require_ssl=true", 7, &[]).unwrap_err();
        assert!(error.to_string().contains("no TLS support"), "{error}");
        assert!(!error.to_string().contains("crookshanks"), "{error}");
    }

    #[test]
    fn a_root_certificate_without_a_tls_url_is_refused() {
        let error = options("mysql://hermione:crookshanks@db.example.com/hogwarts", 7, &[b"pem".to_vec()]).unwrap_err();
        assert!(error.to_string().contains("require_ssl"), "{error}");
        assert!(!error.to_string().contains("crookshanks"), "{error}");
    }

    #[cfg(feature = "tls")]
    #[test]
    fn a_root_certificate_joins_the_roots_of_a_tls_url() {
        let url = "mysql://hermione:crookshanks@db.example.com/hogwarts?require_ssl=true&verify_identity=false";
        let opts = options(url, 7, &[b"first".to_vec(), b"second".to_vec()]).unwrap();
        let ssl = opts.ssl_opts().unwrap();
        assert_eq!(ssl.root_certs().len(), 2);
        assert!(ssl.skip_domain_validation());
        assert!(rustls::crypto::CryptoProvider::get_default().is_some());
        assert!(
            options(url, 7, &[])
                .unwrap()
                .ssl_opts()
                .unwrap()
                .root_certs()
                .is_empty()
        );
    }

    #[test]
    fn the_session_setup_leaves_the_other_modes_alone() {
        // The edit is done by the server; this pins the text so a change is deliberate.
        assert!(SESSION_SETUP.contains("',NO_BACKSLASH_ESCAPES,'"));
        assert!(SESSION_SETUP.contains("names utf8mb4"));
        assert!(SESSION_SETUP.contains("time_zone = '+00:00'"));
    }

    #[test]
    fn the_flavor_of_the_server_is_read_from_its_version_string() {
        assert_eq!(Flavor::of_version("8.4.13"), Flavor::Mysql);
        assert_eq!(Flavor::of_version("9.7.0-commercial"), Flavor::Mysql);
        assert_eq!(Flavor::of_version("11.4.14-MariaDB-ubu2404"), Flavor::Mariadb);
        assert_eq!(Flavor::of_version("5.5.5-10.11.6-MariaDB"), Flavor::Mariadb);
    }

    /// Counts the events a closure emits at the warning level.
    fn warnings(run: impl FnOnce()) -> usize {
        use std::sync::Arc;
        use tracing::span::{Attributes, Id, Record};
        use tracing::{Event, Level, Metadata, Subscriber};

        struct Count(Arc<AtomicUsize>);
        impl Subscriber for Count {
            fn enabled(&self, _: &Metadata<'_>) -> bool {
                true
            }
            fn new_span(&self, _: &Attributes<'_>) -> Id {
                Id::from_u64(1)
            }
            fn record(&self, _: &Id, _: &Record<'_>) {}
            fn record_follows_from(&self, _: &Id, _: &Id) {}
            fn event(&self, event: &Event<'_>) {
                if *event.metadata().level() == Level::WARN {
                    self.0.fetch_add(1, Ordering::SeqCst);
                }
            }
            fn enter(&self, _: &Id) {}
            fn exit(&self, _: &Id) {}
        }

        let count = Arc::new(AtomicUsize::new(0));
        tracing::subscriber::with_default(Count(Arc::clone(&count)), run);
        count.load(Ordering::SeqCst)
    }

    #[test]
    fn a_mismatch_logs_one_warning_however_often_it_is_seen() {
        let seen = warnings(|| {
            let watch = FlavorWatch::default();
            watch.set_picked(Flavor::Mysql);
            watch.set_server(Flavor::Mariadb);
            watch.set_server(Flavor::Mariadb);
            watch.set_picked(Flavor::Mysql);
        });
        assert_eq!(seen, 1);
        let matching = warnings(|| {
            let watch = FlavorWatch::default();
            watch.set_server(Flavor::Mysql);
            watch.set_picked(Flavor::Mysql);
        });
        assert_eq!(matching, 0);
    }

    #[test]
    fn a_flavor_is_unknown_until_a_connection_opens_and_a_pick_never_changes_it() {
        let watch = FlavorWatch::default();
        assert_eq!(watch.server(), None);
        watch.set_picked(Flavor::Mysql);
        assert_eq!(watch.server(), None);
        watch.set_server(Flavor::Mariadb);
        assert_eq!(watch.server(), Some(Flavor::Mariadb));
        assert!(
            watch.warned.load(Ordering::Acquire),
            "a mismatch warns, whichever side came second"
        );
    }

    #[test]
    fn a_pick_that_matches_the_server_warns_nothing() {
        let watch = FlavorWatch::default();
        watch.set_server(Flavor::Mariadb);
        watch.set_picked(Flavor::Mariadb);
        assert!(!watch.warned.load(Ordering::Acquire));
    }
}
