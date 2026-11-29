//! Where Synevyr keeps its state and its socket, so the daemon and every client find each
//! other without configuration.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use crate::ProtocolError;

/// The socket's file name under a Unix home.
const SOCKET: &str = "synevyr.sock";
/// The longest socket path every Unix accepts: macOS reserves 104 bytes, one for the
/// terminator, and Linux allows 108.
const MAX_SOCKET_PATH: usize = 103;
/// The state store's file name.
const STATE: &str = "state.sqlite3";
/// FNV-1a 64-bit parameters, published so an SDK in any language derives the same pipe name.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// One Synevyr installation's folder. The default is the per-user data folder; `--home` picks
/// another, which is how tests and side-by-side installs stay apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    root: PathBuf,
}

impl Home {
    /// The home at `root`.
    #[must_use]
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The current user's default home: `~/Library/Application Support/ai.Carpathian.Synevyr`
    /// on macOS, `%LOCALAPPDATA%\Carpathian\Synevyr\data` on Windows, `~/.local/share/synevyr` on
    /// Linux.
    ///
    /// # Errors
    ///
    /// Fails when the operating system reports no home folder for the user.
    pub fn discover() -> Result<Self, ProtocolError> {
        directories::ProjectDirs::from("ai", "Carpathian", "Synevyr")
            .map(|dirs| Self::at(dirs.data_local_dir()))
            .ok_or(ProtocolError::NoHome)
    }

    /// The folder itself.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The state store the daemon owns.
    #[must_use]
    pub fn state_file(&self) -> PathBuf {
        self.root.join(STATE)
    }

    /// Where the daemon listens: a socket file on Unix, a named pipe on Windows. The pipe name
    /// carries a hash of the home folder, since pipes live in one machine-wide namespace.
    ///
    /// # Errors
    ///
    /// On Unix, fails when the socket's path is longer than the OS allows a socket path to be.
    pub fn endpoint(&self) -> Result<PathBuf, ProtocolError> {
        if cfg!(windows) {
            return Ok(PathBuf::from(format!(r"\\.\pipe\synevyr-{:016x}", self.fingerprint())));
        }
        let socket = self.root.join(SOCKET);
        if socket.as_os_str().len() > MAX_SOCKET_PATH {
            return Err(ProtocolError::SocketPathTooLong { path: socket, limit: MAX_SOCKET_PATH });
        }
        Ok(socket)
    }

    /// A stable hash of the home folder's path, the same on every run and in every SDK.
    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        self.root
            .to_string_lossy()
            .bytes()
            .fold(FNV_OFFSET, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME))
    }
}
