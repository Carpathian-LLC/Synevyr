//! How the run and workflow tables store their values: integers as SQLite holds them, and
//! each enum as the text its table's CHECK constraint allows.

use std::time::{SystemTime, UNIX_EPOCH};

use synevyr_protocol::methods::{
    CallGrant, CallStatus, GoalVerdict, Grade, HookAction, HookEvent, MemoryState, RunStatus,
    StepKind, StepStatus, Wire,
};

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

/// A step's position as SQLite stored it, which its table's CHECK constraint keeps at zero or
/// more.
pub(super) fn position_of(value: i64) -> usize {
    usize::try_from(value).unwrap_or(0)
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

/// A grade the table's CHECK constraint allows. Anything else reads as the highest grade, so a
/// damaged row can only make a tool wait for a person, never let it run unasked.
pub(super) fn grade_of(text: &str) -> Grade {
    Grade::ALL.into_iter().find(|grade| grade.as_str() == text).unwrap_or(Grade::G3)
}

pub(super) fn call_status_text(status: CallStatus) -> &'static str {
    match status {
        CallStatus::Pending => "pending",
        CallStatus::Waiting => "waiting",
        CallStatus::Running => "running",
        CallStatus::Done => "done",
        CallStatus::Failed => "failed",
        CallStatus::Declined => "declined",
        CallStatus::Stopped => "stopped",
    }
}

pub(super) fn call_status_of(text: &str) -> CallStatus {
    [
        CallStatus::Pending,
        CallStatus::Waiting,
        CallStatus::Running,
        CallStatus::Done,
        CallStatus::Failed,
        CallStatus::Declined,
        CallStatus::Stopped,
    ]
    .into_iter()
    .find(|status| call_status_text(*status) == text)
    .unwrap_or(CallStatus::Stopped)
}

/// A call's `grant_playbook`, `grant_call` and `grant_auto` columns, at most one of them set.
pub(super) fn grant_texts(grant: Option<&CallGrant>) -> (Option<&str>, Option<&str>, bool) {
    match grant {
        Some(CallGrant::Playbook { playbook }) => (Some(playbook), None, false),
        Some(CallGrant::Standing { call }) => (None, Some(call), false),
        Some(CallGrant::Auto) => (None, None, true),
        None => (None, None, false),
    }
}

/// What let a call run without asking, from its `grant_playbook`, `grant_call` and
/// `grant_auto` columns.
pub(super) fn grant_of(
    playbook: Option<String>,
    call: Option<String>,
    auto: bool,
) -> Option<CallGrant> {
    playbook
        .map(|playbook| CallGrant::Playbook { playbook })
        .or_else(|| call.map(|call| CallGrant::Standing { call }))
        .or_else(|| auto.then_some(CallGrant::Auto))
}

pub(super) fn memory_text(state: MemoryState) -> &'static str {
    match state {
        MemoryState::Suggested => "suggested",
        MemoryState::Kept => "kept",
    }
}

/// A state the table's CHECK constraint allows. Anything else reads as suggested, so a damaged
/// row never reaches a model.
pub(super) fn memory_of(text: &str) -> MemoryState {
    if text == memory_text(MemoryState::Kept) { MemoryState::Kept } else { MemoryState::Suggested }
}

pub(super) fn wire_text(wire: Wire) -> &'static str {
    match wire {
        Wire::OpenAi => "openai",
        Wire::AzureOpenAi => "azure-openai",
        Wire::Anthropic => "anthropic",
        Wire::Gemini => "gemini",
    }
}

/// A wire format the table's CHECK constraint allows, or `None` for anything else, so a
/// damaged row sends a provider nothing in a format it didn't write.
pub(super) fn wire_of(text: &str) -> Option<Wire> {
    [Wire::OpenAi, Wire::AzureOpenAi, Wire::Anthropic, Wire::Gemini]
        .into_iter()
        .find(|wire| wire_text(*wire) == text)
}

pub(super) const fn verdict_text(verdict: GoalVerdict) -> &'static str {
    match verdict {
        GoalVerdict::Met => "met",
        GoalVerdict::NotMet => "not_met",
        GoalVerdict::Unchecked => "unchecked",
    }
}

/// A verdict the table's CHECK constraint allows. Anything else reads as unchecked, so a
/// damaged row never shows a goal as met.
pub(super) fn verdict_of(text: &str) -> GoalVerdict {
    [GoalVerdict::Met, GoalVerdict::NotMet]
        .into_iter()
        .find(|verdict| verdict_text(*verdict) == text)
        .unwrap_or(GoalVerdict::Unchecked)
}

pub(super) const fn event_text(event: HookEvent) -> &'static str {
    match event {
        HookEvent::Finished => "finished",
        HookEvent::Failed => "failed",
        HookEvent::Waiting => "waiting",
    }
}

/// An event the table's CHECK constraint allows, or `None` for anything else, so a damaged row
/// fires nothing.
pub(super) fn event_of(text: &str) -> Option<HookEvent> {
    [HookEvent::Finished, HookEvent::Failed, HookEvent::Waiting]
        .into_iter()
        .find(|event| event_text(*event) == text)
}

pub(super) const fn action_text(action: HookAction) -> &'static str {
    match action {
        HookAction::Notify => "notify",
        HookAction::Run => "run",
    }
}

/// An action the table's CHECK constraint allows. Anything else reads as notify, so a damaged
/// row never starts a run.
pub(super) fn action_of(text: &str) -> HookAction {
    if text == action_text(HookAction::Run) { HookAction::Run } else { HookAction::Notify }
}
