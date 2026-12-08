//! The daemon log's writer: a thread of its own that takes lines in the order they were logged
//! and appends each to the file.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::thread;

use time::OffsetDateTime;

use super::{MAX_BYTES, MAX_QUEUED, line};
use crate::log_file;

/// The writer thread's name, as a debugger or a crash report shows it.
const THREAD: &str = "synevyr-daemon-log";

/// What the writer is sent.
#[derive(Debug)]
pub(super) enum Message {
    /// A line to append, ending in a newline.
    Line(String),
    /// Answers once every line sent before it is written.
    Flush(Sender<()>),
}

/// How many lines wait for the writer, and how many were dropped because too many did.
#[derive(Debug, Default)]
pub(super) struct Backlog {
    waiting: AtomicUsize,
    dropped: AtomicUsize,
}

impl Backlog {
    /// Takes a place for one more line and returns true, or counts the line as dropped and
    /// returns false when [`MAX_QUEUED`] lines wait already.
    pub(super) fn admit(&self) -> bool {
        if self.waiting.fetch_add(1, Ordering::Relaxed) < MAX_QUEUED {
            return true;
        }
        self.leave();
        self.dropped.fetch_add(1, Ordering::Relaxed);
        false
    }

    /// Gives back a line's place, once the writer has it or it couldn't be sent.
    pub(super) fn leave(&self) {
        self.waiting.fetch_sub(1, Ordering::Relaxed);
    }
}

/// The receiving end of the log, and the file it appends to.
#[derive(Debug)]
pub(super) struct Writer {
    pub(super) path: PathBuf,
    pub(super) receiver: Receiver<Message>,
    pub(super) backlog: Arc<Backlog>,
}

impl Writer {
    /// Starts writing on a thread of its own, until every sender is gone. When the system
    /// can't start a thread, the writer is dropped and the log stays empty, which the work it
    /// reports on can live with.
    pub(super) fn spawn(self) {
        let _ = thread::Builder::new().name(THREAD.to_owned()).spawn(move || self.run());
    }

    fn run(self) {
        for message in &self.receiver {
            match message {
                Message::Line(line) => {
                    self.backlog.leave();
                    self.append(&line);
                    self.note_dropped();
                }
                Message::Flush(done) => {
                    self.note_dropped();
                    let _ = done.send(());
                }
            }
        }
    }

    /// Once no line waits, writes how many were dropped while too many did, so the count
    /// follows the last line written before them.
    fn note_dropped(&self) {
        if self.backlog.waiting.load(Ordering::Relaxed) > 0 {
            return;
        }
        let dropped = self.backlog.dropped.swap(0, Ordering::Relaxed);
        if dropped > 0 {
            self.append(&line::dropped(dropped, OffsetDateTime::now_utc()));
        }
    }

    /// Appends `line`. A line that can't be written, and a full log that can't be set aside,
    /// have nowhere left to be reported, so neither is.
    fn append(&self, line: &str) {
        let _ = log_file::append(&self.path, line, MAX_BYTES);
    }
}
