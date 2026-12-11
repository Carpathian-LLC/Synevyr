//! The model log: one JSON line per model call, so whoever is debugging can read what each
//! model was sent and the clean reply it gave, call by call, without stream framing or
//! provider envelopes. It sits in the home folder beside the state store and holds prompts
//! and replies, so it never leaves this machine.
//!
//! A line is written off the call's path and never fails the call: one that can't be written
//! is reported through `tracing` and dropped. The daemon waits for pending lines before it
//! exits. The log stays bounded: a line that would take it past [`MAX_BYTES`] first moves it
//! to the one previous file, replacing the one before.

#[cfg(test)]
mod tests;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Serialize, Serializer};
use synevyr_protocol::RpcError;
use synevyr_protocol::message::encode;
use synevyr_protocol::methods::{ChatMessage, ToolCallInfo};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tokio::runtime::Handle;
use tokio_util::task::TaskTracker;

use crate::context::lock;
use crate::log_file;
use crate::providers::{Completion, Report};

/// How large the log grows before it's set aside: room for a long debugging session's
/// prompts and replies, while the log and its previous file stay under 32 MiB together.
const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// Where model calls are recorded. Clones share the file and take turns writing to it.
#[derive(Clone)]
pub struct ModelLog {
    path: Arc<Path>,
    writing: Arc<Mutex<()>>,
    tracker: TaskTracker,
}

/// Who asked for a model call.
#[derive(Debug, Clone, Serialize)]
pub struct Caller {
    /// The client that asked, as it named itself when it connected. For a step of a run, the
    /// client that started the run.
    pub client: String,
    /// The step of a run the call answers, when it answers one.
    #[serde(flatten)]
    pub step: Option<RunStep>,
}

/// One step of a run.
#[derive(Debug, Clone, Serialize)]
pub struct RunStep {
    /// The run's number.
    pub run: u64,
    /// The step's position in the run, counting from 0.
    pub step: usize,
    /// The step's name.
    pub step_name: String,
}

/// How a call ended.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum Outcome {
    Completed,
    Failed,
    /// Stopped before it finished: the caller cancelled or left, or the daemon stopped.
    Cancelled,
}

/// One line of the log. Short fields come first, so a line reads well in a terminal.
#[derive(Debug, Serialize)]
struct Entry {
    #[serde(rename = "time", serialize_with = "rfc3339")]
    started: OffsetDateTime,
    provider: String,
    model: String,
    #[serde(flatten)]
    caller: Caller,
    /// Which round of an answer that called tools this is, left out for the first.
    #[serde(skip_serializing_if = "is_first")]
    round: usize,
    /// The round was asked before a restart, so this line records its calls settling after
    /// it, with the text as recorded then. Left out when false.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    resumed: bool,
    outcome: Outcome,
    duration_ms: u64,
    #[serde(flatten)]
    report: Report,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    /// The conversation as the first round sent it. Later rounds send it again with the calls
    /// and results added, which the lines before already hold, so they hold only the messages
    /// added since the round before, such as the turn note.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    messages: Vec<ChatMessage>,
    text: String,
    /// The tools this round called, each with what went back to the model.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    calls: Vec<ToolCallInfo>,
}

/// A model call being recorded. Dropping it writes its line, as it stands: a call dropped
/// before [`Recording::finish`], as a cancelled call's future is, is written as cancelled with
/// the text so far.
pub struct Recording {
    log: ModelLog,
    entry: Option<Entry>,
    started: Instant,
}

impl ModelLog {
    /// A log at `path`. Lines are written on `tracker`, which the daemon waits for before it
    /// exits.
    #[must_use]
    pub fn new(path: PathBuf, tracker: TaskTracker) -> Self {
        Self { path: Arc::from(path), writing: Arc::default(), tracker }
    }

    /// Starts recording a call that sends `messages` to `model` at `provider` for `caller`.
    /// Each message is recorded without its echo, which is the provider's data, not what was
    /// said.
    #[must_use]
    pub fn begin(
        &self,
        provider: &str,
        model: &str,
        caller: Caller,
        messages: &[ChatMessage],
    ) -> Recording {
        let entry = Entry {
            started: OffsetDateTime::now_utc(),
            provider: provider.to_owned(),
            model: model.to_owned(),
            caller,
            round: 0,
            resumed: false,
            outcome: Outcome::Cancelled,
            duration_ms: 0,
            report: Report::default(),
            error: None,
            messages: messages
                .iter()
                .map(|message| ChatMessage { echo: None, ..message.clone() })
                .collect(),
            text: String::new(),
            calls: Vec::new(),
        };
        Recording { log: self.clone(), entry: Some(entry), started: Instant::now() }
    }

    /// Appends `entry` in the background. A line that can't be written is reported and
    /// dropped, never passed on, since the log must not fail the call it records.
    fn write(&self, entry: Entry) {
        let (path, writing) = (Arc::clone(&self.path), Arc::clone(&self.writing));
        let Ok(runtime) = Handle::try_current() else {
            tracing::warn!(path = %path.display(), "no runtime to write the model log on");
            return;
        };
        let task = move || {
            let _turn = lock(&writing);
            // JSON escapes every newline inside a string, so one entry is always one line.
            let written = encode(&entry)
                .map_err(io::Error::other)
                .and_then(|line| log_file::append(&path, &line, MAX_BYTES));
            match written {
                Ok(None) => {}
                Ok(Some(error)) => {
                    tracing::warn!(path = %path.display(), %error, "could not set the model log aside");
                }
                Err(error) => {
                    tracing::warn!(path = %path.display(), %error, "could not write the model log");
                }
            }
        };
        // Nothing waits on one line: the tracker holds the write until the daemon exits.
        self.tracker.spawn_blocking_on(task, &runtime);
    }
}

impl Recording {
    /// The same recording, as round `round` of an answer that called tools.
    #[must_use]
    pub fn in_round(mut self, round: usize) -> Self {
        if let Some(entry) = &mut self.entry {
            entry.round = round;
        }
        self
    }

    /// The same recording, for a round the model answered before a restart with `text`, whose
    /// calls this daemon settles. The model isn't asked again, so the round is completed.
    #[must_use]
    pub fn resumed(mut self, text: &str) -> Self {
        if let Some(entry) = &mut self.entry {
            entry.resumed = true;
            entry.outcome = Outcome::Completed;
            text.clone_into(&mut entry.text);
        }
        self
    }

    /// Adds a streamed piece to the reply so far.
    pub fn push(&mut self, text: &str) {
        if let Some(entry) = &mut self.entry {
            entry.text.push_str(text);
        }
    }

    /// Records the tools the reply called, as they stand now.
    pub fn set_calls(&mut self, calls: Vec<ToolCallInfo>) {
        if let Some(entry) = &mut self.entry {
            entry.calls = calls;
        }
    }

    /// Records how the call ended, with the error message the caller saw when it failed. The
    /// line is written when the recording drops, so the calls the reply made can join it.
    pub fn finish(&mut self, outcome: &Result<Completion, RpcError>) {
        let Some(entry) = &mut self.entry else {
            return;
        };
        match outcome {
            Ok(completion) => {
                entry.outcome = Outcome::Completed;
                entry.text.clone_from(&completion.text);
                entry.report = completion.report.clone();
            }
            Err(error) => {
                entry.outcome = Outcome::Failed;
                entry.error = Some(error.message.clone());
            }
        }
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        if let Some(mut entry) = self.entry.take() {
            entry.duration_ms =
                u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
            self.log.write(entry);
        }
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
fn is_first(round: &usize) -> bool {
    *round == 0
}

fn rfc3339<S: Serializer>(time: &OffsetDateTime, serializer: S) -> Result<S::Ok, S::Error> {
    let text = time.format(&Rfc3339).map_err(serde::ser::Error::custom)?;
    serializer.serialize_str(&text)
}
