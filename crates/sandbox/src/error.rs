//! Why a folder operation, a runtime install or a run couldn't go ahead.

use std::path::PathBuf;

/// A failure in the sandbox. Each message a person may read says what to do next when there's
/// something to do, and names no flag or command.
#[derive(Debug, thiserror::Error)]
pub enum SandboxError {
    /// A path or a write the folder's rules refuse. The text says why and what to give instead.
    #[error("{0}")]
    Refused(String),
    /// The path a move was to put a file or folder at, which the folder's rules refuse or
    /// something else already holds. The text says why and what to give instead.
    #[error("{0}")]
    TargetRefused(String),
    /// Nothing is at the path the request named.
    #[error("No file is at {0} in this workspace. List the files to see what's there.")]
    NotFound(String),
    /// A file operation failed on the system's side.
    #[error("could not {action} {}: {reason}", path.display())]
    Io {
        /// What the sandbox was doing, in a few words, such as `read`.
        action: &'static str,
        /// The file or folder involved.
        path: PathBuf,
        /// What the system reported.
        reason: std::io::Error,
    },
    /// The runtime archive isn't where this copy of Synevyr keeps it.
    #[error(
        "The Python runtime isn't installed with this copy of Synevyr, so code can't run. \
         Install Synevyr again to put it back."
    )]
    RuntimeMissing(PathBuf),
    /// The runtime archive's bytes aren't the ones Synevyr was built to trust.
    #[error(
        "The Python runtime that came with Synevyr has changed since it was installed, so \
         Synevyr won't run it. Install Synevyr again to put back the original."
    )]
    RuntimeAltered(PathBuf),
    /// The runtime archive couldn't be unpacked.
    #[error("could not unpack the Python runtime: {0}. Install Synevyr again to put it back.")]
    Unpack(String),
    /// wasmtime couldn't set up, compile or start the program.
    #[error("could not start the program: {0}")]
    Engine(String),
}

impl SandboxError {
    /// An I/O failure while doing `action` to `path`.
    pub(crate) fn io(
        action: &'static str,
        path: impl Into<PathBuf>,
    ) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.into();
        move |reason| Self::Io { action, path, reason }
    }

    /// wasmtime's error, as text, since its type carries no detail a caller acts on.
    pub(crate) fn engine(error: &wasmtime::Error) -> Self {
        Self::Engine(format!("{error:#}"))
    }
}
