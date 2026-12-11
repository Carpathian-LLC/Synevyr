//! Workflows: chains of playbooks on a canvas, each kept in one workspace (protocol 2.5). A
//! workflow holds boxes, each running a playbook or waiting for a person's OK, and arrows from
//! one box to another. Each arrow carries rules, and a run takes an arrow when every one of
//! its rules matches the answer the box before it gave. Several arrows can match at once, and
//! then the run goes down each of them side by side.

use serde::{Deserialize, Serialize};

use super::{Direction, MethodSpec};
use crate::ErrorCode;

/// Lists a workspace's workflows.
pub const WORKFLOW_LIST: &str = "workflow.list";
/// Reports one workflow of a workspace.
pub const WORKFLOW_GET: &str = "workflow.get";
/// Saves a new or edited workflow in a workspace, never over another one.
pub const WORKFLOW_SAVE: &str = "workflow.save";
/// Deletes a workflow from a workspace.
pub const WORKFLOW_REMOVE: &str = "workflow.remove";
/// Starts a run of a workflow, which follows its arrows from box to box.
pub const WORKFLOW_RUN: &str = "workflow.run";

/// The most boxes a workflow holds, and the most box visits one run of it makes, so a
/// workflow whose arrows loop back ends.
pub const MAX_BOXES: usize = 100;

/// What a box does when a run reaches it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BoxWork {
    /// Runs every Play of a playbook as a run of its own, on the answer the box before gave.
    /// Its last Play's answer goes on.
    Playbook {
        /// The playbook, by name.
        playbook: String,
    },
    /// Waits for My OK: the run stops until a person approves, and fails when they reject.
    Wait,
}

/// One box on a workflow's canvas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowBox {
    /// Its id, unique within the workflow, which arrows name it by.
    pub id: u32,
    /// What it does.
    #[serde(flatten)]
    pub work: BoxWork,
    /// Where it sits on the canvas, from the left, in pixels.
    pub x: i32,
    /// Where it sits on the canvas, from the top, in pixels.
    pub y: i32,
}

/// A rule on an arrow. Every rule on an arrow must match for a run to take it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ArrowRule {
    /// Always matches. An arrow with no rules is taken the same way.
    Always,
    /// A model reads the answer and decides whether it fits what this path is for.
    ModelDecides {
        /// What the path is for, in the person's words, such as `The scan found open ports`.
        purpose: String,
    },
    /// The run stops and asks the person whether to take this path. When the run goes without
    /// stopping, only the first such arrow from the box is taken.
    YouDecide,
    /// Matches when the answer mentions these words, in any case.
    AnswerMentions {
        /// The words, such as `open port`.
        words: String,
    },
    /// Matches when the workspace holds a file at this path.
    FileExists {
        /// The file's path inside the workspace, such as `report.md`.
        file: String,
    },
    /// Matches only when no arrow from the same box without this rule was taken.
    Otherwise,
}

/// An arrow from one box to another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrow {
    /// The box it leaves, by id.
    pub from: u32,
    /// The box it goes to, by id.
    pub to: u32,
    /// Its rules, every one of which must match. Empty is taken every time.
    #[serde(default)]
    pub rules: Vec<ArrowRule>,
}

/// A workflow, as `workflow.save` takes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowSpec {
    /// Its name, unique in its workspace.
    pub name: String,
    /// One line on what it's for.
    #[serde(default)]
    pub description: String,
    /// Its boxes. A run starts at every box no arrow goes to.
    #[serde(default)]
    pub boxes: Vec<WorkflowBox>,
    /// Its arrows, in the order a run checks them.
    #[serde(default)]
    pub arrows: Vec<Arrow>,
}

/// A saved workflow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowInfo {
    /// The workspace it's kept in, by id.
    pub workspace: u64,
    /// The workflow.
    #[serde(flatten)]
    pub workflow: WorkflowSpec,
    /// When it was last saved, in seconds since the Unix epoch.
    pub updated_at: u64,
}

/// Parameters of `workflow.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListWorkflowsParams {
    /// The workspace, by id.
    pub workspace: u64,
}

/// Result of `workflow.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowsResult {
    /// Every workflow in the workspace, by name.
    pub workflows: Vec<WorkflowInfo>,
}

/// Parameters of `workflow.get` and `workflow.remove`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowParams {
    /// The workspace, by id.
    pub workspace: u64,
    /// The workflow, by name.
    pub name: String,
}

/// Parameters of `workflow.save`: the whole workflow, its workspace, and which saved workflow
/// it edits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveWorkflowParams {
    /// The workspace it's kept in, by id.
    pub workspace: u64,
    /// The workflow as it should be saved.
    #[serde(flatten)]
    pub workflow: WorkflowSpec,
    /// The name the edited workflow is saved under, or `None` for a new workflow. When it
    /// differs from the workflow's name, the save renames that workflow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<String>,
}

/// Parameters of `workflow.run`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunWorkflowParams {
    /// The workspace the workflow is kept in, and the one its runs work in, by id.
    pub workspace: u64,
    /// The workflow, by name.
    pub workflow: String,
    /// What the first boxes work on.
    pub input: String,
    /// Whether the run goes without stopping: every Play of every playbook runs
    /// automatically, a Wait for My OK passes on its own, and of the arrows a person would
    /// choose between, the first is taken.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub automatic: bool,
    /// How many turns each model Play may take to reach its goal, as
    /// [`super::RunPlaybookParams::max_turns`] says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_turns: Option<u32>,
}

pub(super) const LIST: MethodSpec = MethodSpec {
    name: WORKFLOW_LIST,
    direction: Direction::Request,
    summary: "Lists a workspace's workflows, by name.",
    params: "ListWorkflowsParams",
    result: "WorkflowsResult",
    errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::WORKSPACE_NOT_FOUND],
};

pub(super) const GET: MethodSpec = MethodSpec {
    name: WORKFLOW_GET,
    direction: Direction::Request,
    summary: "Reports one workflow of a workspace, with its boxes and arrows.",
    params: "WorkflowParams",
    result: "WorkflowInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::WORKSPACE_NOT_FOUND,
        ErrorCode::WORKFLOW_NOT_FOUND,
    ],
};

pub(super) const SAVE: MethodSpec = MethodSpec {
    name: WORKFLOW_SAVE,
    direction: Direction::Request,
    summary: "Saves a new or edited workflow in a workspace, never over another one.",
    params: "SaveWorkflowParams",
    result: "WorkflowInfo",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::INVALID_PARAMS,
        ErrorCode::WORKSPACE_NOT_FOUND,
        ErrorCode::WORKFLOW_EXISTS,
        ErrorCode::WORKFLOW_NOT_FOUND,
        ErrorCode::PLAYBOOK_NOT_FOUND,
        ErrorCode::CARPATHIAN_UNREACHABLE,
    ],
};

pub(super) const REMOVE: MethodSpec = MethodSpec {
    name: WORKFLOW_REMOVE,
    direction: Direction::Request,
    summary: "Deletes a workflow from a workspace. Its runs stay in the history.",
    params: "WorkflowParams",
    result: "none",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::WORKSPACE_NOT_FOUND,
        ErrorCode::WORKFLOW_NOT_FOUND,
    ],
};

pub(super) const RUN: MethodSpec = MethodSpec {
    name: WORKFLOW_RUN,
    direction: Direction::Request,
    summary: "Starts a run of a workflow, which follows its arrows from box to box, and \
              answers at once with the run.",
    params: "RunWorkflowParams",
    result: "RunSummary",
    errors: &[
        ErrorCode::NOT_NEGOTIATED,
        ErrorCode::INVALID_PARAMS,
        ErrorCode::WORKSPACE_NOT_FOUND,
        ErrorCode::WORKFLOW_NOT_FOUND,
    ],
};
