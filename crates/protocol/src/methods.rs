//! Every method and notification the daemon serves, with its parameters and result.
//!
//! [`CATALOG`] lists them for the generated method index, so a method added here and left out
//! of the catalog fails `cargo xtask check`.

#[cfg(test)]
mod tests;

mod daemon;
mod integrations;
mod memories;
mod playbooks;
mod providers;
mod sessions;
mod skills;
mod tools;
mod workflows;

pub use daemon::{StatusResult, VersionParams, VersionResult};
pub use integrations::{
    AddIntegrationParams, INTEGRATION_ADD, INTEGRATION_LIST, INTEGRATION_PROGRESS,
    INTEGRATION_REFRESH, INTEGRATION_REMOVE, IntegrationInfo, IntegrationKind, IntegrationParams,
    IntegrationProgressParams, IntegrationStage, IntegrationsResult, ServerSpec, VariableNames,
    given_twice, is_variable, not_a_variable, variable_field,
};
pub use memories::{
    KeepMemoryParams, ListMemoriesParams, MAX_MEMORY_CHARS, MEMORY_KEEP, MEMORY_LIST,
    MEMORY_REMOVE, MEMORY_WRITE, MemoriesResult, MemoryInfo, MemoryState, RemoveMemoryParams,
    WriteMemoryParams,
};
pub use playbooks::{
    PlaybookInfo, PlaybookSpec, PlaybooksResult, RemovePlaybookParams, SavePlaybookParams,
};
pub use providers::{
    AddProviderParams, CatalogEntry, CatalogResult, ModelInfo, ModelsResult, ProviderFailure,
    ProviderInfo, ProvidersResult, RemoveProviderParams, Wire,
};
pub use sessions::{CancelParams, ChatMessage, CompleteParams, CompleteResult, DeltaParams, Role};
pub use skills::{
    RemoveSkillParams, SKILL_LIST, SKILL_REMOVE, SKILL_SAVE, SaveSkillParams, SkillInfo, SkillSpec,
    SkillsResult,
};
pub use tools::{
    CallStatus, DecideCallParams, Grade, GradeToolParams, ToolCallInfo, ToolCallParams, ToolInfo,
    ToolsResult,
};
pub use workflows::{
    ApproveRunParams, ListRunsParams, RemoveWorkflowParams, RunChangedParams, RunInfo, RunParams,
    RunStatus, RunStepInfo, RunSummary, RunWorkflowParams, RunsResult, SaveWorkflowParams,
    StepKind, StepSpec, StepStatus, WorkflowInfo, WorkflowSpec, WorkflowsResult,
};

use crate::ErrorCode;

/// Agrees on a protocol version. Must be the first call on every connection.
pub const PROTOCOL_VERSION: &str = "protocol.version";
/// Reports the daemon's version, uptime and configured providers.
pub const DAEMON_STATUS: &str = "daemon.status";
/// Lists the AI platforms the daemon knows how to reach.
pub const PROVIDER_CATALOG: &str = "provider.catalog";
/// Connects a provider: probes it, finds its models, and stores its key in the OS keychain.
pub const PROVIDER_ADD: &str = "provider.add";
/// Lists the configured providers.
pub const PROVIDER_LIST: &str = "provider.list";
/// Disconnects a provider and deletes its key.
pub const PROVIDER_REMOVE: &str = "provider.remove";
/// Lists every model the configured providers offer, asking each provider afresh.
pub const MODEL_LIST: &str = "model.list";
/// Routes a conversation to a model and streams the reply back.
pub const SESSION_COMPLETE: &str = "session.complete";
/// Notification: one piece of a streamed reply.
pub const SESSION_DELTA: &str = "session.delta";
/// Notification: a tool call the model made changed, such as one now waiting for a person.
pub const SESSION_TOOL: &str = "session.tool";
/// Notification: stop a request in flight, including the upstream call it made.
pub const CANCEL: &str = "$/cancel";
/// Saves a new or edited workflow, never over another one.
pub const WORKFLOW_SAVE: &str = "workflow.save";
/// Lists every workflow with its most recent run.
pub const WORKFLOW_LIST: &str = "workflow.list";
/// Deletes a workflow. Its past runs are kept.
pub const WORKFLOW_REMOVE: &str = "workflow.remove";
/// Starts a run of a workflow and answers at once with the run's number.
pub const WORKFLOW_RUN: &str = "workflow.run";
/// Lists recent runs and every run still waiting for approval, newest first.
pub const RUN_LIST: &str = "run.list";
/// Reports one run with every step and its output.
pub const RUN_GET: &str = "run.get";
/// Streams a run's changes as `run.changed` until it finishes or waits for approval.
pub const RUN_WATCH: &str = "run.watch";
/// Notification: a watched run changed.
pub const RUN_CHANGED: &str = "run.changed";
/// Approves or rejects the step a run is waiting on.
pub const RUN_APPROVE: &str = "run.approve";
/// Stops a run.
pub const RUN_CANCEL: &str = "run.cancel";
/// Lists every tool models can call, with the grade each runs at.
pub const TOOL_LIST: &str = "tool.list";
/// Changes the grade a tool's calls run at.
pub const TOOL_GRADE: &str = "tool.grade";
/// Approves or declines a tool call waiting for a person.
pub const TOOL_DECIDE: &str = "tool.decide";
/// Lists every playbook.
pub const PLAYBOOK_LIST: &str = "playbook.list";
/// Saves a new or edited playbook, never over another one.
pub const PLAYBOOK_SAVE: &str = "playbook.save";
/// Deletes a playbook no saved workflow uses.
pub const PLAYBOOK_REMOVE: &str = "playbook.remove";

/// Who sends a message and whether it expects an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// A client calls it and the daemon answers.
    Request,
    /// The daemon sends it to a client while a request runs.
    ToClient,
    /// A client sends it and expects no answer.
    ToDaemon,
}

/// One entry in the method index.
#[derive(Debug, Clone, Copy)]
pub struct MethodSpec {
    /// The method name on the wire.
    pub name: &'static str,
    /// Who sends it.
    pub direction: Direction,
    /// What it does.
    pub summary: &'static str,
    /// The parameter type's name.
    pub params: &'static str,
    /// The result type's name, or `-` for a notification.
    pub result: &'static str,
    /// The errors it can return besides the JSON-RPC ones every method can.
    pub errors: &'static [ErrorCode],
}

/// Every method, in the order the method index lists them.
pub const CATALOG: &[MethodSpec] = &[
    MethodSpec {
        name: PROTOCOL_VERSION,
        direction: Direction::Request,
        summary: "Agrees on a protocol version. Must be the first call on every connection.",
        params: "VersionParams",
        result: "VersionResult",
        errors: &[ErrorCode::VERSION_UNSUPPORTED],
    },
    MethodSpec {
        name: DAEMON_STATUS,
        direction: Direction::Request,
        summary: "Reports the daemon's version, uptime and configured providers.",
        params: "none",
        result: "StatusResult",
        errors: &[ErrorCode::NOT_NEGOTIATED],
    },
    MethodSpec {
        name: PROVIDER_CATALOG,
        direction: Direction::Request,
        summary: "Lists the AI platforms the daemon knows how to reach.",
        params: "none",
        result: "CatalogResult",
        errors: &[ErrorCode::NOT_NEGOTIATED],
    },
    MethodSpec {
        name: PROVIDER_ADD,
        direction: Direction::Request,
        summary: "Connects a provider: probes it, finds its models, stores its key in the keychain.",
        params: "AddProviderParams",
        result: "ProviderInfo",
        errors: &[
            ErrorCode::NOT_NEGOTIATED,
            ErrorCode::UNKNOWN_CATALOG_ENTRY,
            ErrorCode::PROVIDER_EXISTS,
            ErrorCode::KEY_REQUIRED,
            ErrorCode::PROVIDER_FAILED,
            ErrorCode::CANCELLED,
        ],
    },
    MethodSpec {
        name: PROVIDER_LIST,
        direction: Direction::Request,
        summary: "Lists the configured providers.",
        params: "none",
        result: "ProvidersResult",
        errors: &[ErrorCode::NOT_NEGOTIATED],
    },
    MethodSpec {
        name: PROVIDER_REMOVE,
        direction: Direction::Request,
        summary: "Disconnects a provider and deletes its key.",
        params: "RemoveProviderParams",
        result: "none",
        errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::PROVIDER_NOT_FOUND],
    },
    MethodSpec {
        name: MODEL_LIST,
        direction: Direction::Request,
        summary: "Lists every model the configured providers offer, asking each afresh.",
        params: "none",
        result: "ModelsResult",
        errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::CANCELLED],
    },
    MethodSpec {
        name: SESSION_COMPLETE,
        direction: Direction::Request,
        summary: "Routes a conversation to a model and streams the reply as session.delta.",
        params: "CompleteParams",
        result: "CompleteResult",
        errors: &[
            ErrorCode::NOT_NEGOTIATED,
            ErrorCode::NO_PROVIDER,
            ErrorCode::MODEL_NOT_FOUND,
            ErrorCode::MODEL_REQUIRED,
            ErrorCode::PROVIDER_FAILED,
            ErrorCode::ROUND_LIMIT,
            ErrorCode::PLAYBOOK_NOT_FOUND,
            ErrorCode::PLAYBOOK_NEEDS_TOOLS,
            ErrorCode::CANCELLED,
        ],
    },
    MethodSpec {
        name: SESSION_DELTA,
        direction: Direction::ToClient,
        summary: "One piece of a streamed reply, sent while session.complete runs.",
        params: "DeltaParams",
        result: "-",
        errors: &[],
    },
    MethodSpec {
        name: SESSION_TOOL,
        direction: Direction::ToClient,
        summary: "A tool call changed, sent while session.complete runs; waiting means decide it.",
        params: "ToolCallParams",
        result: "-",
        errors: &[],
    },
    MethodSpec {
        name: CANCEL,
        direction: Direction::ToDaemon,
        summary: "Stops a request in flight, including its upstream call.",
        params: "CancelParams",
        result: "-",
        errors: &[],
    },
    MethodSpec {
        name: WORKFLOW_SAVE,
        direction: Direction::Request,
        summary: "Saves a new or edited workflow, never over another one.",
        params: "SaveWorkflowParams",
        result: "WorkflowInfo",
        errors: &[
            ErrorCode::NOT_NEGOTIATED,
            ErrorCode::WORKFLOW_EXISTS,
            ErrorCode::PLAYBOOK_NOT_FOUND,
        ],
    },
    MethodSpec {
        name: WORKFLOW_LIST,
        direction: Direction::Request,
        summary: "Lists every workflow with its most recent run.",
        params: "none",
        result: "WorkflowsResult",
        errors: &[ErrorCode::NOT_NEGOTIATED],
    },
    MethodSpec {
        name: WORKFLOW_REMOVE,
        direction: Direction::Request,
        summary: "Deletes a workflow. Its past runs are kept.",
        params: "RemoveWorkflowParams",
        result: "none",
        errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::WORKFLOW_NOT_FOUND],
    },
    MethodSpec {
        name: WORKFLOW_RUN,
        direction: Direction::Request,
        summary: "Starts a run of a workflow and answers at once with the run.",
        params: "RunWorkflowParams",
        result: "RunSummary",
        errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::WORKFLOW_NOT_FOUND],
    },
    MethodSpec {
        name: RUN_LIST,
        direction: Direction::Request,
        summary: "Lists recent runs and every run still waiting for approval, newest first.",
        params: "ListRunsParams",
        result: "RunsResult",
        errors: &[ErrorCode::NOT_NEGOTIATED],
    },
    MethodSpec {
        name: RUN_GET,
        direction: Direction::Request,
        summary: "Reports one run with every step and its output.",
        params: "RunParams",
        result: "RunInfo",
        errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::RUN_NOT_FOUND],
    },
    MethodSpec {
        name: RUN_WATCH,
        direction: Direction::Request,
        summary: "Streams a run as run.changed until it finishes or waits for approval.",
        params: "RunParams",
        result: "RunInfo",
        errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::RUN_NOT_FOUND, ErrorCode::CANCELLED],
    },
    MethodSpec {
        name: RUN_CHANGED,
        direction: Direction::ToClient,
        summary: "A watched run changed, sent while run.watch runs.",
        params: "RunChangedParams",
        result: "-",
        errors: &[],
    },
    MethodSpec {
        name: RUN_APPROVE,
        direction: Direction::Request,
        summary: "Approves or rejects the step, or the tool call, a run is waiting on.",
        params: "ApproveRunParams",
        result: "RunSummary",
        errors: &[
            ErrorCode::NOT_NEGOTIATED,
            ErrorCode::RUN_NOT_FOUND,
            ErrorCode::RUN_NOT_WAITING,
            ErrorCode::CANCELLED,
        ],
    },
    MethodSpec {
        name: RUN_CANCEL,
        direction: Direction::Request,
        summary: "Stops a run. A finished run is left as it is.",
        params: "RunParams",
        result: "RunSummary",
        errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::RUN_NOT_FOUND, ErrorCode::CANCELLED],
    },
    MethodSpec {
        name: TOOL_LIST,
        direction: Direction::Request,
        summary: "Lists every tool models can call, with the grade each runs at.",
        params: "none",
        result: "ToolsResult",
        errors: &[ErrorCode::NOT_NEGOTIATED],
    },
    MethodSpec {
        name: TOOL_GRADE,
        direction: Direction::Request,
        summary: "Changes the grade a tool's calls run at, never below its floor.",
        params: "GradeToolParams",
        result: "ToolInfo",
        errors: &[
            ErrorCode::NOT_NEGOTIATED,
            ErrorCode::TOOL_NOT_FOUND,
            ErrorCode::GRADE_BELOW_FLOOR,
        ],
    },
    MethodSpec {
        name: TOOL_DECIDE,
        direction: Direction::Request,
        summary: "Approves or declines a tool call waiting for a person, then reports it.",
        params: "DecideCallParams",
        result: "ToolCallInfo",
        errors: &[ErrorCode::NOT_NEGOTIATED, ErrorCode::CALL_NOT_WAITING, ErrorCode::CANCELLED],
    },
    playbooks::LIST,
    playbooks::SAVE,
    playbooks::REMOVE,
    integrations::LIST,
    integrations::ADD,
    integrations::PROGRESS,
    integrations::REFRESH,
    integrations::REMOVE,
    skills::LIST,
    skills::SAVE,
    skills::REMOVE,
    memories::LIST,
    memories::KEEP,
    memories::WRITE,
    memories::REMOVE,
];
