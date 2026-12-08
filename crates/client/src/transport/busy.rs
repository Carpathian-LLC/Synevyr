//! Waiting out a busy pipe. On Windows, every instance of the daemon's pipe is taken in the
//! moment between the daemon accepting one client and creating the pipe for the next, and for
//! the whole of [`ACCEPT_RETRY`] when the system refused the daemon that next pipe. The wait
//! runs on every OS under test, since nothing in it is Windows' own.

#[cfg(test)]
mod tests;

use std::io;
use std::time::Duration;

use synevyr_protocol::home::ACCEPT_RETRY;
use tokio::time::Instant;

/// How long a client keeps trying a busy pipe before it reports no daemon: twice the daemon's
/// pause after a refused connection, so a daemon that paused still answers, and short enough
/// that a daemon that stopped accepting never hangs a client.
pub(super) const BUSY_WAIT: Duration = ACCEPT_RETRY.saturating_mul(2);
/// How long a client waits between tries.
const PAUSE: Duration = Duration::from_millis(50);

/// Calls `open` until it succeeds, fails with an error `busy` doesn't match, or another try
/// would end past [`BUSY_WAIT`], and returns what the last call returned.
pub(super) async fn wait_out<T>(
    mut open: impl FnMut() -> io::Result<T>,
    busy: impl Fn(&io::Error) -> bool,
) -> io::Result<T> {
    let deadline = Instant::now() + BUSY_WAIT;
    loop {
        match open() {
            Err(error) if busy(&error) && Instant::now() + PAUSE <= deadline => {
                tokio::time::sleep(PAUSE).await;
            }
            other => return other,
        }
    }
}
