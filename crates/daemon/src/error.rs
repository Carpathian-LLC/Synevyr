//! Why the daemon could not start or keep serving.

use std::path::PathBuf;

use crate::providers::ProviderError;
use crate::state::StateError;

/// The daemon failed to start or its listener failed.
#[derive(Debug, thiserror::Error)]
pub enum DaemonError {
    /// Another daemon already serves this home.
    #[error("a Synevyr daemon is already running at {0}")]
    AlreadyRunning(PathBuf),
    /// The home folder already holds other files and other accounts can open it, so making it
    /// private would change a folder the daemon doesn't own.
    #[error(
        "{} already holds files and other accounts can open it, so Synevyr won't use it as its \
         home or change its permissions. Pass --home with a new or empty folder",
        .0.display()
    )]
    HomeNotPrivate(PathBuf),
    /// A file or socket operation failed.
    #[error("could not {action} {}: {source}", path.display())]
    Io {
        /// What the daemon was doing.
        action: &'static str,
        /// The file or socket involved.
        path: PathBuf,
        /// What the OS reported.
        source: std::io::Error,
    },
    /// The home folder can't hold a socket.
    #[error(transparent)]
    Endpoint(#[from] synevyr_protocol::ProtocolError),
    /// The state store could not be opened.
    #[error(transparent)]
    State(#[from] StateError),
    /// The HTTP client could not start.
    #[error(transparent)]
    Http(#[from] ProviderError),
}

impl DaemonError {
    /// An I/O failure while doing `action` to `path`.
    pub(crate) fn io(
        action: &'static str,
        path: impl Into<PathBuf>,
    ) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.into();
        move |source| Self::Io { action, path, source }
    }
}
