//! The tokio implementation of [`Runtime`](super::Runtime).

use std::io;
use std::path::Path;
use std::time::Duration;

use kiseri::driver::BoxFuture;
use socket2::SockRef;
use tokio::net::{TcpSocket, TcpStream, lookup_host};
use tokio::runtime::Handle;

use super::{Runtime, Socket, TcpOptions, apply_tcp_options, no_address};

/// Runs the driver on tokio.
///
/// It spawns on the tokio runtime that was current when it was built, so a connection dropped
/// outside the runtime (from another thread, or after the runtime's own task ended) still gets
/// its cleanup task. Built outside a runtime it spawns on whichever runtime is current when a
/// task starts, and drops the task when there is none. The futures it returns must be polled
/// inside a tokio runtime (they use its timer and sockets).
///
/// Since v0.1.0.
#[derive(Clone, Debug)]
pub struct TokioRuntime {
    handle: Option<Handle>,
}

impl TokioRuntime {
    /// Captures the tokio runtime that is current, if any.
    ///
    /// Since v0.1.0.
    pub fn new() -> Self {
        Self {
            handle: Handle::try_current().ok(),
        }
    }

    /// Spawns on the runtime behind `handle`.
    ///
    /// Since v0.1.0.
    pub fn from_handle(handle: Handle) -> Self {
        Self { handle: Some(handle) }
    }
}

impl Default for TokioRuntime {
    fn default() -> Self {
        Self::new()
    }
}

async fn connect_addr(addr: std::net::SocketAddr, options: &TcpOptions) -> io::Result<TcpStream> {
    let socket = if addr.is_ipv4() {
        TcpSocket::new_v4()?
    } else {
        TcpSocket::new_v6()?
    };
    let stream = socket.connect(addr).await?;
    stream.set_nodelay(true)?;
    apply_tcp_options(SockRef::from(&stream), options)?;
    Ok(stream)
}

impl Runtime for TokioRuntime {
    fn spawn(&self, task: BoxFuture<'static, ()>) {
        match self.handle.clone().or_else(|| Handle::try_current().ok()) {
            Some(handle) => {
                handle.spawn(task);
            }
            None => drop(task),
        }
    }

    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()> {
        // The timer is created on the first poll, so building the future needs no runtime.
        Box::pin(async move { tokio::time::sleep(duration).await })
    }

    fn connect_tcp<'a>(
        &'a self,
        host: &'a str,
        port: u16,
        options: &'a TcpOptions,
    ) -> BoxFuture<'a, io::Result<Socket>> {
        Box::pin(async move {
            let mut last = None;
            for addr in lookup_host((host, port)).await? {
                match connect_addr(addr, options).await {
                    Ok(stream) => return Ok(Socket::new(stream).with_peer_addr(addr)),
                    Err(error) => last = Some(error),
                }
            }
            Err(last.unwrap_or_else(no_address))
        })
    }

    #[cfg(unix)]
    fn connect_unix<'a>(&'a self, path: &'a Path) -> BoxFuture<'a, io::Result<Socket>> {
        Box::pin(async move { Ok(Socket::new(tokio::net::UnixStream::connect(path).await?)) })
    }

    #[cfg(not(unix))]
    fn connect_unix<'a>(&'a self, _path: &'a Path) -> BoxFuture<'a, io::Result<Socket>> {
        Box::pin(std::future::ready(Err(super::no_unix_sockets())))
    }
}

#[cfg(test)]
mod tests {
    use super::TokioRuntime;

    #[tokio::test]
    async fn runs_on_tokio() {
        super::super::tests::exercise(&TokioRuntime::new(), "tokio").await;
    }

    #[test]
    fn built_outside_a_runtime_drops_a_task_it_cannot_run() {
        let runtime = TokioRuntime::new();
        let (sender, receiver) = std::sync::mpsc::channel::<()>();
        // The sender goes with the dropped task, so `recv` returns an error instead of waiting.
        super::Runtime::spawn(&runtime, Box::pin(async move { drop(sender) }));
        assert!(receiver.recv().is_err());
    }
}
