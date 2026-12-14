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
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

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
    /// resolves to in order. The socket has Nagle's algorithm off.
    ///
    /// Since v0.1.0.
    fn connect_tcp<'a>(&'a self, host: &'a str, port: u16) -> BoxFuture<'a, io::Result<Socket>>;

    /// Connects to the Unix domain socket at `path` (the socket file itself, not its directory).
    /// Returns [`io::ErrorKind::Unsupported`] where the platform has no Unix sockets.
    ///
    /// Since v0.1.0.
    fn connect_unix<'a>(&'a self, path: &'a Path) -> BoxFuture<'a, io::Result<Socket>>;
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

    use super::Runtime;

    /// Serves one connection: echoes eight bytes back.
    fn echo_once(mut read: impl Read + Write + Send + 'static) {
        std::thread::spawn(move || {
            let mut word = [0; 8];
            read.read_exact(&mut word).unwrap();
            read.write_all(&word).unwrap();
        });
    }

    pub(super) async fn exercise(runtime: &dyn Runtime, name: &str) {
        // tcp
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || echo_once(listener.accept().unwrap().0));
        let mut socket = runtime.connect_tcp("127.0.0.1", port).await.unwrap();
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
        assert!(runtime.connect_tcp("127.0.0.1", closed_port).await.is_err());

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
