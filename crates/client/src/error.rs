//! Why a call to the daemon failed.

use std::path::PathBuf;

use synevyr_protocol::{ProtocolError, RpcError};

/// A call to the daemon failed.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    /// Nothing is listening at the endpoint.
    #[error("no Synevyr daemon is running at {}. Start one with `synevyr daemon`", endpoint.display())]
    NotRunning {
        /// Where the client looked.
        endpoint: PathBuf,
        /// What the OS reported.
        #[source]
        source: std::io::Error,
    },
    /// Another account's process serves the daemon's pipe, so nothing was sent to it.
    #[error(
        "the pipe at {} is served by another account's process, not your Synevyr daemon. \
         Nothing was sent to it",
        endpoint.display()
    )]
    Impostor {
        /// The pipe that was refused.
        endpoint: PathBuf,
    },
    /// The connection failed mid-call.
    #[error("the connection to the daemon failed: {0}")]
    Io(#[from] std::io::Error),
    /// The daemon closed the connection before answering.
    #[error("the daemon closed the connection before answering")]
    Closed,
    /// A message could not be read or written.
    #[error(transparent)]
    Protocol(#[from] ProtocolError),
    /// The daemon answered with an error.
    #[error("{}", .0.message)]
    Rpc(RpcError),
}

impl ClientError {
    /// The daemon's error, when the daemon answered with one.
    #[must_use]
    pub fn rpc(&self) -> Option<&RpcError> {
        match self {
            Self::Rpc(error) => Some(error),
            Self::NotRunning { .. }
            | Self::Impostor { .. }
            | Self::Io(_)
            | Self::Closed
            | Self::Protocol(_) => None,
        }
    }
}
