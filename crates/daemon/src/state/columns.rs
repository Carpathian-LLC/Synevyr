//! How the run and workflow tables store their values: integers as SQLite holds them, and
//! each enum as the text its table's CHECK constraint allows.

use std::time::{SystemTime, UNIX_EPOCH};

use synevyr_protocol::methods::{RunStatus, StepKind, StepStatus};

/// Seconds since the Unix epoch, as SQLite stores integers.
pub(super) fn now() -> i64 {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    i64::try_from(seconds).unwrap_or(i64::MAX)
}

/// A count or id as SQLite stores integers.
pub(super) fn key(value: impl TryInto<i64>) -> i64 {
    value.try_into().unwrap_or(i64::MAX)
}

/// An integer SQLite stored, which Synevyr only ever writes as zero or more.
pub(super) fn unsigned(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

pub(super) fn kind_text(kind: StepKind) -> &'static str {
    match kind {
        StepKind::Model => "model",
        StepKind::Approval => "approval",
    }
}

/// The table's CHECK constraint allows only the two kinds.
pub(super) fn kind_of(text: &str) -> StepKind {
    if text == "approval" { StepKind::Approval } else { StepKind::Model }
}

pub(super) fn run_text(status: RunStatus) -> &'static str {
    match status {
        RunStatus::Running => "running",
        RunStatus::Waiting => "waiting",
        RunStatus::Succeeded => "succeeded",
        RunStatus::Failed => "failed",
        RunStatus::Cancelled => "cancelled",
    }
}

pub(super) fn run_of(text: &str) -> RunStatus {
    [
        RunStatus::Running,
        RunStatus::Waiting,
        RunStatus::Succeeded,
        RunStatus::Failed,
        RunStatus::Cancelled,
    ]
    .into_iter()
    .find(|status| run_text(*status) == text)
    .unwrap_or(RunStatus::Failed)
}

pub(super) fn step_text(status: StepStatus) -> &'static str {
    match status {
        StepStatus::Pending => "pending",
        StepStatus::Running => "running",
        StepStatus::Waiting => "waiting",
        StepStatus::Done => "done",
        StepStatus::Failed => "failed",
        StepStatus::Skipped => "skipped",
    }
}

pub(super) fn step_of_text(text: &str) -> StepStatus {
    [
        StepStatus::Pending,
        StepStatus::Running,
        StepStatus::Waiting,
        StepStatus::Done,
        StepStatus::Failed,
        StepStatus::Skipped,
    ]
    .into_iter()
    .find(|status| step_text(*status) == text)
    .unwrap_or(StepStatus::Failed)
}
