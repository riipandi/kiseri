//! The services the Postgres driver takes from an async runtime: spawning a task, sleeping, and
//! opening a socket. The driver holds a runtime as `Arc<dyn Runtime>`, so any runtime can drive
//! it; tokio and smol come with the crate.

use std::fmt;
use std::io;
use std::net::SocketAddr;
use std::path::Path;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use kiseri::driver::BoxFuture;
#[cfg(any(feature = "runtime-tokio", feature = "runtime-smol"))]
use socket2::{SockRef, TcpKeepalive};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_postgres::Config;

#[cfg(feature = "runtime-smol")]
mod smol_runtime;
#[cfg(feature = "runtime-tokio")]
mod tokio_runtime;

#[cfg(feature = "runtime-smol")]
pub use smol_runtime::SmolRuntime;
#[cfg(feature = "runtime-tokio")]
pub use tokio_runtime::TokioRuntime;

/// The async runtime services of the Postgres driver.
///
/// Implement it to run the driver on a runtime other than the ones that ship with the crate
/// (`TokioRuntime` and `SmolRuntime`). A driver holds the value as `Arc<dyn Runtime>`.
///
/// Since v0.1.0.
pub trait Runtime: fmt::Debug + Send + Sync + 'static {
    /// Runs `task` in the background until it ends. The driver spawns each connection's I/O
    /// task and its cleanup tasks (a rollback, a cancel) this way.
    ///
    /// A runtime that cannot run the task may drop it. That is safe: the driver closes a
    /// connection whose cleanup task never ran.
    ///
    /// Since v0.1.0.
    fn spawn(&self, task: BoxFuture<'static, ()>);

    /// A future that completes after `duration`. The driver races it against a connection
    /// attempt and against the wait for a free connection.
    ///
    /// Since v0.1.0.
    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()>;

    /// Connects to `host` (a name or an IP address) on `port`, trying each address the name
    /// resolves to in order. The socket has Nagle's algorithm off, and `options` (keepalive and
    /// the user timeout, from the connection string) are applied to it; a runtime that cannot
    /// apply one may skip it.
    ///
    /// Since v0.1.0.
    fn connect_tcp<'a>(
        &'a self,
        host: &'a str,
        port: u16,
        options: &'a TcpOptions,
    ) -> BoxFuture<'a, io::Result<Socket>>;

    /// Connects to the Unix domain socket at `path` (the socket file itself, not its directory).
    /// Returns [`io::ErrorKind::Unsupported`] where the platform has no Unix sockets.
    ///
    /// Since v0.1.0.
    fn connect_unix<'a>(&'a self, path: &'a Path) -> BoxFuture<'a, io::Result<Socket>>;
}

/// The TCP settings of a connection, read from its connection string, which a [`Runtime`] applies
/// to each socket it opens in [`connect_tcp`](Runtime::connect_tcp).
///
/// The values are those of `tokio-postgres`'s `Config`: `keepalives` (on unless `0`),
/// `keepalives_idle` (2 hours), `keepalives_interval`, `keepalives_retries`, and
/// `tcp_user_timeout`. The interval, the retry count, and the user timeout are `None` when the
/// string does not set them, which leaves the system's own value.
///
/// Since v0.1.0.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct TcpOptions {
    keepalive: bool,
    keepalive_idle: Duration,
    keepalive_interval: Option<Duration>,
    keepalive_retries: Option<u32>,
    user_timeout: Option<Duration>,
}

impl TcpOptions {
    /// Reads the settings `tokio-postgres` parsed from the connection string.
    pub(crate) fn from_config(config: &Config) -> Self {
        Self {
            keepalive: config.get_keepalives(),
            keepalive_idle: config.get_keepalives_idle(),
            keepalive_interval: config.get_keepalives_interval(),
            keepalive_retries: config.get_keepalives_retries(),
            user_timeout: config.get_tcp_user_timeout().copied(),
        }
    }

    /// Whether TCP keepalive is on: the `keepalives` setting, on unless the string says `0`.
    ///
    /// Since v0.1.0.
    pub fn keepalive(&self) -> bool {
        self.keepalive
    }

    /// How long a connection sits idle before the first keepalive probe: `keepalives_idle`, 2
    /// hours by default.
    ///
    /// Since v0.1.0.
    pub fn keepalive_idle(&self) -> Duration {
        self.keepalive_idle
    }

    /// The time between keepalive probes, if `keepalives_interval` set one.
    ///
    /// Since v0.1.0.
    pub fn keepalive_interval(&self) -> Option<Duration> {
        self.keepalive_interval
    }

    /// How many unanswered probes close the connection, if `keepalives_retries` set a number.
    ///
    /// Since v0.1.0.
    pub fn keepalive_retries(&self) -> Option<u32> {
        self.keepalive_retries
    }

    /// How long sent data may stay unacknowledged before the system closes the connection, if
    /// `tcp_user_timeout` set one. Linux and Android only.
    ///
    /// Since v0.1.0.
    pub fn user_timeout(&self) -> Option<Duration> {
        self.user_timeout
    }
}

/// Applies `options` to a connected TCP socket. A setting the platform has no option for is
/// skipped; one the system refuses (a retry count of zero) is the error.
#[cfg(any(feature = "runtime-tokio", feature = "runtime-smol"))]
fn apply_tcp_options(socket: SockRef<'_>, options: &TcpOptions) -> io::Result<()> {
    #[cfg(any(
        target_os = "android",
        target_os = "fuchsia",
        target_os = "linux",
        target_os = "cygwin"
    ))]
    if let Some(timeout) = options.user_timeout {
        socket.set_tcp_user_timeout(Some(timeout))?;
    }
    if options.keepalive {
        let keepalive = TcpKeepalive::new().with_time(options.keepalive_idle);
        socket.set_tcp_keepalive(&with_probe_settings(keepalive, options))?;
    }
    Ok(())
}

/// The keepalive probe interval and retry count, on the platforms where `socket2` sets them.
#[cfg(all(
    any(feature = "runtime-tokio", feature = "runtime-smol"),
    any(
        target_os = "android",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "fuchsia",
        target_os = "illumos",
        target_os = "ios",
        target_os = "linux",
        target_os = "macos",
        target_os = "netbsd",
        target_os = "tvos",
        target_os = "visionos",
        target_os = "watchos",
        target_os = "windows",
        target_os = "cygwin",
    )
))]
fn with_probe_settings(mut keepalive: TcpKeepalive, options: &TcpOptions) -> TcpKeepalive {
    if let Some(interval) = options.keepalive_interval {
        keepalive = keepalive.with_interval(interval);
    }
    if let Some(retries) = options.keepalive_retries {
        keepalive = keepalive.with_retries(retries);
    }
    keepalive
}

#[cfg(all(
    any(feature = "runtime-tokio", feature = "runtime-smol"),
    not(any(
        target_os = "android",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "fuchsia",
        target_os = "illumos",
        target_os = "ios",
        target_os = "linux",
        target_os = "macos",
        target_os = "netbsd",
        target_os = "tvos",
        target_os = "visionos",
        target_os = "watchos",
        target_os = "windows",
        target_os = "cygwin",
    ))
))]
fn with_probe_settings(keepalive: TcpKeepalive, _: &TcpOptions) -> TcpKeepalive {
    keepalive
}

/// The stream of one Postgres connection: a boxed byte stream that speaks tokio's `AsyncRead`
/// and `AsyncWrite`, the traits `tokio-postgres` and the TLS connectors are written against.
///
/// Since v0.1.0.
pub struct Socket {
    stream: Box<dyn Stream>,
    peer: Option<SocketAddr>,
}

trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}

impl<T: AsyncRead + AsyncWrite + Send + Unpin> Stream for T {}

impl Socket {
    /// Wraps `stream`, so a [`Runtime`] can hand back whatever stream type its own runtime has.
    ///
    /// Since v0.1.0.
    pub fn new(stream: impl AsyncRead + AsyncWrite + Send + Unpin + 'static) -> Self {
        Self {
            stream: Box::new(stream),
            peer: None,
        }
    }

    /// Records the address the socket connected to, which a TCP [`Runtime`] should do. The driver
    /// sends a later cancel request to this address, not to a fresh lookup of the host name that
    /// might name another server.
    ///
    /// Since v0.1.0.
    #[must_use]
    pub fn with_peer_addr(mut self, peer: SocketAddr) -> Self {
        self.peer = Some(peer);
        self
    }

    /// The address recorded by [`with_peer_addr`](Self::with_peer_addr).
    ///
    /// Since v0.1.0.
    pub fn peer_addr(&self) -> Option<SocketAddr> {
        self.peer
    }
}

impl fmt::Debug for Socket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Socket")
    }
}

impl AsyncRead for Socket {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut *self.stream).poll_read(cx, buf)
    }
}

impl AsyncWrite for Socket {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut *self.stream).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut *self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut *self.stream).poll_shutdown(cx)
    }
}

/// The error of a name that resolved to no address.
#[cfg(any(feature = "runtime-tokio", feature = "runtime-smol"))]
fn no_address() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "could not resolve any addresses")
}

/// The error of a platform without Unix domain sockets.
#[cfg(any(feature = "runtime-tokio", feature = "runtime-smol"))]
#[cfg(not(unix))]
fn no_unix_sockets() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "Unix domain sockets are not supported on this platform",
    )
}

/// One set of checks every runtime must pass, run by each runtime's own tests inside its executor.
#[cfg(all(test, any(feature = "runtime-tokio", feature = "runtime-smol")))]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use tokio_postgres::Config;

    use super::{Runtime, TcpOptions};

    /// Serves one connection: echoes eight bytes back.
    fn echo_once(mut read: impl Read + Write + Send + 'static) {
        std::thread::spawn(move || {
            let mut word = [0; 8];
            read.read_exact(&mut word).unwrap();
            read.write_all(&word).unwrap();
        });
    }

    fn options(settings: &str) -> TcpOptions {
        TcpOptions::from_config(&settings.parse::<Config>().unwrap())
    }

    #[test]
    fn tcp_options_come_from_the_connection_string() {
        let set = options(
            "host=hogwarts.example.com keepalives_idle=45 keepalives_interval=7 keepalives_retries=4 tcp_user_timeout=2500",
        );
        assert!(set.keepalive());
        assert_eq!(set.keepalive_idle(), Duration::from_secs(45));
        assert_eq!(set.keepalive_interval(), Some(Duration::from_secs(7)));
        assert_eq!(set.keepalive_retries(), Some(4));
        assert_eq!(set.user_timeout(), Some(Duration::from_millis(2500)));

        let off = options("postgres://hermione@hogwarts.example.com/db?keepalives=0");
        assert!(!off.keepalive());

        let unset = options("host=hogwarts.example.com");
        assert!(unset.keepalive());
        assert_eq!(unset.keepalive_idle(), Duration::from_secs(2 * 60 * 60));
        assert_eq!(unset.keepalive_interval(), None);
        assert_eq!(unset.keepalive_retries(), None);
        assert_eq!(unset.user_timeout(), None);
    }

    /// Applies `settings` to a connected socket and reads the values back through `socket2`.
    #[test]
    fn the_options_reach_the_socket() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let stream = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let set = options(
            "host=hogwarts.example.com keepalives_idle=45 keepalives_interval=7 keepalives_retries=4 tcp_user_timeout=2500",
        );
        super::apply_tcp_options(socket2::SockRef::from(&stream), &set).unwrap();
        let socket = socket2::SockRef::from(&stream);
        assert!(socket.keepalive().unwrap());
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        assert_eq!(socket.tcp_keepalive_time().unwrap(), Duration::from_secs(45));
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            assert_eq!(socket.tcp_keepalive_interval().unwrap(), Duration::from_secs(7));
            assert_eq!(socket.tcp_keepalive_retries().unwrap(), 4);
        }
        #[cfg(target_os = "linux")]
        assert_eq!(socket.tcp_user_timeout().unwrap(), Some(Duration::from_millis(2500)));
    }

    #[test]
    fn keepalives_off_leaves_the_socket_alone() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let stream = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        super::apply_tcp_options(
            socket2::SockRef::from(&stream),
            &options("host=hogwarts.example.com keepalives=0"),
        )
        .unwrap();
        assert!(!socket2::SockRef::from(&stream).keepalive().unwrap());
    }

    pub(super) async fn exercise(runtime: &dyn Runtime, name: &str) {
        // tcp
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || echo_once(listener.accept().unwrap().0));
        let options = TcpOptions::from_config(&Config::new());
        let mut socket = runtime.connect_tcp("127.0.0.1", port, &options).await.unwrap();
        assert_eq!(socket.peer_addr().map(|peer| peer.port()), Some(port));
        socket.write_all(b"Hogwarts").await.unwrap();
        let mut word = [0; 8];
        socket.read_exact(&mut word).await.unwrap();
        assert_eq!(&word, b"Hogwarts");
        socket.shutdown().await.unwrap();

        // a refused connection is an error, not a hang
        let closed = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let closed_port = closed.local_addr().unwrap().port();
        drop(closed);
        assert!(runtime.connect_tcp("127.0.0.1", closed_port, &options).await.is_err());

        // unix
        #[cfg(unix)]
        {
            let path = std::env::temp_dir().join(format!("kiseri-rt-{name}-{}.sock", std::process::id()));
            let _ = std::fs::remove_file(&path);
            let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
            std::thread::spawn(move || echo_once(listener.accept().unwrap().0));
            let mut socket = runtime.connect_unix(&path).await.unwrap();
            socket.write_all(b"Gryffind").await.unwrap();
            socket.read_exact(&mut word).await.unwrap();
            assert_eq!(&word, b"Gryffind");
            let _ = std::fs::remove_file(&path);
        }

        // spawn
        let (sender, receiver) = tokio::sync::oneshot::channel();
        runtime.spawn(Box::pin(async move {
            let _ = sender.send("Nox");
        }));
        assert_eq!(receiver.await.unwrap(), "Nox");

        // sleep
        let started = Instant::now();
        runtime.sleep(Duration::from_millis(50)).await;
        assert!(started.elapsed() >= Duration::from_millis(50));
    }
}
