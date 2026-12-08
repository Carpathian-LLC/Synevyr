//! Workflows and their runs. A workflow is a saved list of steps; a run is one pass through
//! them, started by a controller (the app or an agent) and watched by anyone.

use serde::{Deserialize, Serialize};

/// What a step does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepKind {
    /// Sends the step's input to a model, with the step's instruction as the system message,
    /// after its playbook's instructions when it has one.
    Model,
    /// Waits for a person to approve the work so far before the run goes on.
    Approval,
}

/// One step of a workflow, as it is saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepSpec {
    /// What the step is called, such as `Extract terms`.
    pub name: String,
    /// What it does.
    pub kind: StepKind,
    /// The model for a model step, as its id or `provider/id`. Empty means the only model.
    #[serde(default)]
    pub model: Option<String>,
    /// The instruction a model step sends as its system message. Empty for an approval.
    #[serde(default)]
    pub instruction: String,
    /// The playbook a model step takes on, by name: its instructions go before the step's, and
    /// it's offered only the playbook's tools (protocol 1.5). `None` for an approval.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playbook: Option<String>,
}

/// A whole workflow, as `workflow.save` takes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowSpec {
    /// Its name, unique among workflows.
    pub name: String,
    /// One line on what it's for.
    #[serde(default)]
    pub description: String,
    /// Its steps, in the order they run.
    pub steps: Vec<StepSpec>,
}

/// Parameters of `workflow.save`: the whole workflow, and which saved workflow it edits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveWorkflowParams {
    /// The workflow as it should be saved.
    #[serde(flatten)]
    pub workflow: WorkflowSpec,
    /// The name the edited workflow is saved under, or `None` for a new workflow (protocol
    /// 1.3). When it differs from the workflow's name, the save renames that workflow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<String>,
}

/// A saved workflow, with its most recent run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowInfo {
    /// Its name.
    pub name: String,
    /// One line on what it's for.
    pub description: String,
    /// Its steps, in order.
    pub steps: Vec<StepSpec>,
    /// When it was last saved, in seconds since the Unix epoch.
    pub updated_at: u64,
    /// Its most recent run, if it has run.
    pub last_run: Option<RunSummary>,
}

/// Result of `workflow.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowsResult {
    /// Every workflow, by name.
    pub workflows: Vec<WorkflowInfo>,
}

/// Parameters of `workflow.remove`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveWorkflowParams {
    /// The workflow to delete. Its past runs are kept.
    pub name: String,
}

/// Parameters of `workflow.run`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunWorkflowParams {
    /// The workflow to run.
    pub workflow: String,
    /// What the first step works on.
    pub input: String,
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
    /// The workflow it ran.
    pub workflow: String,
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
    /// The model the workflow asked for, if it named one.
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
    /// Only this workflow's runs. Every run when absent.
    #[serde(default)]
    pub workflow: Option<String>,
}

/// Result of `run.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunsResult {
    /// Recent runs and every run still waiting for approval, newest first.
    pub runs: Vec<RunSummary>,
}

/// Parameters of `run.get`, `run.watch` and `run.cancel`.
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
    /// fails. For a waiting tool call, `true` runs it and `false` declines it, and the model
    /// goes on without it.
    pub approve: bool,
}

/// Parameters of `run.changed`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunChangedParams {
    /// The `run.watch` request this belongs to.
    pub request: crate::RequestId,
    /// The run as it stands now.
    pub run: RunInfo,
}
