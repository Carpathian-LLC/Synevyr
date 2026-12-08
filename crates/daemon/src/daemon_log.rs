//! The daemon log: one line of plain text for each start, warning and error inside Synevyr, in
//! `daemon.log` in the home folder beside the model log, for whoever is finding out what went
//! wrong. The line each start writes reads:
//!
//! ```text
//! 2026-12-08T09:14:03.120Z INFO synevyr_daemon::daemon_log: Synevyr 0.1.0 started
//! ```
//!
//! That's the time in RFC 3339, the level, where in Synevyr it happened and the message. Any
//! fields follow, each as `name=value`. Info, warnings and errors from Synevyr's own crates are
//! kept. Debug and trace lines are left out, and so is every event from a dependency, since
//! nobody has checked what those carry. Prompts and replies go to the model log, never here, and
//! each call site that could carry a key, a token or an environment value scrubs it first. A
//! line separator, and each character that hides or reorders text, such as a control character
//! or a bidi override, is written as its escape, so one event is always one line and reads as
//! it was logged.
//!
//! Lines are written by a thread of their own, in the order they were logged. Writing them
//! under a lock instead would hold up the task that logged for as long as the disk is slow, and
//! the log must never slow down or fail the work it reports on. At most [`MAX_QUEUED`] lines
//! wait for the writer. Past that, lines are counted and dropped, and once the writer catches
//! up it writes how many. A line that can't be written is dropped without a word, since there's
//! nowhere left to report it.

#[cfg(test)]
pub(crate) mod capture;
mod line;
#[cfg(test)]
mod tests;
mod writer;

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use synevyr_protocol::Home;
use time::OffsetDateTime;
use tracing::subscriber::Interest;
use tracing::{Event, Level, Metadata, Subscriber, span};

use self::writer::{Backlog, Message, Writer};
use crate::VERSION;
use crate::context::lock;

/// How large the log grows before it's set aside. Its lines are short, one per event, where
/// the model log's hold whole conversations, so it gets a quarter of the model log's room: the
/// log and its previous file stay under 8 MiB together.
const MAX_BYTES: u64 = 4 * 1024 * 1024;

/// How many lines can wait for the writer. More than this waiting means the disk has stalled,
/// so later lines are dropped rather than held in memory until it recovers.
const MAX_QUEUED: usize = 1_024;

/// How long [`DaemonLog::flush`] waits for the writer: plenty for a working disk to take the
/// lines still waiting, and short enough that a stalled one doesn't hold up quitting.
const FLUSH_WAIT: Duration = Duration::from_secs(2);

/// How every target in Synevyr's own crates starts.
const WORKSPACE: &str = "synevyr_";

/// The id every span gets. The log doesn't follow spans, so they can share one, and zero
/// isn't a valid id.
const SPAN: u64 = 1;

/// The sender to the writer of the log this process installed, or `None` when another
/// subscriber was in place first.
static INSTALLED: OnceLock<Option<Sender<Message>>> = OnceLock::new();

/// A handle on the daemon log. Dropping it waits for the lines logged so far to be written,
/// as [`Self::flush`] does.
#[derive(Debug)]
pub struct DaemonLog {
    sender: Option<Sender<Message>>,
    /// The writer until [`Self::start`] starts it, held only by the handle that installed it.
    waiting: Mutex<Option<Writer>>,
}

impl DaemonLog {
    /// Sends what this process logs to the daemon log in `home` from now on, starting with the
    /// line that marks the start. Lines wait, up to [`MAX_QUEUED`], until [`Self::start`]. Only
    /// the first call in a process installs the log, and later calls return a handle on that
    /// one. Each host calls this once, before it binds a daemon, so the log keeps what binding
    /// warns about: the `synevyr daemon` command and the desktop app. Starting a daemon doesn't,
    /// so a test that starts one never sends the whole test binary's events to a file.
    ///
    /// When another subscriber is already in place, it stays, and the handle flushes nothing.
    #[must_use]
    pub fn install(home: &Home) -> Self {
        let mut waiting = None;
        let sender = INSTALLED.get_or_init(|| {
            let (sender, writer) = install_global(home.daemon_log())?;
            waiting = Some(writer);
            Some(sender)
        });
        Self { sender: sender.clone(), waiting: Mutex::new(waiting) }
    }

    /// Writes the lines waiting, and each one after. A host calls this once a daemon has made
    /// the home folder private, so the log never puts a file in a folder that binding would then
    /// refuse for holding files others can open. A handle a later [`Self::install`] returned
    /// starts nothing.
    pub fn start(&self) {
        if let Some(writer) = lock(&self.waiting).take() {
            writer.spawn();
        }
    }

    /// Waits up to [`FLUSH_WAIT`] for every line logged so far to reach the file. A host calls
    /// this as it exits, since lines still waiting are lost with the process. Before
    /// [`Self::start`] nothing writes them, so it returns at once.
    pub fn flush(&self) {
        let Some(sender) = &self.sender else {
            return;
        };
        if lock(&self.waiting).is_some() {
            return;
        }
        let (done, written) = mpsc::channel();
        if sender.send(Message::Flush(done)).is_ok() {
            // Every answer will do: the writer has caught up, it has stopped, or the disk has
            // stalled and the lines still waiting are lost.
            let _ = written.recv_timeout(FLUSH_WAIT);
        }
    }
}

impl Drop for DaemonLog {
    fn drop(&mut self) {
        self.flush();
    }
}

/// Makes the log at `path` the process's subscriber, and returns a sender to its writer and
/// the writer, not yet started. `None` when another subscriber is already in place: whoever
/// set it chose where events go.
fn install_global(path: PathBuf) -> Option<(Sender<Message>, Writer)> {
    let (lines, sender, writer) = parts(path);
    tracing::subscriber::set_global_default(lines).ok()?;
    tracing::info!("Synevyr {VERSION} started");
    Some((sender, writer))
}

/// A log at `path`: the subscriber, a sender to its writer, and the writer, not yet started.
fn parts(path: PathBuf) -> (Lines, Sender<Message>, Writer) {
    let (sender, receiver) = mpsc::channel();
    let backlog = Arc::new(Backlog::default());
    let lines = Lines { sender: sender.clone(), backlog: Arc::clone(&backlog) };
    (lines, sender, Writer { path, receiver, backlog })
}

/// Whether an event or span from `metadata` belongs in the log: info and above, from
/// Synevyr's own crates.
fn wanted(metadata: &Metadata<'_>) -> bool {
    *metadata.level() <= Level::INFO && metadata.target().starts_with(WORKSPACE)
}

/// The subscriber: turns each event the log keeps into a line and queues it for the writer.
struct Lines {
    sender: Sender<Message>,
    backlog: Arc<Backlog>,
}

impl Subscriber for Lines {
    fn register_callsite(&self, metadata: &'static Metadata<'static>) -> Interest {
        if wanted(metadata) { Interest::always() } else { Interest::never() }
    }

    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        wanted(metadata)
    }

    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(SPAN)
    }

    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}

    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}

    fn event(&self, event: &Event<'_>) {
        if !self.backlog.admit() {
            return;
        }
        let line = line::of_event(event, OffsetDateTime::now_utc());
        if self.sender.send(Message::Line(line)).is_err() {
            self.backlog.leave();
        }
    }

    fn enter(&self, _: &span::Id) {}

    fn exit(&self, _: &span::Id) {}
}
