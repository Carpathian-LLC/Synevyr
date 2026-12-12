//! Runs. A run is one pass through a playbook's Plays, or through one of them, started by a
//! controller (the app or an agent) with `playbook.run` and watched by anyone.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec};
use crate::ErrorCode;

/// Sends a running run's model an instruction, which it reads before its next turn (protocol
/// 1.6).
pub const RUN_STEER: &str = "run.steer";
/// Deletes one finished run and everything it recorded (protocol 2.6).
pub const RUN_DELETE: &str = "run.delete";
/// Deletes every finished run in one workspace (protocol 2.6).
pub const RUN_CLEAR: &str = "run.clear";

/// The tool a model step that works toward a goal calls to report the goal met (protocol 1.6).
/// Its call shows in the step's calls like any other, with the model's summary in its
/// arguments, so a client can show that the step ended on the model's report.
pub const GOAL_TOOL: &str = "run.goal_met";

/// The tool a run's model step calls to report a problem it can't get past (protocol 2.3).
/// The call ends the step: it shows in the step's calls with what the model tried and what
/// blocked it in its arguments, and the step fails with the same report as its error.
pub const BLOCKED_TOOL: &str = "run.blocked";

/// The tool a run's model step calls to hand a task to a helper (protocol 2.6): a run of its
/// own, with one model step in the same playbook and workspace, that starts from the task
/// alone. The call shows in the step's calls with the task in its arguments and the helper's
/// answer as its result, and the helper's run shows in the runs like any other.
pub const HELPER_TOOL: &str = "run.start_helper";

/// The most turns a `playbook.run` can let each model step take. It leaves room for several
/// rounds of tool calls and answers, while a model that never reports its goal met still
/// stops.
pub const MAX_TURNS: u32 = 64;

/// What a step does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepKind {
    /// Sends the step's input to a model, with the step's instruction as the system message,
    /// after its playbook's instructions when it has one.
    Model,
    /// Waits for a person to approve the work so far before the run goes on.
    Approval,
    /// Has a model read the run so far and save suggested changes to its playbook
    /// (protocol 2.7), then passes its input on unchanged.
    Review,
}

/// Where a run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunStatus {
    /// A step is working.
    Running,
    /// An approval step, or a model step's tool call, is waiting for a person.
    Waiting,
    /// Every step finished.
    Succeeded,
    /// A step failed or was rejected.
    Failed,
    /// Someone stopped it.
    Cancelled,
}

impl RunStatus {
    /// Whether the run has stopped changing until someone acts: finished, or waiting.
    #[must_use]
    pub fn is_resting(self) -> bool {
        self != Self::Running
    }
}

/// Where one step of a run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepStatus {
    /// Not reached yet.
    Pending,
    /// Working now.
    Running,
    /// Waiting for a person's approval: of the work so far for an approval step, or of the
    /// waiting tool call in [`RunStepInfo::calls`] for a model step.
    Waiting,
    /// Finished.
    Done,
    /// Failed, was rejected, or was stopped.
    Failed,
    /// Never ran, because the run ended first.
    Skipped,
}

/// A run, without its steps' output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSummary {
    /// Its number, unique on this machine.
    pub id: u64,
    /// The playbook it ran, by name (protocol 2.0). Empty for a workflow's run.
    pub playbook: String,
    /// The workflow it ran, by name, for a run `workflow.run` started (protocol 2.5). `None`
    /// for a run of a playbook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    /// The one Play it ran, when it ran one Play of the playbook and not all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play: Option<String>,
    /// The client that started it, such as `synevyr-app/0.1.0` or an agent's name.
    pub controller: String,
    /// Where it stands.
    pub status: RunStatus,
    /// How many steps are done.
    pub steps_done: u32,
    /// How many steps it has.
    pub steps_total: u32,
    /// Why it failed, when it did.
    pub error: Option<String>,
    /// When it started, in seconds since the Unix epoch.
    pub started_at: u64,
    /// When it finished, if it has.
    pub finished_at: Option<u64>,
}

/// One step of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunStepInfo {
    /// The step's name.
    pub name: String,
    /// What it does.
    pub kind: StepKind,
    /// The model the step asked for, if it named one.
    pub requested_model: Option<String>,
    /// Where it stands.
    pub status: StepStatus,
    /// The provider that answered.
    pub provider: Option<String>,
    /// The model that answered.
    pub model: Option<String>,
    /// What the step produced so far. A running step's output grows as the model writes.
    pub output: String,
    /// Why it failed, when it did.
    pub error: Option<String>,
    /// When it started.
    pub started_at: Option<u64>,
    /// When it finished.
    pub finished_at: Option<u64>,
    /// The tool calls a model step made, in the order the model made them (protocol 1.4).
    #[serde(default)]
    pub calls: Vec<super::ToolCallInfo>,
    /// The playbook the step takes on, or `None` for none and for an approval (protocol 1.5).
    /// A step still to finish follows a rename; a finished one keeps the name it ran with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playbook: Option<String>,
    /// What a second model found when it last checked the step's goal report, or `None` when
    /// the step had no goal or never reported it met (protocol 1.6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal_check: Option<GoalCheck>,
    /// Whether the step went without stopping (protocol 2.5): an approval passed on its own,
    /// and a model step ran every tool call without asking.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub automatic: bool,
    /// The run a workflow's box started for its playbook, whose last output is this step's
    /// output (protocol 2.5). Such a step is a model step that names the playbook. `None` for
    /// every other step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<u64>,
    /// The box of its workflow a workflow's step belongs to (protocol 2.12): the box it ran,
    /// or the box the arrow leads to for a step that asks whether to take it. `None` for a
    /// playbook's step and for a step from before 2.12.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_box: Option<u32>,
}

/// What a second model found when it checked a model's report that its step's goal is met
/// (protocol 1.6). It's another model's reading of the step's work, not proof, and it never
/// changes what the run may do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalCheck {
    /// What the check found.
    pub verdict: GoalVerdict,
    /// Why, in the checking model's words, or why the check couldn't be made.
    pub reason: String,
}

/// What a goal check found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalVerdict {
    /// The checking model found the goal met.
    Met,
    /// The checking model found the goal not met.
    NotMet,
    /// The check request failed, or its reply wasn't a verdict, so the step ended on the
    /// model's own report.
    Unchecked,
}

/// A run with every step: the result of `run.get` and `run.watch`, and what `run.changed`
/// carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunInfo {
    /// The run itself.
    #[serde(flatten)]
    pub summary: RunSummary,
    /// What the first step worked on.
    pub input: String,
    /// Its steps, in order.
    pub steps: Vec<RunStepInfo>,
}

/// Parameters of `run.list`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListRunsParams {
    /// Only this playbook's runs (protocol 2.0). Every run when absent.
    #[serde(default)]
    pub playbook: Option<String>,
    /// Only runs that worked in this workspace (protocol 2.6). Every run when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<u64>,
}

/// Parameters of `run.clear`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClearRunsParams {
    /// The workspace whose finished runs go.
    pub workspace: u64,
}

/// Result of `run.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunsResult {
    /// Recent runs and every run still waiting for approval, newest first.
    pub runs: Vec<RunSummary>,
}

/// Parameters of `run.get`, `run.watch`, `run.cancel` and `run.delete`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunParams {
    /// The run's number.
    pub run: u64,
}

/// Parameters of `run.approve`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApproveRunParams {
    /// The run waiting for approval.
    pub run: u64,
    /// For an approval step, `true` lets the run go on and `false` rejects it, and the run
    /// fails. For a workflow's step that asks whether to take a path, `true` takes it and
    /// `false` leaves it, and the run goes on either way. For a waiting tool call, `true` runs it and `false` declines it, and the model
    /// goes on without it.
    pub approve: bool,
    /// For a waiting tool call, `true` with `approve` also lets the run's later G2 calls of the
    /// same tool run without asking, up to the same bound as a playbook's pre-authorization
    /// (protocol 1.6). Each call it lets run names the approved call in its `grant`. It lapses
    /// when the run ends or the daemon stops. A G3 tool asks every time, so it can't be
    /// approved this way, nor can an approval step.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub standing: bool,
}

/// Parameters of `run.steer`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SteerRunParams {
    /// The running run.
    pub run: u64,
    /// What the model should know or do next, such as `Check the second file too.`
    pub instruction: String,
}

/// Parameters of `run.changed`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunChangedParams {
    /// The `run.watch` or `run.steer` request this belongs to.
    pub request: crate::RequestId,
    /// The run as it stands now.
    pub run: RunInfo,
}

pub(super) const STEER: MethodSpec = MethodSpec {
    name: RUN_STEER,
    direction: Direction::Request,
    summary: "Sends a running run's model an instruction. Sends run.changed once it's queued, \
              and answers once the model takes it.",
    params: "SteerRunParams",
    result: "RunSummary",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::INVALID_PARAMS,
        ErrorCode::RUN_NOT_FOUND,
        ErrorCode::RUN_FINISHED,
        ErrorCode::CANCELLED,
    ],
};

pub(super) const DELETE: MethodSpec = MethodSpec {
    name: RUN_DELETE,
    direction: Direction::Request,
    summary: "Deletes one finished run and everything it recorded. A run still going or \
              waiting for an approval stays.",
    params: "RunParams",
    result: "none",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::RUN_NOT_FOUND, ErrorCode::RUN_STILL_GOING],
};

pub(super) const CLEAR: MethodSpec = MethodSpec {
    name: RUN_CLEAR,
    direction: Direction::Request,
    summary: "Deletes every finished run in one workspace. Runs still going or waiting for an \
              approval stay.",
    params: "ClearRunsParams",
    result: "none",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::WORKSPACE_NOT_FOUND],
};
