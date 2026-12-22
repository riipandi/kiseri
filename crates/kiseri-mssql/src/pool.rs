//! The pool's connection manager: it opens each connection, reads its session id (which a `KILL`
//! names), and checks an idle connection before it is handed out.

use std::error::Error as StdError;
use std::fmt;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;
use std::time::Duration;

use deadpool::managed::{self, Metrics, RecycleError, RecycleResult};
use tiberius::error::Error as TdsError;
use tiberius::{Client as TdsClient, Config};
use tokio::net::TcpStream;
use tokio::runtime::Handle;
use tokio::time::{sleep, timeout};
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};

/// How long a query waits for a free connection and a new connection takes to open, unless the
/// builder says otherwise.
pub(crate) const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

/// How long a connection sits idle before the next checkout checks it.
const HEALTH_CHECK_AFTER: Duration = Duration::from_secs(30);

/// The wire a connection speaks over: tokio's socket, adapted to the `futures` I/O traits.
pub(crate) type Wire = Compat<TcpStream>;

/// A pool of SQL Server connections opened through a [`Manager`].
pub(crate) type Pool = managed::Pool<Manager>;

/// A connection checked out of a [`Pool`].
pub(crate) type Client = managed::Object<Manager>;

/// A logged-in connection and the id of its session on the server.
#[derive(Debug)]
pub(crate) struct Session {
    pub(crate) conn: TdsClient<Wire>,
    /// What `KILL` names, and what `@@spid` answers on the connection.
    pub(crate) spid: u16,
}

/// Why a connection could not be opened.
#[derive(Debug)]
pub(crate) enum ConnectError {
    /// The server, or the protocol, refused or failed.
    Tds(TdsError),
    /// The socket could not be opened.
    Io(std::io::Error),
    /// Opening the connection took longer than the connect timeout.
    TimedOut,
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tds(error) => write!(f, "cannot connect: {error}"),
            Self::Io(error) => write!(f, "cannot connect: {error}"),
            Self::TimedOut => f.write_str("connecting timed out"),
        }
    }
}

impl StdError for ConnectError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Tds(error) => Some(error),
            Self::Io(error) => Some(error),
            Self::TimedOut => None,
        }
    }
}

/// Opens, checks, and closes the pool's connections.
///
/// A connection is "recycled" before it is handed out: when it has sat idle for a while, a
/// `select 1` proves the link still answers.
pub(crate) struct Manager {
    config: Config,
    addr: String,
    handle: Handle,
    connect_timeout: Duration,
    wait_timeout: Duration,
    /// How many `create` calls and health checks are running, so a waiter's timer does not cut a
    /// connection short.
    creating: AtomicUsize,
}

impl fmt::Debug for Manager {
    // Not derived: the config holds the password.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Manager")
            .field("addr", &self.addr)
            .field("connect_timeout", &self.connect_timeout)
            .field("wait_timeout", &self.wait_timeout)
            .finish_non_exhaustive()
    }
}

impl Manager {
    pub(crate) fn new(config: Config, addr: String, handle: Handle, wait_timeout: Duration) -> Self {
        Self {
            config,
            addr,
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
    pub(crate) async fn open_detached(&self) -> Result<Session, ConnectError> {
        let socket = match timeout(self.connect_timeout, TcpStream::connect(&self.addr)).await {
            Ok(socket) => socket.map_err(ConnectError::Io)?,
            Err(_) => return Err(ConnectError::TimedOut),
        };
        socket.set_nodelay(true).map_err(ConnectError::Io)?;
        // The handshake has the config's own bound (15 s).
        let mut conn = TdsClient::connect(self.config.clone(), socket.compat_write())
            .await
            .map_err(ConnectError::Tds)?;
        let spid = match timeout(self.connect_timeout, read_spid(&mut conn)).await {
            Ok(spid) => spid.map_err(ConnectError::Tds)?,
            Err(_) => return Err(ConnectError::TimedOut),
        };
        Ok(Session { conn, spid })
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
}

async fn read_spid(conn: &mut TdsClient<Wire>) -> Result<u16, TdsError> {
    let row = conn.simple_query("select @@spid").await?.into_row().await?;
    row.and_then(|row| row.get::<i16, _>(0))
        .and_then(|spid| u16::try_from(spid).ok())
        .ok_or_else(|| TdsError::Protocol("the server did not report the session id".into()))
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
    type Type = Session;
    type Error = ConnectError;

    async fn create(&self) -> Result<Session, ConnectError> {
        let _creating = Creating::new(&self.creating);
        self.open_detached().await
    }

    async fn recycle(&self, session: &mut Session, metrics: &Metrics) -> RecycleResult<ConnectError> {
        // `last_used` counts from the last checkout, so it can only overstate the idle time: a
        // connection used for a while is checked once more than needed, never once too few.
        if metrics.last_used() < HEALTH_CHECK_AFTER {
            return Ok(());
        }
        // Counted with `create`: the wait for a free connection must not give up on a check that
        // the connect timeout already bounds.
        let _checking = Creating::new(&self.creating);
        let check = async {
            session
                .conn
                .simple_query("select 1")
                .await?
                .into_results()
                .await
                .map(drop)
        };
        match timeout(self.connect_timeout, check).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => Err(RecycleError::Backend(ConnectError::Tds(error))),
            Err(_) => Err(RecycleError::message("the health check timed out")),
        }
    }
}
