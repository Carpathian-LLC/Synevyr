//! Why the app could not start, and how a failed command reaches the window.

use serde::Serialize;
use synevyr_client::ClientError;
use synevyr_daemon::DaemonError;
use synevyr_protocol::ProtocolError;

/// The app could not start.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// The user's home folder could not be found.
    #[error(transparent)]
    Home(#[from] ProtocolError),
    /// A daemon is there but answered wrongly.
    #[error(transparent)]
    Client(#[from] ClientError),
    /// No daemon was running and this app could not start one.
    #[error(transparent)]
    Daemon(#[from] DaemonError),
    /// The window could not open.
    #[error(transparent)]
    Window(#[from] tauri::Error),
}

/// A failed command as the window receives it: the protocol's error code, or 0 when the
/// failure was not the daemon's answer, and what to tell the user.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct CommandError {
    /// The JSON-RPC error code, so the window can tell a cancellation from a failure.
    pub code: i32,
    /// What failed and what to do next.
    pub message: String,
}

impl From<ClientError> for CommandError {
    fn from(error: ClientError) -> Self {
        let code = error.rpc().map_or(0, |rpc| rpc.code.0);
        Self { code, message: error.to_string() }
    }
}
