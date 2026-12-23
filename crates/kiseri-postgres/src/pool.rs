//! The pool's connection manager: it opens each connection through a [`Runtime`], so the pool
//! needs no runtime of its own.

use std::collections::hash_map::RandomState;
use std::error::Error as StdError;
use std::fmt;
use std::future::{Future, poll_fn};
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::ops::{Deref, DerefMut};
use std::path::PathBuf;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(feature = "tls")]
use std::sync::{Mutex, PoisonError};
use std::task::Poll;
use std::time::Duration;

use deadpool::managed::{self, Metrics, RecycleError, RecycleResult};
use tokio_postgres::config::{Host, LoadBalanceHosts, TargetSessionAttrs};
#[cfg(feature = "tls")]
use tokio_postgres::tls::MakeTlsConnect;
use tokio_postgres::tls::{NoTls, TlsConnect};
use tokio_postgres::{CancelToken, Client as PgClient, Config, Error as PgError, SimpleQueryMessage, Statement};

use kiseri::driver::BoxFuture;

use crate::runtime::{Runtime, Socket, TcpOptions};
use crate::statement_cache::{Cache, NewTexts};

/// How long a connection sits idle before the next checkout checks it, unless the builder says
/// otherwise.
pub(crate) const DEFAULT_HEALTH_CHECK_AFTER: Duration = Duration::from_secs(30);

/// How many prepared statements a connection keeps unless the builder says otherwise.
pub(crate) const DEFAULT_STATEMENT_CACHE_SIZE: usize = 100;

/// A pool of Postgres connections opened through a [`Manager`].
pub(crate) type Pool = managed::Pool<Manager>;

/// A connection checked out of a [`Pool`].
pub(crate) type Client = managed::Object<Manager>;

/// Why a connection could not be opened.
#[derive(Debug)]
pub(crate) enum ConnectError {
    /// The server, or the Postgres protocol, refused or failed.
    Postgres(PgError),
    /// The socket could not be opened.
    Io(io::Error),
    /// The connection settings cannot name a server.
    Config(String),
    /// The TLS connector could not be set up for the server's name.
    #[cfg(feature = "tls")]
    Tls(Box<dyn StdError + Send + Sync>),
    /// Opening the connection took longer than the connect timeout.
    TimedOut,
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Postgres(error) => write!(f, "cannot connect: {error}"),
            Self::Io(error) => write!(f, "cannot connect: {error}"),
            Self::Config(message) => write!(f, "invalid connection settings: {message}"),
            #[cfg(feature = "tls")]
            Self::Tls(error) => write!(f, "cannot set up TLS: {error}"),
            Self::TimedOut => f.write_str("connecting timed out"),
        }
    }
}

impl StdError for ConnectError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Postgres(error) => Some(error),
            Self::Io(error) => Some(error),
            #[cfg(feature = "tls")]
            Self::Tls(error) => Some(&**error),
            Self::Config(_) | Self::TimedOut => None,
        }
    }
}

/// How a connection is secured: the TLS connector, or none. It is the one place the `Socket` and
/// the connector's own types meet, so the manager holds it without being generic.
pub(crate) trait Connect: Send + Sync {
    /// Logs in over `socket`. The second value runs the connection's I/O until the server hangs
    /// up or the client is dropped.
    fn connect<'a>(
        &'a self,
        config: &'a Config,
        server_name: &'a str,
        socket: Socket,
    ) -> BoxFuture<'a, Result<(PgClient, BoxFuture<'static, ()>), ConnectError>>;

    /// Sends a cancel request over `socket`, secured the way `connect` secures a connection.
    fn cancel<'a>(
        &'a self,
        token: CancelToken,
        server_name: &'a str,
        socket: Socket,
    ) -> BoxFuture<'a, Result<(), ConnectError>>;
}

async fn connect_with<T>(
    config: &Config,
    socket: Socket,
    tls: T,
) -> Result<(PgClient, BoxFuture<'static, ()>), ConnectError>
where
    T: TlsConnect<Socket> + Send,
    T::Stream: Send + 'static,
    T::Future: Send,
{
    let (client, connection) = config.connect_raw(socket, tls).await.map_err(ConnectError::Postgres)?;
    // Nobody waits on the connection: the next query on the client reports what went wrong.
    Ok((
        client,
        Box::pin(async move {
            let _ = connection.await;
        }),
    ))
}

/// No TLS: a server that insists on it (`sslmode=require`) is refused, never spoken to in the clear.
pub(crate) struct Plain;

impl Connect for Plain {
    fn connect<'a>(
        &'a self,
        config: &'a Config,
        _: &'a str,
        socket: Socket,
    ) -> BoxFuture<'a, Result<(PgClient, BoxFuture<'static, ()>), ConnectError>> {
        Box::pin(connect_with(config, socket, NoTls))
    }

    fn cancel<'a>(&'a self, token: CancelToken, _: &'a str, socket: Socket) -> BoxFuture<'a, Result<(), ConnectError>> {
        Box::pin(async move {
            token
                .cancel_query_raw(socket, NoTls)
                .await
                .map_err(ConnectError::Postgres)
        })
    }
}

/// The caller's connector. `make_tls_connect` takes `&mut self`, so it sits behind a lock held
/// only for that call.
#[cfg(feature = "tls")]
pub(crate) struct Tls<C>(pub(crate) Mutex<C>);

#[cfg(feature = "tls")]
impl<C> Tls<C>
where
    C: MakeTlsConnect<Socket>,
{
    fn make(&self, server_name: &str) -> Result<C::TlsConnect, ConnectError> {
        let mut connector = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        connector
            .make_tls_connect(server_name)
            .map_err(|error| ConnectError::Tls(error.into()))
    }
}

#[cfg(feature = "tls")]
impl<C> Connect for Tls<C>
where
    C: MakeTlsConnect<Socket> + Send,
    C::Stream: Send + 'static,
    C::TlsConnect: Send + 'static,
    <C::TlsConnect as TlsConnect<Socket>>::Future: Send,
{
    fn connect<'a>(
        &'a self,
        config: &'a Config,
        server_name: &'a str,
        socket: Socket,
    ) -> BoxFuture<'a, Result<(PgClient, BoxFuture<'static, ()>), ConnectError>> {
        let tls = self.make(server_name);
        Box::pin(async move { connect_with(config, socket, tls?).await })
    }

    fn cancel<'a>(
        &'a self,
        token: CancelToken,
        server_name: &'a str,
        socket: Socket,
    ) -> BoxFuture<'a, Result<(), ConnectError>> {
        let tls = self.make(server_name);
        Box::pin(async move {
            token
                .cancel_query_raw(socket, tls?)
                .await
                .map_err(ConnectError::Postgres)
        })
    }
}

/// Where a connection goes: the address to open and the port.
#[derive(Clone, Debug)]
pub(crate) struct Target {
    address: Address,
    port: u16,
    /// The host name the TLS connector verifies the server's certificate against: the `host` of
    /// the settings, even when `hostaddr` gives the IP to dial.
    server_name: String,
}

#[derive(Clone, Debug)]
enum Address {
    /// A host name or an IP address.
    Tcp(String),
    /// The directory that holds the server's socket file.
    #[cfg(unix)]
    Unix(PathBuf),
}

/// A pooled connection: the client, where it connected (which a cancel request needs), and the
/// statements prepared on it.
pub(crate) struct PooledClient {
    client: PgClient,
    pub(crate) target: Target,
    statements: Statements,
}

/// The statements prepared on one connection.
pub(crate) struct Statements {
    cache: Cache<Statement>,
    /// Behind a transaction pooler, the statements that need another text (see [`NewTexts`]).
    new_texts: Option<Arc<NewTexts>>,
}

impl Statements {
    /// The statement for `sql`, prepared on `client` on the first call and kept for the next ones,
    /// up to the cache's size.
    pub(crate) async fn prepare(&self, client: &PgClient, sql: &str) -> Result<Statement, PgError> {
        if let Some(statement) = self.cache.get(sql) {
            return Ok(statement);
        }
        let new_text = self.new_texts.as_ref().and_then(|texts| texts.get(sql));
        let statement = client.prepare(new_text.as_deref().unwrap_or(sql)).await?;
        self.cache.insert(sql, statement.clone());
        Ok(statement)
    }

    /// Forgets the statement for `sql`, whose result the schema has changed under it. The next
    /// `prepare` makes one that fits.
    pub(crate) fn outdated(&self, sql: &str) {
        self.cache.remove(sql);
        if let Some(texts) = &self.new_texts {
            texts.renew(sql);
        }
    }

    pub(crate) fn behind_a_pooler(&self) -> bool {
        self.new_texts.is_some()
    }
}

impl PooledClient {
    /// The statement for `sql`, prepared on the first call and kept for the next ones, up to the
    /// cache's size.
    pub(crate) async fn prepare_cached(&self, sql: &str) -> Result<Statement, PgError> {
        self.statements.prepare(&self.client, sql).await
    }

    /// The raw client and its statements as two borrows, so a `Transaction` can hold the client while
    /// a failed bind still evicts its statement.
    pub(crate) fn split(&mut self) -> (&mut PgClient, &Statements) {
        (&mut self.client, &self.statements)
    }

    pub(crate) fn statements(&self) -> &Statements {
        &self.statements
    }

    /// Drops every cached statement, after a change to the schema.
    pub(crate) fn forget_statements(&self) {
        self.statements.cache.clear();
    }
}

impl fmt::Debug for PooledClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PooledClient")
            .field("target", &self.target)
            .field("closed", &self.client.is_closed())
            .finish()
    }
}

impl Deref for PooledClient {
    type Target = PgClient;

    fn deref(&self) -> &PgClient {
        &self.client
    }
}

impl DerefMut for PooledClient {
    fn deref_mut(&mut self) -> &mut PgClient {
        &mut self.client
    }
}

/// Opens, checks, and closes the pool's connections.
///
/// A connection that is not closed is "recycled" before it is handed out: when it has sat idle for
/// `health_check_after`, an empty query proves the link still answers; a younger one is only
/// checked for being open.
pub(crate) struct Manager {
    config: Config,
    runtime: Arc<dyn Runtime>,
    tcp: TcpOptions,
    tls: Box<dyn Connect>,
    connect_timeout: Option<Duration>,
    wait_timeout: Option<Duration>,
    statement_cache_size: usize,
    health_check_after: Option<Duration>,
    /// Set when the server is a transaction pooler: the texts its connections share.
    new_texts: Option<Arc<NewTexts>>,
    /// How many `create` calls and health checks are running, so a waiter's timer does not cut a
    /// connection short.
    creating: AtomicUsize,
}

impl fmt::Debug for Manager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Manager")
            .field("config", &self.config)
            .field("runtime", &self.runtime)
            .field("connect_timeout", &self.connect_timeout)
            .field("wait_timeout", &self.wait_timeout)
            .field("statement_cache_size", &self.statement_cache_size)
            .field("health_check_after", &self.health_check_after)
            .field("transaction_pooler", &self.is_transaction_pooler())
            .finish_non_exhaustive()
    }
}

impl Manager {
    /// A manager for the servers `config` names, without TLS, no connect timeout, and no limit on
    /// the wait for a free connection.
    pub(crate) fn new(config: Config, runtime: Arc<dyn Runtime>) -> Self {
        Self {
            tcp: TcpOptions::from_config(&config),
            config,
            runtime,
            tls: Box::new(Plain),
            connect_timeout: None,
            wait_timeout: None,
            statement_cache_size: DEFAULT_STATEMENT_CACHE_SIZE,
            health_check_after: None,
            new_texts: None,
            creating: AtomicUsize::new(0),
        }
    }

    /// The longest one attempt to open a connection to one host takes, name lookup, TLS, and
    /// login included. The `connect_timeout` of the settings applies too; the shorter one wins.
    #[must_use]
    pub(crate) fn connect_timeout(mut self, timeout: Option<Duration>) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// The longest [`PostgresDriver`](crate::PostgresDriver) waits for a free connection when the
    /// pool is full, before it reports [`Error::ConnectionBusy`](kiseri::Error::ConnectionBusy).
    #[must_use]
    pub(crate) fn wait_timeout(mut self, timeout: Option<Duration>) -> Self {
        self.wait_timeout = timeout;
        self
    }

    /// How long a connection sits idle before the next checkout sends it a query to prove the link
    /// still answers; `None` never checks.
    #[must_use]
    pub(crate) fn health_check_after(mut self, after: Option<Duration>) -> Self {
        self.health_check_after = after;
        self
    }

    /// How many prepared statements each connection keeps; `0` prepares on every run.
    #[must_use]
    pub(crate) fn statement_cache_size(mut self, size: usize) -> Self {
        self.statement_cache_size = size;
        self
    }

    /// The server is a pooler that hands a server connection to another client after each
    /// transaction, so nothing the driver learns about the server process may be kept.
    #[must_use]
    pub(crate) fn transaction_pooler(mut self, enabled: bool) -> Self {
        self.new_texts = enabled.then(Arc::default);
        self
    }

    pub(crate) fn is_transaction_pooler(&self) -> bool {
        self.new_texts.is_some()
    }

    /// Negotiates TLS with `connector` on every connection and cancel request.
    #[cfg(feature = "tls")]
    #[must_use]
    pub(crate) fn connector(mut self, connector: Box<dyn Connect>) -> Self {
        self.tls = connector;
        self
    }

    pub(crate) fn runtime(&self) -> &Arc<dyn Runtime> {
        &self.runtime
    }

    fn connect_limit(&self) -> Option<Duration> {
        let own = self.config.get_connect_timeout().copied();
        match (self.connect_timeout, own) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    async fn open(&self, target: &Target) -> io::Result<Socket> {
        match &target.address {
            Address::Tcp(host) => self.runtime.connect_tcp(host, target.port, &self.tcp).await,
            #[cfg(unix)]
            Address::Unix(dir) => {
                let socket = dir.join(format!(".s.PGSQL.{}", target.port));
                self.runtime.connect_unix(&socket).await
            }
        }
    }

    /// Sends a cancel request for a connection opened to `target`, over a new connection.
    pub(crate) async fn cancel(&self, target: &Target, token: CancelToken) -> Result<(), ConnectError> {
        let request = async {
            let socket = self.open(target).await.map_err(ConnectError::Io)?;
            self.tls.cancel(token, &target.server_name, socket).await
        };
        with_timeout(&*self.runtime, self.connect_limit(), request)
            .await
            .unwrap_or(Err(ConnectError::TimedOut))
    }

    /// Opens the client and returns the target with the address that answered: a cancel request
    /// must reach the server this connection is on, and a name may resolve to several.
    async fn open_client(&self, mut target: Target) -> Result<(PgClient, Target), ConnectError> {
        let socket = self.open(&target).await.map_err(ConnectError::Io)?;
        if let (Address::Tcp(host), Some(peer)) = (&mut target.address, socket.peer_addr()) {
            *host = peer.ip().to_string();
        }
        let (client, connection) = self.tls.connect(&self.config, &target.server_name, socket).await?;
        self.runtime.spawn(connection);
        self.check_session(&client).await?;
        Ok((client, target))
    }

    /// The `target_session_attrs` check, in the way `tokio-postgres` does it.
    async fn check_session(&self, client: &PgClient) -> Result<(), ConnectError> {
        let wanted = self.config.get_target_session_attrs();
        if wanted == TargetSessionAttrs::Any {
            return Ok(());
        }
        let messages = client
            .simple_query("SHOW transaction_read_only")
            .await
            .map_err(ConnectError::Postgres)?;
        let read_only = messages.iter().find_map(|message| match message {
            SimpleQueryMessage::Row(row) => row.get(0),
            _ => None,
        });
        let refusal = match (read_only, wanted) {
            (Some("on"), TargetSessionAttrs::ReadWrite) => "database does not allow writes",
            (Some("off"), TargetSessionAttrs::ReadOnly) => "database is not read only",
            _ => return Ok(()),
        };
        Err(ConnectError::Io(io::Error::new(io::ErrorKind::PermissionDenied, refusal)))
    }

    async fn attempt(&self, target: Target) -> Result<PooledClient, ConnectError> {
        match with_timeout(&*self.runtime, self.connect_limit(), self.open_client(target)).await {
            Some(opened) => opened.map(|(client, target)| PooledClient {
                client,
                target,
                statements: Statements {
                    cache: Cache::new(self.statement_cache_size),
                    new_texts: self.new_texts.clone(),
                },
            }),
            None => Err(ConnectError::TimedOut),
        }
    }

    /// The servers to try, in the order to try them.
    fn targets(&self) -> Result<Vec<Target>, ConnectError> {
        let (hosts, addrs, ports) = (self.config.get_hosts(), self.config.get_hostaddrs(), self.config.get_ports());
        if hosts.is_empty() && addrs.is_empty() {
            return Err(ConnectError::Config("both host and hostaddr are missing".to_owned()));
        }
        if !hosts.is_empty() && !addrs.is_empty() && hosts.len() != addrs.len() {
            return Err(ConnectError::Config(format!(
                "number of hosts ({}) is different from number of hostaddrs ({})",
                hosts.len(),
                addrs.len()
            )));
        }
        let count = hosts.len().max(addrs.len());
        if ports.len() > 1 && ports.len() != count {
            return Err(ConnectError::Config("invalid number of ports".to_owned()));
        }
        let mut order: Vec<usize> = (0..count).collect();
        if self.config.get_load_balance_hosts() == LoadBalanceHosts::Random {
            shuffle(&mut order);
        }
        Ok(order
            .into_iter()
            .map(|i| {
                let host = hosts.get(i);
                let server_name = match (host, addrs.get(i)) {
                    (Some(Host::Tcp(name)), _) => name.clone(),
                    (None, Some(ip)) => ip.to_string(),
                    _ => String::new(),
                };
                let address = match (addrs.get(i), host) {
                    (Some(ip), _) => Address::Tcp(ip.to_string()),
                    (None, Some(Host::Tcp(name))) => Address::Tcp(name.clone()),
                    #[cfg(unix)]
                    (None, Some(Host::Unix(dir))) => Address::Unix(dir.clone()),
                    // `count` came from the longer of the two lists, so one of them has index `i`.
                    (None, None) => Address::Tcp(String::new()),
                };
                Target {
                    address,
                    server_name,
                    port: ports.get(i).or_else(|| ports.first()).copied().unwrap_or(5432),
                }
            })
            .collect())
    }

    /// Takes a connection from `pool`, waiting at most the wait timeout for one to be free.
    pub(crate) async fn checkout(pool: &Pool) -> Result<Client, kiseri::Error> {
        let manager = pool.manager();
        let Some(limit) = manager.wait_timeout else {
            return pool.get().await.map_err(crate::error::map_pool_error);
        };
        let mut get = pin!(pool.get());
        let mut timer = manager.runtime.sleep(limit);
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
                timer = manager.runtime.sleep(limit);
                // The new timer is polled on the next round, so a zero limit cannot spin here.
                cx.waker().wake_by_ref();
            }
            Poll::Pending
        })
        .await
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
    type Type = PooledClient;
    type Error = ConnectError;

    async fn create(&self) -> Result<PooledClient, ConnectError> {
        let _creating = Creating::new(&self.creating);
        let mut last = None;
        for target in self.targets()? {
            match self.attempt(target).await {
                Ok(client) => return Ok(client),
                Err(error) => last = Some(error),
            }
        }
        Err(last.unwrap_or(ConnectError::Config("no server to connect to".to_owned())))
    }

    async fn recycle(&self, client: &mut PooledClient, metrics: &Metrics) -> RecycleResult<ConnectError> {
        if client.is_closed() {
            return Err(RecycleError::message("connection closed"));
        }
        // `last_used` counts from the last checkout, so it can only overstate the idle time: a
        // connection used for a while is checked once more than needed, never once too few.
        if !self
            .health_check_after
            .is_some_and(|after| metrics.last_used() >= after)
        {
            return Ok(());
        }
        // Counted with `create`: the wait for a free connection must not give up on a check that
        // the connect timeout already bounds.
        let _checking = Creating::new(&self.creating);
        match with_timeout(&*self.runtime, self.connect_limit(), client.simple_query("")).await {
            Some(Ok(_)) => Ok(()),
            Some(Err(error)) => Err(RecycleError::Backend(ConnectError::Postgres(error))),
            None => Err(RecycleError::message("the health check timed out")),
        }
    }
}

/// Runs `future` for at most `limit` (forever when `None`), timed by the runtime's `sleep`.
/// `None` means the time ran out and the future was dropped.
pub(crate) async fn with_timeout<T>(
    runtime: &dyn Runtime,
    limit: Option<Duration>,
    future: impl Future<Output = T>,
) -> Option<T> {
    let Some(limit) = limit else {
        return Some(future.await);
    };
    let mut future = pin!(future);
    let mut timer = runtime.sleep(limit);
    poll_fn(|cx| {
        if let Poll::Ready(output) = future.as_mut().poll(cx) {
            return Poll::Ready(Some(output));
        }
        match timer.as_mut().poll(cx) {
            Poll::Ready(()) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    })
    .await
}

/// A random order for `load_balance_hosts=random`, from the hasher keys the standard library
/// seeds from the operating system, so no random-number crate is needed.
fn shuffle(order: &mut [usize]) {
    for i in (1..order.len()).rev() {
        let pick = RandomState::new().build_hasher().finish() % (i as u64 + 1);
        order.swap(i, pick as usize);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kiseri::driver::BoxFuture;

    #[test]
    fn a_shuffle_keeps_every_index() {
        let mut order: Vec<usize> = (0..16).collect();
        shuffle(&mut order);
        order.sort_unstable();
        assert_eq!(order, (0..16).collect::<Vec<_>>());
    }

    /// A runtime whose timers all fire at once (`quick`) or never, and that opens no socket.
    #[derive(Debug)]
    struct Stub {
        quick: bool,
    }

    impl Runtime for Stub {
        fn spawn(&self, _: BoxFuture<'static, ()>) {}
        fn sleep(&self, _: Duration) -> BoxFuture<'static, ()> {
            if self.quick {
                Box::pin(std::future::ready(()))
            } else {
                Box::pin(std::future::pending())
            }
        }
        fn connect_tcp<'a>(&'a self, _: &'a str, _: u16, _: &'a TcpOptions) -> BoxFuture<'a, io::Result<Socket>> {
            Box::pin(std::future::pending())
        }
        fn connect_unix<'a>(&'a self, _: &'a std::path::Path) -> BoxFuture<'a, io::Result<Socket>> {
            Box::pin(std::future::pending())
        }
    }

    fn manager(url: &str) -> Manager {
        Manager::new(url.parse().unwrap(), Arc::new(Stub { quick: false }))
    }

    /// Polls `future` once with a waker that does nothing.
    fn poll_once<T>(future: impl Future<Output = T>) -> Poll<T> {
        use std::task::{Context, Waker};
        pin!(future).as_mut().poll(&mut Context::from_waker(Waker::noop()))
    }

    #[test]
    fn hosts_and_ports_pair_up_by_position() {
        let targets = manager("postgres://hermione@hogwarts.example.com:5433,diagon.example.com/db")
            .targets()
            .unwrap();
        let shown: Vec<_> = targets
            .iter()
            .map(|target| match &target.address {
                Address::Tcp(host) => (target.port, host.as_str()),
                #[cfg(unix)]
                Address::Unix(_) => unreachable!("both are names"),
            })
            .collect();
        assert_eq!(shown, [(5433, "hogwarts.example.com"), (5432, "diagon.example.com")]);
    }

    #[test]
    fn a_host_address_connects_by_ip() {
        let targets = manager("host=hogwarts.example.com hostaddr=127.0.0.1 user=harry")
            .targets()
            .unwrap();
        assert!(matches!(&targets[0].address, Address::Tcp(ip) if ip == "127.0.0.1"));
        assert_eq!(targets[0].port, 5432);
    }

    #[cfg(unix)]
    #[test]
    fn a_socket_directory_is_a_unix_target() {
        let targets = manager("host=/var/run/postgresql user=harry").targets().unwrap();
        assert!(
            matches!(&targets[0].address, Address::Unix(dir) if dir == std::path::Path::new("/var/run/postgresql"))
        );
    }

    #[test]
    fn settings_that_name_no_server_are_refused() {
        let message = |url: &str| match manager(url).targets() {
            Err(ConnectError::Config(message)) => message,
            other => panic!("{other:?}"),
        };
        assert!(message("user=harry").contains("missing"));
        assert!(message("host=a,b hostaddr=127.0.0.1 user=harry").contains("different"));
        assert!(message("host=a,b,c port=1,2 user=harry").contains("ports"));
    }

    #[test]
    fn the_shorter_connect_timeout_wins() {
        let manager = manager("host=localhost connect_timeout=2").connect_timeout(Some(Duration::from_secs(5)));
        assert_eq!(manager.connect_limit(), Some(Duration::from_secs(2)));
        let manager = manager.connect_timeout(Some(Duration::from_secs(1)));
        assert_eq!(manager.connect_limit(), Some(Duration::from_secs(1)));
        assert_eq!(self::manager("host=localhost").connect_limit(), None);
    }

    #[test]
    fn a_timeout_cuts_off_a_future_that_never_ends() {
        let hung = || std::future::pending::<()>();
        assert!(matches!(
            poll_once(with_timeout(&Stub { quick: true }, Some(Duration::from_secs(1)), hung())),
            Poll::Ready(None)
        ));
        assert!(poll_once(with_timeout(&Stub { quick: false }, Some(Duration::from_secs(1)), hung())).is_pending());
        // A future that is ready wins over a timer that is ready too, and no limit passes it through.
        assert!(matches!(
            poll_once(with_timeout(&Stub { quick: true }, Some(Duration::from_secs(1)), async { 7 })),
            Poll::Ready(Some(7))
        ));
        assert!(matches!(
            poll_once(with_timeout(&Stub { quick: false }, None, async { 7 })),
            Poll::Ready(Some(7))
        ));
    }
}
