//! The pool's connection manager: it opens each connection, refuses a MariaDB server, and checks
//! an idle connection before it is handed out.

use std::error::Error as StdError;
use std::fmt;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;
use std::time::Duration;

use deadpool::managed::{self, Metrics, RecycleError, RecycleResult};
use mysql_async::prelude::Queryable;
use mysql_async::{Conn, Error as MyError, Opts};
use tokio::runtime::Handle;
use tokio::time::{sleep, timeout};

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
    /// The server is MariaDB, which this release does not support.
    Mariadb(String),
    /// Opening the connection took longer than the connect timeout.
    TimedOut,
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mysql(error) => write!(f, "cannot connect: {error}"),
            Self::Mariadb(version) => write!(
                f,
                "the server is MariaDB ({version}); MariaDB is supported from Kiseri v0.4.0, and this release connects to MySQL only"
            ),
            Self::TimedOut => f.write_str("connecting timed out"),
        }
    }
}

impl StdError for ConnectError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Mysql(error) => Some(error),
            Self::Mariadb(_) | Self::TimedOut => None,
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
pub(crate) fn options(url: &str, statement_cache_size: usize) -> Result<Opts, MyError> {
    let opts = Opts::from_url(url)?;
    // Without a TLS backend `mysql_async` panics on the first connect when the URL asks for TLS.
    if !cfg!(feature = "tls") && opts.ssl_opts().is_some() {
        return Err(MyError::Other(
            "the URL asks for TLS, but this build has no TLS support (the `tls` feature of kiseri-mysql)".into(),
        ));
    }
    Ok(mysql_async::OptsBuilder::from_opts(opts)
        .client_found_rows(true)
        .prefer_socket(false)
        .stmt_cache_size(statement_cache_size)
        .setup(vec![SESSION_SETUP])
        .into())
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
            creating: AtomicUsize::new(0),
        }
    }

    /// The runtime the driver's tasks run on.
    pub(crate) fn handle(&self) -> &Handle {
        &self.handle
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
        match version {
            Some(version) if version.to_ascii_lowercase().contains("mariadb") => Err(ConnectError::Mariadb(version)),
            _ => Ok(conn),
        }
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
        let opts = options("mysql://hermione:crookshanks@db.example.com:3307/hogwarts", 7).unwrap();
        assert!(opts.client_found_rows());
        assert!(!opts.prefer_socket());
        assert_eq!(opts.stmt_cache_size(), 7);
        assert_eq!(opts.setup(), [SESSION_SETUP]);
        assert_eq!(opts.db_name(), Some("hogwarts"));
        assert_eq!(opts.tcp_port(), 3307);
    }

    #[test]
    fn a_url_that_is_not_mysql_is_refused_without_echoing_it() {
        let error = options("postgres://hermione:crookshanks@db.example.com/hogwarts", 7).unwrap_err();
        assert!(!error.to_string().contains("crookshanks"), "{error}");
    }

    #[cfg(not(feature = "tls"))]
    #[test]
    fn a_url_that_asks_for_tls_is_refused_without_a_tls_feature() {
        let error = options("mysql://hermione:crookshanks@db.example.com/hogwarts?require_ssl=true", 7).unwrap_err();
        assert!(error.to_string().contains("no TLS support"), "{error}");
        assert!(!error.to_string().contains("crookshanks"), "{error}");
    }

    #[test]
    fn the_session_setup_leaves_the_other_modes_alone() {
        // The edit is done by the server; this pins the text so a change is deliberate.
        assert!(SESSION_SETUP.contains("',NO_BACKSLASH_ESCAPES,'"));
        assert!(SESSION_SETUP.contains("names utf8mb4"));
        assert!(SESSION_SETUP.contains("time_zone = '+00:00'"));
    }

    #[test]
    fn a_mariadb_server_is_refused_with_a_message_that_names_the_release() {
        let message = ConnectError::Mariadb("11.4.14-MariaDB".to_owned()).to_string();
        assert!(message.contains("v0.4.0") && message.contains("11.4.14"), "{message}");
    }
}
