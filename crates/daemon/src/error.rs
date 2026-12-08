//! Why the daemon could not start or keep serving.

#[cfg(test)]
mod tests;

use std::error::Error;
use std::path::PathBuf;

use rusqlite::ErrorCode;

use crate::state::StateError;

/// The next step for a failure that may pass by itself.
const START_AGAIN: &str = "Start Synevyr again, and if this keeps happening, restart your computer";

/// The daemon failed to start or its listener failed. Each message that has a next step says
/// it without naming a flag or a command, because the same text reaches the app's window and
/// the CLI, and the CLI adds its own flag where it has one. A message with a next step holds
/// the system's reason itself and has no source, since the CLI prints each source after the
/// message, which would put the reason after the next step.
#[derive(Debug, thiserror::Error)]
pub enum DaemonError {
    /// Another daemon already serves this home.
    #[error(
        "a Synevyr daemon is already running at {0}. Use that one, or quit it and then start \
         Synevyr again"
    )]
    AlreadyRunning(PathBuf),
    /// The home folder already holds other files and other accounts can open it, so making it
    /// private would change a folder the daemon doesn't own.
    #[error(
        "{} already holds files and other accounts can open it, so Synevyr won't use it as its \
         home or change its permissions. Make it private to your account, then start Synevyr \
         again",
        .0.display()
    )]
    HomeNotPrivate(PathBuf),
    /// A file, socket or pipe operation failed.
    #[error("could not {action} {}: {reason}. {}", path.display(), action.next_step())]
    Io {
        /// What the daemon was doing, which decides the next step the message gives.
        action: IoAction,
        /// The file, socket or pipe involved.
        path: PathBuf,
        /// What the OS reported.
        reason: std::io::Error,
    },
    /// The home folder can't hold a socket.
    #[error(transparent)]
    Endpoint(#[from] synevyr_protocol::ProtocolError),
    /// The state store couldn't be opened, brought up to date or read back.
    #[error("{}. {}", .0, state_next_step(.0))]
    State(StateError),
    /// The HTTP client providers and integrations share couldn't start. It checks each server's
    /// identity against the system's CA certificates, and only Linux can be missing them, so
    /// the next step names the package that holds them. The client's own text is only "builder
    /// error", so the message holds the deepest cause instead.
    #[error(
        "could not set up secure connections: {}. Install your system's CA certificates, the \
         ca-certificates package, through your software manager, then start Synevyr again",
        innermost(.0)
    )]
    Http(reqwest::Error),
}

impl DaemonError {
    /// An I/O failure while doing `action` to `path`.
    pub(crate) fn io(
        action: IoAction,
        path: impl Into<PathBuf>,
    ) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.into();
        move |reason| Self::Io { action, path, reason }
    }
}

impl From<StateError> for DaemonError {
    fn from(error: StateError) -> Self {
        Self::State(error)
    }
}

/// `error` and every error under it, outermost first.
pub(crate) fn chain<'a>(
    error: &'a (dyn Error + 'static),
) -> impl Iterator<Item = &'a (dyn Error + 'static)> {
    std::iter::successors(Some(error), |&e| e.source())
}

/// The deepest cause of `error`, which names what failed, such as a refused connection, where
/// an HTTP client's own text names only the kind of failure.
pub(crate) fn innermost(error: &(dyn Error + 'static)) -> String {
    chain(error).last().unwrap_or(error).to_string()
}

/// Why the HTTP client failed, for a message people read: the deepest cause, such as
/// "Connection refused (os error 61)", where the client's own text says only "error sending
/// request". The address is taken out first, since it can hold a token, and the client's text
/// is the cause when nothing lies under it.
pub(crate) fn http_cause(error: reqwest::Error) -> String {
    innermost(&error.without_url())
}

/// What the user can do about a state store that failed as the daemon started.
fn state_next_step(error: &StateError) -> &'static str {
    match error {
        StateError::TooNew { .. } => "Install the newest Synevyr, then start it",
        StateError::Sqlite(error) if error.sqlite_error_code() == Some(ErrorCode::DiskFull) => {
            "Free up space on your disk, then start Synevyr again"
        }
        StateError::Sqlite(_) | StateError::Worker(_) => START_AGAIN,
    }
}

/// What the daemon was doing to a file, a socket or a pipe when the system refused. Each action
/// has its own next step, since a folder the account can't write needs a different fix than a
/// daemon that stopped taking connections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoAction {
    /// Listing the home folder, to see whether it holds files.
    Read,
    /// Creating the home folder.
    Create,
    /// Making the home folder or the socket private to the account.
    Restrict,
    /// Removing a socket left by a daemon that didn't stop cleanly.
    RemoveStaleSocket,
    /// Claiming the socket or pipe clients connect to, as the daemon starts.
    Listen,
    /// Taking the next connection while the daemon serves, which on Windows includes opening
    /// the pipe the connection after it will use. The daemon logs this one and takes
    /// connections again a moment later.
    Accept,
}

impl IoAction {
    /// What the user can do about it, without a flag or a command. A home folder the daemon
    /// just made private can still refuse a socket, in a race with another daemon starting or
    /// when the system runs out of handles, so claiming the socket says to start again. Taking
    /// a connection fails only while the daemon serves, and the daemon tries again by itself,
    /// so starting again is the step only when the refusal keeps coming back.
    fn next_step(self) -> &'static str {
        match self {
            Self::Read => "Make sure your account can open it, then start Synevyr again",
            Self::Create | Self::RemoveStaleSocket => {
                "Make sure your account can write there, then start Synevyr again"
            }
            Self::Restrict => "Make sure your account owns it, then start Synevyr again",
            Self::Listen => START_AGAIN,
            Self::Accept => {
                "If this keeps happening, quit Synevyr and start it again, and if that doesn't \
                 help, restart your computer"
            }
        }
    }
}

impl std::fmt::Display for IoAction {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Read => "read",
            Self::Create => "create",
            Self::Restrict => "restrict",
            Self::RemoveStaleSocket => "remove stale socket",
            Self::Listen => "listen on",
            Self::Accept => "accept connections on",
        })
    }
}
