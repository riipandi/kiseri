//! The smol implementation of [`Runtime`](super::Runtime), on `async-io` and `async-net`.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::path::Path;
use std::pin::Pin;
use std::task::{Context, Poll, ready};
use std::time::Duration;

use async_io::{Async, Timer};
use kiseri::driver::BoxFuture;
use socket2::SockRef;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

use super::{Runtime, Socket, TcpOptions, apply_tcp_options, no_address};

/// Runs the driver on `async-io`, the reactor behind smol, with no executor of the caller's.
///
/// Each spawned task gets a thread of its own that drives it with `async_io::block_on`: one for
/// each pooled connection's I/O task, plus one while a cleanup task runs. That needs no
/// executor crate and no setup. A caller who wants tasks on their own executor implements
/// [`Runtime`] with that executor's `spawn`.
///
/// Name resolution runs on the thread pool of `async-net`.
///
/// Since v0.1.0.
#[derive(Clone, Copy, Debug, Default)]
pub struct SmolRuntime;

impl SmolRuntime {
    /// A smol runtime. It holds no state.
    ///
    /// Since v0.1.0.
    pub fn new() -> Self {
        Self
    }
}

/// A stream of `async-io`, read and written through tokio's traits.
struct Adapter<T>(Async<T>);

/// What each stream type needs beyond `Read` and `Write`: closing its sending half.
trait CloseWrite {
    fn close_write(&self) -> io::Result<()>;
}

impl CloseWrite for TcpStream {
    fn close_write(&self) -> io::Result<()> {
        self.shutdown(Shutdown::Write)
    }
}

#[cfg(unix)]
impl CloseWrite for std::os::unix::net::UnixStream {
    fn close_write(&self) -> io::Result<()> {
        self.shutdown(Shutdown::Write)
    }
}

impl<T> AsyncRead for Adapter<T>
where
    for<'a> &'a T: Read,
{
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        loop {
            match this.0.get_ref().read(buf.initialize_unfilled()) {
                Ok(read) => {
                    buf.advance(read);
                    return Poll::Ready(Ok(()));
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => ready!(this.0.poll_readable(cx))?,
                Err(error) => return Poll::Ready(Err(error)),
            }
        }
    }
}

impl<T: CloseWrite> AsyncWrite for Adapter<T>
where
    for<'a> &'a T: Write,
{
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        loop {
            match this.0.get_ref().write(buf) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => ready!(this.0.poll_writable(cx))?,
                result => return Poll::Ready(result),
            }
        }
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        // A socket has no user-space buffer to flush.
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(self.0.get_ref().close_write())
    }
}

impl Runtime for SmolRuntime {
    fn spawn(&self, task: BoxFuture<'static, ()>) {
        // shortcut: one OS thread per task, which suits a pool of tens of connections and not
        // thousands; hand the driver a `Runtime` over your own executor to run tasks there.
        // A thread that cannot start drops the task, which the trait allows.
        let _ = std::thread::Builder::new()
            .name("kiseri-postgres".to_owned())
            .spawn(move || async_io::block_on(task));
    }

    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()> {
        Box::pin(async move {
            Timer::after(duration).await;
        })
    }

    fn connect_tcp<'a>(
        &'a self,
        host: &'a str,
        port: u16,
        options: &'a TcpOptions,
    ) -> BoxFuture<'a, io::Result<Socket>> {
        Box::pin(async move {
            let mut last = None;
            for addr in async_net::resolve((host, port)).await? {
                match Async::<TcpStream>::connect(addr).await {
                    Ok(stream) => {
                        stream.get_ref().set_nodelay(true)?;
                        apply_tcp_options(SockRef::from(stream.get_ref()), options)?;
                        return Ok(Socket::new(Adapter(stream)).with_peer_addr(addr));
                    }
                    Err(error) => last = Some(error),
                }
            }
            Err(last.unwrap_or_else(no_address))
        })
    }

    #[cfg(unix)]
    fn connect_unix<'a>(&'a self, path: &'a Path) -> BoxFuture<'a, io::Result<Socket>> {
        Box::pin(async move {
            let stream = Async::<std::os::unix::net::UnixStream>::connect(path).await?;
            Ok(Socket::new(Adapter(stream)))
        })
    }

    #[cfg(not(unix))]
    fn connect_unix<'a>(&'a self, _path: &'a Path) -> BoxFuture<'a, io::Result<Socket>> {
        Box::pin(std::future::ready(Err(super::no_unix_sockets())))
    }
}

#[cfg(test)]
mod tests {
    use super::SmolRuntime;

    #[test]
    fn runs_on_smol() {
        async_io::block_on(super::super::tests::exercise(&SmolRuntime::new(), "smol"));
    }
}
