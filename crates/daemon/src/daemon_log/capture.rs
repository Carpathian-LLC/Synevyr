//! The daemon log as a test reads it.

use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use tempfile::TempDir;
use tracing::Dispatch;
use tracing::subscriber::{DefaultGuard, NoSubscriber};

use super::{DaemonLog, parts};

/// A subscriber that keeps nothing, registered by the first capture for the rest of the test
/// binary. tracing caches what each call site wants when a thread first reaches it, and while
/// one subscriber alone is registered it asks only that thread's own. A capture alone would
/// then lose every event from a call site another test's thread reached first. With this one
/// registered too, tracing asks every capture.
static SECOND: OnceLock<Dispatch> = OnceLock::new();

/// This thread's events, written as the daemon log writes them to a file in a folder of its
/// own, until the capture drops. Nothing outside the thread changes, so tests running at the
/// same time stay apart. A `#[tokio::test]` runs every task it spawns on its own thread, so
/// their events land here too.
pub(crate) struct Capture {
    log: DaemonLog,
    path: PathBuf,
    _scope: DefaultGuard,
    _folder: TempDir,
}

impl Capture {
    /// Starts capturing this thread's events.
    ///
    /// # Errors
    ///
    /// Fails when the temporary folder can't be made.
    pub(crate) fn start() -> io::Result<Self> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("daemon.log");
        let (lines, sender, writer) = parts(path.clone());
        writer.spawn();
        SECOND.get_or_init(|| Dispatch::new(NoSubscriber::default()));
        let scope = tracing::subscriber::set_default(lines);
        let log = DaemonLog { sender: Some(sender), waiting: Mutex::default() };
        Ok(Self { log, path, _scope: scope, _folder: folder })
    }

    /// Every line written so far, once the writer has caught up.
    pub(crate) fn text(&self) -> String {
        self.log.flush();
        std::fs::read_to_string(&self.path).unwrap_or_default()
    }
}
