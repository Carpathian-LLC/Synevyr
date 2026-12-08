//! Opening the local connection: a Unix socket, or a named pipe on Windows.

#[cfg(any(windows, test))]
mod busy;

use std::path::Path;

use tokio::io::{AsyncRead, AsyncWrite};

use crate::ClientError;

/// Anything a client can talk to the daemon over.
pub trait Duplex: AsyncRead + AsyncWrite + Send + Unpin {}

impl<T: AsyncRead + AsyncWrite + Send + Unpin> Duplex for T {}

/// Connects to the daemon listening at `endpoint`.
///
/// # Errors
///
/// Fails with `NotRunning` when nothing listens there. On Windows, fails with `Impostor` when
/// another account's process serves the pipe, and with `Io` when the server can't be checked.
pub async fn open(endpoint: &Path) -> Result<Box<dyn Duplex>, ClientError> {
    let not_running = |reason| ClientError::NotRunning { endpoint: endpoint.to_path_buf(), reason };
    #[cfg(unix)]
    let stream = tokio::net::UnixStream::connect(endpoint).await.map_err(not_running)?;
    #[cfg(windows)]
    let stream = pipe::open(endpoint).await.map_err(not_running)?;
    #[cfg(windows)]
    if !synevyr_protocol::pipe::served_by_current_user(&stream).map_err(ClientError::Io)? {
        return Err(ClientError::Impostor { endpoint: endpoint.to_path_buf() });
    }
    Ok(Box::new(stream))
}

#[cfg(windows)]
mod pipe {
    use std::path::Path;

    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};

    /// Windows' `ERROR_PIPE_BUSY`: every instance is taken, in the moment between the daemon
    /// accepting one client and creating the pipe for the next, or for the whole pause after
    /// the system refuses the daemon a new one.
    const PIPE_BUSY: i32 = 231;

    /// Opens the pipe, waiting out a busy one rather than reporting no daemon.
    pub(super) async fn open(endpoint: &Path) -> std::io::Result<NamedPipeClient> {
        let busy = |error: &std::io::Error| error.raw_os_error() == Some(PIPE_BUSY);
        super::busy::wait_out(|| ClientOptions::new().open(endpoint), busy).await
    }
}
