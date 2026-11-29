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
    /// No home folder could be found for this user.
    #[error("could not find a home folder for Synevyr. Pass --home to choose one")]
    NoHome,
    /// The home folder's path is too long to hold the daemon's socket.
    #[error(
        "the socket path {} is longer than the {limit} bytes a Unix socket allows. Pass a \
         shorter --home",
        path.display()
    )]
    SocketPathTooLong {
        /// The socket path that didn't fit.
        path: std::path::PathBuf,
        /// The most a socket path may hold.
        limit: usize,
    },
}
