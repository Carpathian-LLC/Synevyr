//! What can go wrong reading or writing a protocol message.

/// A message that could not be encoded or decoded.
#[derive(Debug, thiserror::Error)]
pub enum ProtocolError {
    /// The line is not JSON, or not a JSON-RPC 2.0 message.
    #[error("not a JSON-RPC 2.0 message: {0}")]
    Malformed(String),
    /// The message is well formed but its parameters or result don't match the method.
    #[error("unexpected shape for {method}: {reason}")]
    Shape {
        /// The method whose parameters or result were wrong.
        method: String,
        /// What serde reported.
        reason: String,
    },
    /// No home folder could be found for this user. Signing in again sets the account's home
    /// afresh, and an account with none at all needs whoever manages the computer.
    #[error(
        "could not find a home folder for Synevyr: the system reports none for your account. \
         Sign out and back in, then try again. If it happens again, ask whoever manages this \
         computer to give your account a home folder"
    )]
    NoHome,
    /// The home folder's path is too long to hold the daemon's socket. Only macOS and Linux
    /// raise it, since Windows names a pipe instead. The home is the account's data folder
    /// unless one was chosen, so the step is a home with a shorter path, and the message names
    /// no flag because the same text reaches the app's window and the CLI.
    #[error(
        "Synevyr's socket, {}, is {} bytes long, more than the {limit} a Unix socket's path may \
         hold. The socket sits in Synevyr's home folder, so choose a home folder with a shorter \
         path, then try again",
        path.display(),
        path.as_os_str().len()
    )]
    SocketPathTooLong {
        /// The socket path that didn't fit.
        path: std::path::PathBuf,
        /// The most a socket path may hold.
        limit: usize,
    },
}
