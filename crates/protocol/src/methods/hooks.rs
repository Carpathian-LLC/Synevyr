//! Hooks: what happens when a workflow's run finishes, fails or waits on a person (protocol
//! 1.6). A hook either tells the person, through every `hook.watch` stream such as the
//! desktop app's, or starts another workflow with the run's final output as its input. A run a
//! hook starts keeps every grade rule: nothing it inherits lets a call skip the gate.

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec};
use crate::ErrorCode;

/// Lists hooks, for one workflow or every one.
pub const HOOK_LIST: &str = "hook.list";
/// Saves a new hook, or edits a saved one.
pub const HOOK_SAVE: &str = "hook.save";
/// Deletes a hook.
pub const HOOK_REMOVE: &str = "hook.remove";
/// Streams every notice a hook sends, as `hook.notified`, until cancelled.
pub const HOOK_WATCH: &str = "hook.watch";
/// Notification: a hook told the person about a run.
pub const HOOK_NOTIFIED: &str = "hook.notified";

/// How many runs deep a chain of hooks may start runs: a run started by a hook started by a
/// hook, and so on. A hook on a run this deep doesn't start another, so a workflow whose hook
/// starts itself stops.
pub const MAX_HOOK_DEPTH: u32 = 4;

/// When a hook fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HookEvent {
    /// The run succeeded.
    Finished,
    /// The run failed.
    Failed,
    /// The run started waiting on a person: an approval step or a tool call.
    Waiting,
}

/// What a hook does when it fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HookAction {
    /// Tells the person, as a system notification from the desktop app.
    Notify,
    /// Starts the workflow `starts` names, with the run's final output as its input.
    Run,
}

/// A hook, as it is saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookSpec {
    /// The workflow whose runs fire it.
    pub workflow: String,
    /// When it fires.
    pub event: HookEvent,
    /// What it does.
    pub action: HookAction,
    /// The workflow it starts, for [`HookAction::Run`] only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts: Option<String>,
}

/// Parameters of `hook.save`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveHookParams {
    /// The hook.
    #[serde(flatten)]
    pub hook: HookSpec,
    /// The saved hook this edits, or `None` to save a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
}

/// A saved hook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookInfo {
    /// Its id, which never names another hook.
    pub id: u64,
    /// The hook.
    #[serde(flatten)]
    pub hook: HookSpec,
    /// When it was last saved, in seconds since the Unix epoch.
    pub updated_at: u64,
}

/// Parameters of `hook.list`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListHooksParams {
    /// Only this workflow's hooks, or every workflow's when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
}

/// The result of `hook.list`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HooksResult {
    /// By workflow, then in the order they were made.
    pub hooks: Vec<HookInfo>,
}

/// Parameters of `hook.remove`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookParams {
    /// The hook's id.
    pub id: u64,
}

/// A run a hook started, as the run records it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookStart {
    /// The hook that started it.
    pub hook: u64,
    /// The run whose change fired the hook.
    pub run: u64,
}

/// What a hook tells the person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookNotice {
    /// The hook that sent it.
    pub hook: u64,
    /// The run it's about.
    pub run: u64,
    /// The run's workflow.
    pub workflow: String,
    /// What happened to the run.
    pub event: HookEvent,
    /// One line to show, such as `Nightly report finished.`
    pub text: String,
}

/// Parameters of `hook.notified`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookNotifiedParams {
    /// The `hook.watch` request this belongs to.
    pub request: crate::RequestId,
    /// The notice.
    pub notice: HookNotice,
}

pub(super) const LIST: MethodSpec = MethodSpec {
    name: HOOK_LIST,
    direction: Direction::Request,
    summary: "Lists hooks, for one workflow or every one.",
    params: "ListHooksParams",
    result: "HooksResult",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::WORKFLOW_NOT_FOUND],
};

pub(super) const SAVE: MethodSpec = MethodSpec {
    name: HOOK_SAVE,
    direction: Direction::Request,
    summary: "Saves a hook that notifies the person or starts a workflow when a workflow's run \
              finishes, fails or waits, or edits the saved one its id names.",
    params: "SaveHookParams",
    result: "HookInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::INVALID_PARAMS,
        ErrorCode::WORKFLOW_NOT_FOUND,
        ErrorCode::HOOK_NOT_FOUND,
    ],
};

pub(super) const REMOVE: MethodSpec = MethodSpec {
    name: HOOK_REMOVE,
    direction: Direction::Request,
    summary: "Deletes a hook.",
    params: "HookParams",
    result: "none",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::HOOK_NOT_FOUND],
};

pub(super) const WATCH: MethodSpec = MethodSpec {
    name: HOOK_WATCH,
    direction: Direction::Request,
    summary: "Streams every notice a hook sends as hook.notified, until cancelled.",
    params: "none",
    result: "none",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::CANCELLED],
};

pub(super) const NOTIFIED: MethodSpec = MethodSpec {
    name: HOOK_NOTIFIED,
    direction: Direction::ToClient,
    summary: "A hook told the person about a run, sent while hook.watch runs.",
    params: "HookNotifiedParams",
    result: "-",
    errors: &[],
};
